//! The on-screen notice, as a Windows toast notification.
//!
//! Toasts are shown by Windows itself and never take keyboard focus, so a
//! game or Moonlight in front keeps it (CLAUDE.md rule). This needs no
//! `unsafe`: `notify-rust` uses the WinRT toast API through safe bindings.
//!
//! Known limits: Windows decides how long a toast stays (it ignores custom
//! timeouts), and Focus Assist may hold toasts back during full-screen games
//! (to check on the Claw).

use notify_rust::Notification;

/// Shows a short toast. Failures are returned, not fatal: a missing notice
/// must never stop a mode switch.
pub fn show_notice(title: &str, body: &str) -> Result<(), notify_rust::error::Error> {
    Notification::new()
        .app_id(claw_core::settings::APP_ID)
        .summary(title)
        .body(body)
        .show()?;
    Ok(())
}
