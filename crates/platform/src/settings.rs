//! Per-user Windows settings: the toast sender identity and "start with
//! Windows". Only `HKCU` is touched, so no admin rights are needed and the
//! user can undo everything (Settings → Apps → Startup, or deleting the keys).
//! Names and values come from `claw_core::settings`.
//!
//! Undo: untick "Start with Windows" before deleting Claw Control. The toast
//! key (`Software\Classes\AppUserModelId\ClawControl.Tray`) is harmless if
//! left, and can be deleted by hand.

use std::io;

use claw_core::settings::{DISPLAY_NAME, RUN_KEY, app_id_key, run_command, same_run_command};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

/// Registers `claw_core::settings::APP_ID` so toasts show "Claw Control". Idempotent: running it
/// again just rewrites the same value.
pub fn register_toast_sender() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(app_id_key())?;
    key.set_value("DisplayName", &DISPLAY_NAME)?;
    Ok(())
}

/// The command that starts this very executable.
fn current_run_command() -> io::Result<String> {
    let exe = std::env::current_exe()?;
    let path = exe.to_str().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "exe path is not valid Unicode")
    })?;
    Ok(run_command(path))
}

/// True if Windows starts *this* executable at sign-in.
pub fn autostart_enabled() -> io::Result<bool> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = hkcu.open_subkey(RUN_KEY)?;
    Ok(match run.get_value::<String, _>(DISPLAY_NAME) {
        Ok(value) => same_run_command(&value, &current_run_command()?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e),
    })
}

/// Turns "start with Windows" on (for this executable's path) or off.
pub fn set_autostart(enabled: bool) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu.create_subkey(RUN_KEY)?;
    if enabled {
        run.set_value(DISPLAY_NAME, &current_run_command()?)
    } else {
        match run.delete_value(DISPLAY_NAME) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}
