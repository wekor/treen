//! Platform conventions and system animation preferences.

/// Scrollbar visibility conventions. Keyboard labels follow GPUI's host OS,
/// and the window selects decorations independently of this preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformStyle {
    /// macOS conventions, also used on non-Windows targets.
    Mac,
    /// Windows conventions.
    Windows,
}

impl PlatformStyle {
    /// Select the default scrollbar policy for this build.
    pub const fn platform() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Mac
        }
    }
}

/// Read the system animation preference on the foreground thread, including after a switch
/// back from system settings. Test windows control the GPUI flag explicitly.
pub fn sync_motion(cx: &mut gpui::App) {
    if !cx.is_test()
        && let Some(reduced) = reduced_motion()
    {
        cx.set_reduce_motion(reduced);
    }
}

#[cfg(target_os = "macos")]
fn reduced_motion() -> Option<bool> {
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    Some(workspace.accessibilityDisplayShouldReduceMotion())
}

#[cfg(target_os = "windows")]
fn reduced_motion() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    use windows::core::BOOL;

    let mut enabled = BOOL::default();
    // SAFETY: the query takes a writable BOOL for the duration of this synchronous call.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            Default::default(),
        )
    }
    .ok()?;
    Some(!enabled.as_bool())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn reduced_motion() -> Option<bool> {
    None
}
