//! The on-screen notice, as a Windows toast notification.
//!
//! Toasts are shown by Windows itself and never take keyboard focus, so a
//! game or Moonlight in front keeps it (CLAUDE.md rule). This needs no
//! `unsafe`: `notify-rust` uses the WinRT toast API through safe bindings.
//!
//! Sender: Windows drops toasts with a custom AppUserModelID unless a
//! Start-menu shortcut carries that id (seen on the Claw in v0.2.0). So the
//! caller says whether [`crate::settings::ensure_start_menu_shortcut`]
//! succeeded; without it the default sender ("Windows PowerShell") is used,
//! which always shows.
//!
//! Known limits: Windows decides how long a toast stays (it ignores custom
//! timeouts), and Focus Assist may hold toasts back during full-screen games.

use notify_rust::Notification;

/// Shows a short toast, as "Claw Control" if `own_sender`. Failures are
/// returned, not fatal: a missing notice must never stop a mode switch.
pub fn show_notice(
    title: &str,
    body: &str,
    own_sender: bool,
) -> Result<(), notify_rust::error::Error> {
    let mut toast = Notification::new();
    if own_sender {
        toast.app_id(claw_core::settings::APP_ID);
    }
    toast.summary(title).body(body).show()?;
    Ok(())
}
