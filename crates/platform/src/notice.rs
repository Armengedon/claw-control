//! The on-screen notice, as a Windows toast notification.
//!
//! Toasts are shown by Windows itself and never take keyboard focus, so a
//! game or Moonlight in front keeps it (CLAUDE.md rule). This needs no
//! `unsafe`: `notify-rust` uses the WinRT toast API through safe bindings.
//!
//! Known limits: Windows decides how long a toast stays (it ignores custom
//! timeouts), the sender is shown as Windows PowerShell until Claw Control
//! registers its own app id (needs an installer shortcut), and Focus Assist
//! may hold toasts back during full-screen games (to check on the Claw).

use notify_rust::Notification;

/// Shows a short toast. Failures are returned, not fatal: a missing notice
/// must never stop a mode switch.
pub fn show_notice(title: &str, body: &str) -> Result<(), notify_rust::error::Error> {
    Notification::new().summary(title).body(body).show()?;
    Ok(())
}
