//! Names and values Claw Control stores in the user's Windows settings.
//! Pure, so the exact strings are tested; `claw-platform` writes them, only
//! under the current user (`HKCU`), never machine-wide.

/// AppUserModelID carried by Claw Control's shortcuts, so toasts show
/// "Claw Control" as sender (see `crate::shortcut`).
pub const APP_ID: &str = "ClawControl.Tray";

/// Name of the app and of its shortcuts (`Claw Control.lnk`).
pub const DISPLAY_NAME: &str = "Claw Control";

/// File name of the shortcuts, in the Start menu and the Startup folder.
pub fn shortcut_file_name() -> String {
    format!("{DISPLAY_NAME}.lnk")
}

/// Folders, relative to `%APPDATA%`, of the per-user Start menu and of its
/// Startup folder (programs started at sign-in).
pub const START_MENU_DIR: &str = r"Microsoft\Windows\Start Menu\Programs";
pub const STARTUP_DIR: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

/// Registry key (under `HKCU`) of the per-user "run at sign-in" list. Used by
/// v0.2.0 for autostart; now only read to migrate that value away.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_names_and_folders() {
        assert_eq!(shortcut_file_name(), "Claw Control.lnk");
        assert_eq!(START_MENU_DIR, r"Microsoft\Windows\Start Menu\Programs");
        assert_eq!(STARTUP_DIR, format!(r"{START_MENU_DIR}\Startup"));
    }
}
