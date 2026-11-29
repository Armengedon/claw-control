//! The on-screen notice, as a Windows toast notification.
//!
//! Toasts are shown by Windows itself and never take keyboard focus, so a
//! game or Moonlight in front keeps it (CLAUDE.md rule). This needs no
//! `unsafe`: `notify-rust` uses the WinRT toast API through safe bindings.
//!
//! Known limits: Windows decides how long a toast stays (it ignores custom
//! timeouts). The sender shows as "Windows PowerShell": a custom app id makes
//! Windows drop the toast unless a Start-menu shortcut carries that id
//! (seen on the Claw in v0.2.0), and creating one needs `unsafe` COM calls,
//! which the project forbids. Focus Assist may hold toasts back during
//! full-screen games (to check on the Claw).

use notify_rust::Notification;

/// Shows a short toast. Failures are returned, not fatal: a missing notice
/// must never stop a mode switch.
pub fn show_notice(title: &str, body: &str) -> Result<(), notify_rust::error::Error> {
    Notification::new().summary(title).body(body).show()?;
    Ok(())
}
