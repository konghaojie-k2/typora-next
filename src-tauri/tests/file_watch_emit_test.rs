//! Tests for should_emit_file_changed pure function
//!
//! macOS FSEvents 的事件不能直接当作"内容变了"的证据：
//! - 每次打开/切标签都会重建监听流，新流会重放最近的写入事件
//! - 一次写入会连发多条 Modify（Create / Metadata / xattr / Data）
//! - 仅 xattr 或元数据变化也会被报成 Modify(Data(Content))
//!
//! 因此 Rust 侧只负责把"可能变了"的事件转给前端，由前端重读磁盘、
//! 与 tab.content 比对后再决定是否提示。唯一需要过滤的是 Access 事件：
//! 它只表示有人读过文件，不值得让前端多读一次盘。
//!
//! 纯函数镜像 lib.rs 中的实现，便于脱离 Tauri 运行时测试。

use notify::EventKind;

/// Mirrors `should_emit_file_changed` in src-tauri/src/lib.rs.
fn should_emit_file_changed(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::Access(_))
}

#[test]
fn access_events_are_not_forwarded() {
    use notify::event::{AccessKind, AccessMode};
    assert_eq!(should_emit_file_changed(&EventKind::Access(AccessKind::Read)), false);
    assert_eq!(
        should_emit_file_changed(&EventKind::Access(AccessKind::Open(AccessMode::Read))),
        false
    );
}

#[test]
fn modify_events_are_forwarded() {
    use notify::event::{DataChange, MetadataKind, ModifyKind};
    // macOS 把纯元数据/xattr 变化也报成 Modify，必须转给前端做内容校验
    assert_eq!(
        should_emit_file_changed(&EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any))),
        true
    );
    assert_eq!(
        should_emit_file_changed(&EventKind::Modify(ModifyKind::Metadata(MetadataKind::Extended))),
        true
    );
    assert_eq!(
        should_emit_file_changed(&EventKind::Modify(ModifyKind::Data(DataChange::Content))),
        true
    );
    assert_eq!(
        should_emit_file_changed(&EventKind::Modify(ModifyKind::Name(notify::event::RenameMode::Any))),
        true
    );
}

#[test]
fn create_remove_and_rescan_events_are_forwarded() {
    use notify::event::{CreateKind, RemoveKind};
    // 编辑器"原子保存"（写临时文件再 rename）只会产生 Create/Remove/Name
    assert_eq!(should_emit_file_changed(&EventKind::Create(CreateKind::File)), true);
    assert_eq!(should_emit_file_changed(&EventKind::Remove(RemoveKind::File)), true);
    // FSEvents 丢事件时给出 Other(rescan)，同样需要前端重新校验
    assert_eq!(should_emit_file_changed(&EventKind::Other), true);
    assert_eq!(should_emit_file_changed(&EventKind::Any), true);
}
