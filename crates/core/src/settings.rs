//! Names and values Claw Control stores in the user's Windows settings.
//! Pure, so the exact strings are tested; `claw-platform` writes them, only
//! under the current user (`HKCU`), never machine-wide.

/// AppUserModelID: tells Windows which app a toast comes from, so it shows
/// "Claw Control" instead of "Windows PowerShell".
pub const APP_ID: &str = "ClawControl.Tray";

/// Name shown on toasts and in the startup-apps list.
pub const DISPLAY_NAME: &str = "Claw Control";

/// Registry key (under `HKCU`) that registers [`APP_ID`] for toasts.
pub fn app_id_key() -> String {
    format!(r"Software\Classes\AppUserModelId\{APP_ID}")
}

/// Registry key (under `HKCU`) of the per-user "run at sign-in" list.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The value stored in [`RUN_KEY`] to start `exe_path` at sign-in. Quoted, so
/// a path with spaces is one argument.
pub fn run_command(exe_path: &str) -> String {
    format!("\"{exe_path}\"")
}

/// Whether two Run values start the same program. Windows paths are
/// case-insensitive, so the comparison is too.
pub fn same_run_command(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_id_key_is_under_classes() {
        assert_eq!(
            app_id_key(),
            r"Software\Classes\AppUserModelId\ClawControl.Tray"
        );
    }

    #[test]
    fn run_commands_compare_case_insensitively() {
        assert!(same_run_command(
            r#""C:\Tools\claw-control.exe""#,
            r#""c:\tools\CLAW-CONTROL.EXE""#
        ));
        assert!(!same_run_command(
            r#""C:\Tools\claw-control.exe""#,
            r#""C:\Other\claw-control.exe""#
        ));
    }

    #[test]
    fn run_command_quotes_the_path() {
        assert_eq!(
            run_command(r"C:\Program Files\Claw Control\claw-control.exe"),
            r#""C:\Program Files\Claw Control\claw-control.exe""#
        );
    }
}
