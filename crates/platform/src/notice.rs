//! The on-screen notice, as a Windows toast notification.
//!
//! Toasts are shown by Windows itself and never take keyboard focus, so a
//! game or Moonlight in front keeps it (CLAUDE.md rule). This needs no
//! `unsafe`: `notify-rust` uses the WinRT toast API through safe bindings.

use notify_rust::{Notification, Timeout};

/// How long the notice stays up.
const NOTICE_MS: u32 = 2000;

/// Shows a short toast. Failures are returned, not fatal: a missing notice
/// must never stop a mode switch.
pub fn show_notice(title: &str, body: &str) -> Result<(), notify_rust::error::Error> {
    Notification::new()
        .summary(title)
        .body(body)
        .timeout(Timeout::Milliseconds(NOTICE_MS))
        .show()?;
    Ok(())
}
