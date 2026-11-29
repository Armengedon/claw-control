//! Windows adapters.
//!
//! This crate connects `claw-core` with the real hardware. So far: the
//! controller's configuration channel (`MI_01`, HID collection `FFA0:0001`),
//! reachable only through [`read_controller_mode`] and
//! [`switch_controller_mode`].
//! Still to come: the MSI button on `MI_02`, start with Windows.
//!
//! Reconnection: nothing here keeps a handle between operations. Each mode read
//! opens the channel, uses it and drops it, so a controller that disappeared and
//! came back (or never left) is simply found again on the next read.

pub mod buttons;
pub mod notice;

use std::fmt;
use std::time::Duration;

use claw_core::ControllerMode;
use claw_core::channel::{ConfigChannel, ReadModeError, read_mode};
use claw_core::device::{HidCollectionInfo, is_config_collection};
use claw_core::protocol::{ModeReport, PACKET_LEN};
use claw_core::switch::{Confirmation, SwitchError, SwitchOutcome, confirm_mode, send_switch};
use hidapi::{HidApi, HidDevice, HidError};

/// Why the configuration channel could not be used.
#[derive(Debug)]
pub enum ChannelError {
    /// The `FFA0:0001` collection of `VID_0DB0 PID_1901` is not present
    /// (controller unplugged, re-enumerating, or a different device).
    NotFound,
    /// Windows refused an operation on the HID device.
    Hid(HidError),
    /// Windows accepted fewer bytes than a full packet.
    ShortWrite(usize),
    /// Packets kept arriving while draining the queue before a read.
    DrainLimit,
}

/// Upper bound on queued packets dropped before a read. Windows keeps 32 input
/// reports per handle by default; this leaves room for more arriving meanwhile.
const MAX_DRAINED_PACKETS: usize = 256;

impl fmt::Display for ChannelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("controller config channel not found"),
            Self::Hid(e) => write!(f, "HID error: {e}"),
            Self::ShortWrite(n) => write!(f, "only {n} of {PACKET_LEN} bytes were written"),
            Self::DrainLimit => write!(
                f,
                "more than {MAX_DRAINED_PACKETS} queued packets while draining"
            ),
        }
    }
}

impl std::error::Error for ChannelError {}

impl From<HidError> for ChannelError {
    fn from(e: HidError) -> Self {
        Self::Hid(e)
    }
}

/// The open configuration channel. Dropping it closes the handle.
///
/// Private on purpose: `send` takes any 64 bytes, so the only ways in from
/// outside this crate are [`read_controller_mode`] (sends only
/// READ_GAMEPAD_MODE) and [`switch_controller_mode`] (READ_GAMEPAD_MODE, then
/// at most one verified SWITCH_MODE). Send policy in `docs/hid-protocol.md`.
struct HidConfigChannel {
    device: HidDevice,
}

impl HidConfigChannel {
    /// Finds and opens the configuration collection. Opens nothing else: per
    /// the send policy, no other collection is ever written to.
    fn open() -> Result<Self, ChannelError> {
        let api = HidApi::new()?;
        let info = api
            .device_list()
            .find(|d| {
                is_config_collection(&HidCollectionInfo {
                    vendor_id: d.vendor_id(),
                    product_id: d.product_id(),
                    interface_number: d.interface_number(),
                    usage_page: d.usage_page(),
                    usage: d.usage(),
                })
            })
            .ok_or(ChannelError::NotFound)?;
        Ok(Self {
            device: info.open_device(&api)?,
        })
    }
}

impl ConfigChannel for HidConfigChannel {
    type Error = ChannelError;

    /// Drains the input queue with non-blocking reads (hidapi `read_timeout`
    /// with 0 ms returns at once). `HidD_FlushQueue` would do it in one call
    /// but needs `unsafe` FFI, which the workspace forbids.
    fn discard_pending(&mut self) -> Result<(), Self::Error> {
        let mut buf = [0u8; PACKET_LEN];
        for _ in 0..MAX_DRAINED_PACKETS {
            if self.device.read_timeout(&mut buf, 0)? == 0 {
                return Ok(());
            }
        }
        Err(ChannelError::DrainLimit)
    }

    /// Byte 0 is the report ID (0x0F), which is what hidapi expects.
    ///
    /// Two quirks of hidapi's native Windows backend (2.6.7, `windows_native`):
    /// - `write` returns `Ok(0)` when `WriteFile` completes at once. The whole
    ///   report was sent; only the count is unknown. So `0` is success.
    /// - It pads or cuts the buffer to the collection's `OutputReportByteLength`
    ///   *before* sending. If that length were under 64 the device would get a
    ///   truncated packet, and the `ShortWrite` check below only notices after
    ///   the fact. hidapi does not expose that length, so this cannot be checked
    ///   up front without `unsafe`. Phase 2 on the Claw: no `ShortWrite`, and
    ///   the controller got at least bytes 0-4 (it answered). The full length
    ///   is not directly verified; see "Hardware results" in the protocol doc.
    fn send(&mut self, packet: &[u8; PACKET_LEN]) -> Result<(), Self::Error> {
        match self.device.write(packet)? {
            0 => Ok(()),
            n if n < PACKET_LEN => Err(ChannelError::ShortWrite(n)),
            _ => Ok(()),
        }
    }

    fn receive(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, Self::Error> {
        Ok(self.device.read_timeout(buf, timeout_ms(timeout))?)
    }
}

/// hidapi takes whole milliseconds; round up so a short remaining wait never
/// becomes 0 (which hidapi treats as "don't wait at all").
fn timeout_ms(timeout: Duration) -> i32 {
    let ms = timeout.as_micros().div_ceil(1000).max(1);
    i32::try_from(ms).unwrap_or(i32::MAX)
}

/// Opens the channel, asks for the mode once (read only) and closes it.
pub fn read_controller_mode() -> Result<ModeReport, ReadModeError<ChannelError>> {
    let mut channel = HidConfigChannel::open().map_err(ReadModeError::Channel)?;
    read_mode(&mut channel)
}

/// Result of [`switch_controller_mode`]: what was done, and, if SWITCH_MODE
/// was sent, every confirmation read that followed.
#[derive(Debug)]
pub struct SwitchReport {
    pub outcome: SwitchOutcome,
    pub confirmation: Option<Confirmation<ReadModeError<ChannelError>>>,
}

/// Switches the controller to `target` (gamepad ↔ Desktop only) and confirms.
///
/// The channel is closed right after SWITCH_MODE is sent, because the
/// controller may drop off USB. Each confirmation read opens it again, so a
/// re-enumerated controller is simply found again.
pub fn switch_controller_mode(
    target: ControllerMode,
) -> Result<SwitchReport, SwitchError<ChannelError>> {
    let outcome = {
        let mut channel =
            HidConfigChannel::open().map_err(|e| SwitchError::Read(ReadModeError::Channel(e)))?;
        send_switch(&mut channel, target)?
        // `channel` is dropped (closed) here, at the end of this block.
    };
    let confirmation = match outcome {
        SwitchOutcome::AlreadyInMode(_) => None,
        SwitchOutcome::Sent { .. } => Some(confirm_mode(target, read_controller_mode)),
    };
    Ok(SwitchReport {
        outcome,
        confirmation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_rounds_up_and_never_reaches_zero() {
        assert_eq!(timeout_ms(Duration::from_millis(25)), 25);
        assert_eq!(timeout_ms(Duration::from_micros(24_100)), 25);
        assert_eq!(timeout_ms(Duration::from_micros(300)), 1);
        assert_eq!(timeout_ms(Duration::ZERO), 1);
        assert_eq!(timeout_ms(Duration::from_secs(u64::MAX)), i32::MAX);
    }
}
