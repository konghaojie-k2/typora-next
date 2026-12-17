//! PDF 导出（跨平台统一入口）。
//!
//! - macOS 主路径：headless_chrome（Chromium 打印管线，与 Windows WebView2 同引擎）。
//!   前端生成自包含 HTML（内联 CSS + 字体 base64），Rust 写临时文件 → Chrome
//!   `Page.printToPDF`（A4、边距、自动分页、背景色）→ 保存。
//! - macOS 回退：WKWebView.createPDF（Chrome 未安装 / HTML 生成失败时）。
//!   单页、CSS padding 模拟边距。
//! - 其他平台：返回 "window-print"，由前端回退 `window.print()`（WebView2 = Chromium）。
//!
//! 健壮性：createPDF 路径的 AppKit 调用包在 `objc2::exception::catch` 里（ObjC
//! 异常穿过 Rust 帧 → abort）。Chrome 路径无此风险（独立进程）。

use tauri::AppHandle;

/// 导出当前页面为 PDF。
///
/// 返回值约定：
/// - `"window-print"`：当前平台无原生实现，前端应回退 `window.print()`
/// - `"cancelled"`：用户取消了保存对话框
/// - 文件路径字符串：PDF 已保存到该路径
#[tauri::command]
pub async fn export_pdf(
    app: AppHandle,
    suggested_name: String,
    content_width: f64,
    content_height: f64,
    html: Option<String>,
) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = (content_width, content_height);
        macos::export_pdf(&app, &suggested_name, html.as_deref()).await
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, suggested_name, content_width, content_height, html);
        Ok("window-print".to_string())
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// 将 HTML 中的 Tauri asset 图片 URL（asset://localhost/... 或
/// http://asset.localhost/...）替换为 base64 data URI。
///
/// 读取失败或非本地文件时保留原 URL，不影响其余内容。
pub fn inline_asset_images(html: &str) -> String {
    use regex::Regex;

    let prefix = r#"(?:asset://localhost/|https?://asset\.localhost/)"#;
    let patterns = [
        (format!(r#"(?i)"({}[^"]*)""#, prefix), "\"", "\""),
        (format!(r#"(?i)'({}[^']*)'"#, prefix), "'", "'"),
        (format!(r#"(?i)url\(\s*['"]?({}[^'")\s]*)\s*\)"#, prefix), "url(", ")"),
    ];

    let mut out = html.to_string();
    for (pattern, left, right) in patterns {
        let Ok(re) = Regex::new(&pattern) else { continue };
        let replaced = re
            .replace_all(&out, |caps: &regex::Captures| {
                let full = caps.get(0).map(|m| m.as_str()).unwrap_or("");
                let url = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                match asset_url_to_data_uri(url) {
                    Some(data_uri) => format!("{}{}{}", left, data_uri, right),
                    None => full.to_string(),
                }
            })
            .into_owned();
        out = replaced;
    }
    out
}

fn asset_url_to_data_uri(url: &str) -> Option<String> {
    use base64::Engine;

    let rest = url
        .strip_prefix("asset://localhost/")
        .or_else(|| url.strip_prefix("http://asset.localhost/"))
        .or_else(|| url.strip_prefix("https://asset.localhost/"))
        // 大小写变体（正则忽略大小写，但 strip_prefix 区分大小写）
        .or_else(|| strip_asset_prefix_ci(url))?;

    // 查询串 / 锚点不属于文件路径的分隔符（文件名中的 ? # 已被百分号编码）
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let decoded = urlencoding::decode(rest).unwrap_or_else(|_| rest.to_string());
    // 规范成单斜杠绝对路径（asset://localhost//Users/... → /Users/...）
    let path = format!("/{}", decoded.trim_start_matches(['/', '\\']));

    let bytes = std::fs::read(&path).ok()?;
    let mime = mime_for_ext(&path);
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:{};base64,{}", mime, encoded))
}

fn strip_asset_prefix_ci(url: &str) -> Option<&str> {
    let lower = url.to_ascii_lowercase();
    for prefix in [
        "asset://localhost/",
        "http://asset.localhost/",
        "https://asset.localhost/",
    ] {
        if lower.starts_with(prefix) {
            return Some(&url[prefix.len()..]);
        }
    }
    None
}

fn mime_for_ext(path: &str) -> &'static str {
    let ext = path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "tif" | "tiff" => "image/tiff",
        _ => "application/octet-stream",
    }
}


#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{c_char, CStr};
    use std::io::Write;
    use std::panic::AssertUnwindSafe;
    use std::sync::mpsc;

    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use tauri::{AppHandle, Manager};

    fn exception_description(exc: &AnyObject) -> String {
        unsafe {
            let desc: *mut AnyObject = msg_send![exc, description];
            if desc.is_null() {
                return "NSException（无法获取描述）".to_string();
            }
            let utf8: *const c_char = msg_send![desc, UTF8String];
            if utf8.is_null() {
                "NSException（无法获取描述）".to_string()
            } else {
                CStr::from_ptr(utf8).to_string_lossy().into_owned()
            }
        }
    }

    pub async fn export_pdf(
        app: &AppHandle,
        suggested_name: &str,
        html: Option<&str>,
    ) -> Result<String, String> {
        // 1. 文件保存对话框
        use tauri_plugin_dialog::DialogExt;
        let save_path = app
            .dialog()
            .file()
            .add_filter("PDF Document", &["pdf"])
            .set_file_name(suggested_name)
            .blocking_save_file();

        let Some(path_ref) = save_path else {
            return Ok("cancelled".to_string());
        };
        let dest = path_ref
            .as_path()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf();

        // 2. 主路径：headless_chrome（Chromium 打印管线）
        // 本地图片在 DOM 中是 Tauri asset:// 协议，Chrome 的 file:// 临时页无法解析，
        // 先由 Rust 读文件并内联为 data URI（不依赖 WebView CSP）。
        if let Some(html) = html {
            let inlined = super::inline_asset_images(html);
            match export_via_chrome(&inlined) {
                Ok(pdf_data) => {
                    std::fs::write(&dest, &pdf_data).map_err(|e| format!("写入文件失败: {}", e))?;
                    return Ok(dest.display().to_string());
                }
                Err(e) => {
                    // Chrome 不可用（未安装 / 启动失败），回退 createPDF
                    eprintln!("[pdf] Chrome 导出失败，回退 createPDF: {}", e);
                }
            }
        }

        // 3. 回退：WKWebView.createPDF
        let pdf_data = export_via_createpdf(app).await?;
        std::fs::write(&dest, &pdf_data).map_err(|e| format!("写入文件失败: {}", e))?;
        Ok(dest.display().to_string())
    }

    /// Chromium 打印管线：写临时 HTML → 启动 headless Chrome → printToPDF（A4 + 边距 + 分页）
    fn export_via_chrome(html: &str) -> Result<Vec<u8>, String> {
        use headless_chrome::types::PrintToPdfOptions;
        use headless_chrome::Browser;

        // 写临时文件（Chrome 通过 file:// 加载）
        let temp_dir = std::env::temp_dir();
        let html_path = temp_dir.join(format!("typora-next-pdf-{}.html", std::process::id()));
        {
            let mut f = std::fs::File::create(&html_path).map_err(|e| e.to_string())?;
            f.write_all(html.as_bytes()).map_err(|e| e.to_string())?;
        }
        let html_url = format!("file://{}", html_path.display());

        let result = (|| -> Result<Vec<u8>, String> {
            let browser = Browser::default().map_err(|e| format!("Chrome 启动失败: {}", e))?;
            let tab = browser
                .new_tab()
                .map_err(|e| format!("无法创建标签页: {}", e))?;
            tab.navigate_to(&html_url)
                .map_err(|e| format!("无法加载页面: {}", e))?;
            tab.wait_until_navigated()
                .map_err(|e| format!("页面加载超时: {}", e))?;

            // A4 尺寸（英寸）+ 边距（20mm 上下 / 15mm 左右）
            let pdf = tab
                .print_to_pdf(Some(PrintToPdfOptions {
                    landscape: Some(false),
                    paper_width: Some(8.27),
                    paper_height: Some(11.69),
                    margin_top: Some(0.787),
                    margin_bottom: Some(0.787),
                    margin_left: Some(0.591),
                    margin_right: Some(0.591),
                    print_background: Some(true),
                    prefer_css_page_size: Some(false),
                    ..Default::default()
                }))
                .map_err(|e| format!("PDF 生成失败: {}", e))?;

            drop(browser);
            Ok(pdf)
        })();

        let _ = std::fs::remove_file(&html_path);
        result
    }

    /// WKWebView.createPDF 回退（Chrome 不可用时）
    async fn export_via_createpdf(app: &AppHandle) -> Result<Vec<u8>, String> {
        let window = app.get_webview_window("main").ok_or("主窗口不存在")?;
        let (tx, rx) = mpsc::channel::<Result<Vec<u8>, String>>();

        window
            .with_webview(move |webview| {
                use objc2::exception;
                use objc2_web_kit::WKWebView;

                let wk = unsafe { &*(webview.inner() as *const WKWebView) };
                // block 内捕获 tx 的 clone，保留原始 tx 给 exception 路径
                let tx_block = tx.clone();

                let block =
                    block2::RcBlock::new(move |data: *mut AnyObject, error: *mut AnyObject| {
                        if !data.is_null() {
                            unsafe {
                                let bytes: *const u8 = msg_send![data, bytes];
                                let length: usize = msg_send![data, length];
                                if !bytes.is_null() && length > 0 {
                                    let slice = std::slice::from_raw_parts(bytes, length);
                                    let _ = tx_block.send(Ok(slice.to_vec()));
                                } else {
                                    let _ = tx_block.send(Err("PDF 数据为空".to_string()));
                                }
                            }
                        } else {
                            let msg = if !error.is_null() {
                                unsafe {
                                    let desc: *mut AnyObject =
                                        msg_send![error, localizedDescription];
                                    if !desc.is_null() {
                                        let utf8: *const c_char = msg_send![desc, UTF8String];
                                        if !utf8.is_null() {
                                            CStr::from_ptr(utf8).to_string_lossy().into_owned()
                                        } else {
                                            "PDF 创建失败（未知错误）".to_string()
                                        }
                                    } else {
                                        "PDF 创建失败（未知错误）".to_string()
                                    }
                                }
                            } else {
                                "PDF 创建失败（无错误信息）".to_string()
                            };
                            let _ = tx_block.send(Err(msg));
                        }
                    });

                let result = exception::catch(AssertUnwindSafe(|| unsafe {
                    let _: () = msg_send![wk, createPDFWithCompletionHandler: &*block];
                }));

                match result {
                    Ok(()) => {}
                    Err(Some(exc)) => {
                        let _ = tx.send(Err(exception_description(&exc)));
                    }
                    Err(None) => {
                        let _ = tx.send(Err("PDF 导出被中断（未获取异常对象）".to_string()));
                    }
                }
            })
            .map_err(|e| format!("无法访问 WebView: {}", e))?;

        rx.recv().map_err(|_| "PDF 创建被中断")?
    }
}
