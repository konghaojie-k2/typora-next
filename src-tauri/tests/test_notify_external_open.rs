//! Tests for attention_for_external_open pure decision function
//!
//! Sprint 7: Taskbar attention for OS file-association open
//! Sprint 38 fix: macOS must RAISE the window instead of bouncing the Dock
//!
//! The decision logic is intentionally a pure function so the policy can be
//! tested without mocking the Tauri Window API. Keep this file in sync with
//! lib.rs.

/// What to do when a file is opened from the OS and the window is unfocused.
#[derive(PartialEq, Eq, Debug)]
enum ExternalOpenAttention {
    /// Window already focused: nothing to do.
    None,
    /// macOS: raise the window to the front (show + set_focus).
    RaiseWindow,
    /// Windows/Linux: flash the taskbar entry without stealing focus.
    FlashTaskbar,
}

/// Platform-aware attention policy for externally opened files.
///
/// macOS rationale: LaunchServices marks the app active on file open, which
/// silently no-ops `requestUserAttention` (active apps can't bounce the Dock)
/// while the window may still be buried behind other apps' windows. Raising
/// the window explicitly is the only reliable feedback.
fn attention_for_external_open(is_focused: bool, is_macos: bool) -> ExternalOpenAttention {
    if is_focused {
        ExternalOpenAttention::None
    } else if is_macos {
        ExternalOpenAttention::RaiseWindow
    } else {
        ExternalOpenAttention::FlashTaskbar
    }
}

#[test]
fn focused_window_never_disturbs_the_user() {
    assert_eq!(
        attention_for_external_open(true, false),
        ExternalOpenAttention::None
    );
    assert_eq!(
        attention_for_external_open(true, true),
        ExternalOpenAttention::None
    );
}

#[test]
fn unfocused_on_macos_raises_the_window() {
    assert_eq!(
        attention_for_external_open(false, true),
        ExternalOpenAttention::RaiseWindow
    );
}

#[test]
fn unfocused_on_other_platforms_flashes_the_taskbar() {
    assert_eq!(
        attention_for_external_open(false, false),
        ExternalOpenAttention::FlashTaskbar
    );
}

#[test]
fn defensive_default_when_focus_state_unknown_is_to_act() {
    // Mirrors unwrap_or(false) in the command: is_focused error → treat as
    // unfocused → still give feedback. The cost of an unnecessary raise/flash
    // is much lower than the cost of the user not noticing a file was opened.
    let is_focused: bool = false; // simulates unwrap_or(false) on error
    assert_eq!(
        attention_for_external_open(is_focused, true),
        ExternalOpenAttention::RaiseWindow
    );
    assert_eq!(
        attention_for_external_open(is_focused, false),
        ExternalOpenAttention::FlashTaskbar
    );
}

#[test]
fn policy_is_pure_and_deterministic() {
    // No side effects, no global state. Two calls with the same input
    // must produce the same output.
    assert_eq!(
        attention_for_external_open(false, true),
        attention_for_external_open(false, true)
    );
    assert_eq!(
        attention_for_external_open(true, false),
        attention_for_external_open(true, false)
    );
}
