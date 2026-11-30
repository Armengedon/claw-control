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
///
/// Written to a temporary file next to it and then renamed into place, so a
/// crash never leaves a half-written shortcut in the Start menu or Startup
/// folder.
fn write_shortcut(path: &Path) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    // mslnk panics on paths that are not valid Unicode: refuse them first.
    let exe_str = exe
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "exe path is not Unicode"))?;
    let mut link = mslnk::ShellLink::new(exe_str).map_err(io::Error::other)?;
    if let Some(dir) = exe.parent().and_then(Path::to_str) {
        link.set_working_dir(Some(dir.to_owned()));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("lnk.tmp");
    let tmp_str = tmp
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "path is not Unicode"))?;
    link.create_lnk(tmp_str).map_err(io::Error::other)?;
    // mslnk stops after the strings; append the property block with the app
    // id and the terminal block (see claw_core::shortcut).
    OpenOptions::new()
        .append(true)
        .open(&tmp)?
        .write_all(&app_id_extra_data(APP_ID))?;
    // On Windows, rename replaces an existing file.
    fs::rename(&tmp, path)
}

/// Writes the same shortcut at any `path`, for `claw-probe shortcut` checks.
pub fn write_shortcut_at(path: &Path) -> io::Result<()> {
    write_shortcut(path)
}

/// Creates or refreshes the Start-menu shortcut (refreshing also follows the
/// exe if Claw Control was moved).
///
/// Returns `Ok(true)` only if the shortcut **already existed** before this
/// start and was refreshed. Only then may toasts use [`APP_ID`]: a shortcut
/// created just now may not be indexed by Windows yet, and a toast with an id
/// Windows does not know is dropped silently (v0.2.0 on the Claw).
pub fn ensure_start_menu_shortcut() -> io::Result<bool> {
    let path = shortcut_in(START_MENU_DIR)?;
    let existed = path.exists();
    write_shortcut(&path)?;
    Ok(existed)
}

/// True if Windows will start Claw Control at sign-in.
pub fn autostart_enabled() -> io::Result<bool> {
    Ok(shortcut_in(STARTUP_DIR)?.exists())
}

/// If autostart is on, rewrites the Startup shortcut so it points at the
/// current exe (in case Claw Control was moved).
pub fn refresh_autostart() -> io::Result<()> {
    if autostart_enabled()? {
        set_autostart(true)?;
    }
    Ok(())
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
///
/// The key is read with read access only, because on the Claw it is owned by
/// SYSTEM and write access may be refused. The shortcut is created first;
/// deleting the old value is a separate step that may fail without undoing it.
pub fn migrate_from_run_key() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        Ok(key) => key,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    match run.get_raw_value(DISPLAY_NAME) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(_) => set_autostart(true)?,
    }
    // Best effort: a leftover value is harmless (Windows skips it anyway).
    if let Ok(writable) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
        let _ = writable.delete_value(DISPLAY_NAME);
    }
    Ok(())
}
