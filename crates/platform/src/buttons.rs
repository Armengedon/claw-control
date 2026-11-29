//! How the MSI button reaches Windows: WMI `MSI_Event` (listen only).
//!
//! Handheld Companion listens for the WMI class `MSI_Event` in `root\WMI`
//! (event codes 41 and 88 on its Claw builds). This module only *listens*:
//! nothing is sent to the controller or to the EC.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::time::Duration;

use claw_core::buttons::{MsiButton, decode_msi_event};
use wmi::{Variant, WMIConnection, WMIError};

/// Pause before subscribing again after the WMI subscription ends or fails.
const RESUBSCRIBE_DELAY: Duration = Duration::from_secs(5);

/// Calls `on_button` for every decoded front-button press, forever.
/// Re-subscribes after any failure, so a restarted WMI provider is survived.
pub fn watch_buttons_forever(mut on_button: impl FnMut(MsiButton)) -> ! {
    loop {
        // Errors and the end of a subscription both lead to a retry.
        let _ = watch_msi_events(|event| {
            if let Ok(props) = event
                && let Some(Variant::UI4(code)) = props.get("MSIEvt")
                && let Some(button) = decode_msi_event(*code)
            {
                on_button(button);
            }
            ControlFlow::Continue(())
        });
        std::thread::sleep(RESUBSCRIBE_DELAY);
    }
}

/// The WMI namespace and event class MSI's firmware raises events in.
const NAMESPACE: &str = "root\\WMI";
const QUERY: &str = "SELECT * FROM MSI_Event";

/// One `MSI_Event` as its raw property map, or the error reading it.
pub type RawMsiEvent = Result<HashMap<String, Variant>, WMIError>;

/// Blocks, calling `on_event` for every `MSI_Event`, until it returns
/// `ControlFlow::Break(())`. Fails only if the subscription itself fails.
///
/// One subscription only: if the stream ends or the subscription fails (e.g.
/// the WMI provider restarts), this returns and the caller must subscribe
/// again. The future tray app will do that in its own retry loop.
///
/// A callback rather than a returned iterator: the event stream borrows the
/// WMI connection, so the connection must live in this function's scope for
/// as long as events are read (Rust's borrow checker enforces exactly that).
pub fn watch_msi_events(
    mut on_event: impl FnMut(RawMsiEvent) -> ControlFlow<()>,
) -> Result<(), WMIError> {
    let con = WMIConnection::with_namespace_path(NAMESPACE)?;
    for event in con.raw_notification::<HashMap<String, Variant>>(QUERY)? {
        if on_event(event).is_break() {
            break;
        }
    }
    Ok(())
}
