//! Per-user Windows integration: Claw Control's Start-menu shortcut (which
//! carries its AppUserModelID, so toasts show "Claw Control") and "start with
//! Windows" (a shortcut in the user's Startup folder).
//!
//! Only per-user locations are touched (`%APPDATA%`, `HKCU`): no admin rights,
//! and the user can see and undo everything (the Start menu, Settings → Apps →
//! Startup, or deleting the shortcuts). Names and bytes come from
//! `claw_core::settings` and `claw_core::shortcut`.
//!
//! v0.2.0 used the `HKCU\…\Run` registry value instead; on the Claw that key
//! was owned by SYSTEM and Windows skipped it at sign-in. [`migrate_from_run_key`]
//! moves such a value to the Startup folder.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use claw_core::settings::{
    APP_ID, DISPLAY_NAME, RUN_KEY, START_MENU_DIR, STARTUP_DIR, shortcut_file_name,
};
use claw_core::shortcut::app_id_extra_data;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

/// `%APPDATA%\<relative>\Claw Control.lnk`.
fn shortcut_in(relative: &str) -> io::Result<PathBuf> {
    let appdata = std::env::var_os("APPDATA")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;
    Ok(Path::new(&appdata)
        .join(relative)
        .join(shortcut_file_name()))
}

/// Writes a shortcut to this executable at `path`, carrying [`APP_ID`].
fn write_shortcut(path: &Path) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut link = mslnk::ShellLink::new(&exe).map_err(io::Error::other)?;
    if let Some(dir) = exe.parent() {
        link.set_working_dir(Some(dir.to_string_lossy().into_owned()));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    link.create_lnk(path).map_err(io::Error::other)?;
    // mslnk stops after the strings; append the property block with the app
    // id and the terminal block (see claw_core::shortcut).
    OpenOptions::new()
        .append(true)
        .open(path)?
        .write_all(&app_id_extra_data(APP_ID))
}

/// Writes the same shortcut at any `path`, for `claw-probe shortcut` checks.
pub fn write_shortcut_at(path: &Path) -> io::Result<()> {
    write_shortcut(path)
}

/// Creates or refreshes the Start-menu shortcut (it also points Windows at
/// the current exe path if Claw Control was moved). Returns `Ok(())` only if
/// the shortcut is in place, which is what lets toasts use [`APP_ID`].
pub fn ensure_start_menu_shortcut() -> io::Result<()> {
    write_shortcut(&shortcut_in(START_MENU_DIR)?)
}

/// True if Windows will start Claw Control at sign-in.
pub fn autostart_enabled() -> io::Result<bool> {
    Ok(shortcut_in(STARTUP_DIR)?.exists())
}

/// Turns "start with Windows" on (a Startup-folder shortcut to this exe) or off.
pub fn set_autostart(enabled: bool) -> io::Result<()> {
    let path = shortcut_in(STARTUP_DIR)?;
    if enabled {
        write_shortcut(&path)
    } else {
        match fs::remove_file(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// If v0.2.0 left its `HKCU\…\Run` value, removes it and, since the user had
/// asked for autostart, creates the Startup-folder shortcut instead.
pub fn migrate_from_run_key() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_SET_VALUE) {
        Ok(key) => key,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    match run.get_raw_value(DISPLAY_NAME) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => {
            set_autostart(true)?;
            run.delete_value(DISPLAY_NAME)
        }
    }
}
