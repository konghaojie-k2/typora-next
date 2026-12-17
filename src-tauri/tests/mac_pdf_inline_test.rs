use app_lib::mac_pdf::inline_asset_images;
use base64::Engine;

#[test]
fn inlines_percent_encoded_asset_urls_in_attributes() {
    let tmp = std::env::temp_dir().join(format!("typora-pdf-test-{}.png", std::process::id()));
    let bytes: Vec<u8> = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];
    std::fs::write(&tmp, &bytes).unwrap();
    let encoded = urlencoding::encode(tmp.to_string_lossy().as_ref());
    let html = format!(
        "<img src=\"asset://localhost/{}\"><img src='http://asset.localhost/{}'>",
        encoded, encoded
    );

    let out = inline_asset_images(&html);
    let expected = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let data_uri = format!("data:image/png;base64,{}", expected);
    assert!(out.contains(&format!("src=\"{}\"", data_uri)), "out={}", out);
    assert!(out.contains(&format!("src='{}'", data_uri)), "out={}", out);
    assert!(!out.contains("asset://"), "no asset url should remain: {}", out);

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn keeps_url_when_file_is_missing_or_remote() {
    let html = r#"<img src="asset://localhost/%2Fno%2Fsuch%2Ffile.png"><img src="https://example.com/a.png">"#;
    let out = inline_asset_images(html);
    assert_eq!(out, html);
}

#[test]
fn inlines_css_url_references() {
    let tmp = std::env::temp_dir().join(format!("typora-pdf-css-{}.svg", std::process::id()));
    std::fs::write(&tmp, b"<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap();
    let url = format!("asset://localhost/{}", urlencoding::encode(tmp.to_string_lossy().as_ref()));
    let html = format!("<style>.a{{background:url(\"{}\")}}</style>", url);
    let out = inline_asset_images(&html);
    assert!(out.contains("data:image/svg+xml;base64,"), "out={}", out);
    assert!(!out.contains("asset://"), "out={}", out);
    let _ = std::fs::remove_file(&tmp);
}
