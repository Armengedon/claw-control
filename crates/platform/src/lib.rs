//! Windows adapters.
//!
//! This crate connects `claw-core` with the real hardware. So far: the
//! controller's configuration channel (`MI_01`, HID collection `FFA0:0001`).
//! Still to come: the MSI button on `MI_02`, start with Windows.
//!
//! Reconnection: nothing here keeps a handle between operations. Each mode read
//! opens the channel, uses it and drops it, so a controller that disappeared and
//! came back (or never left) is simply found again on the next read.

use std::fmt;
use std::time::Duration;

use claw_core::channel::{ConfigChannel, ReadModeError, read_mode};
use claw_core::device::{HidCollectionInfo, is_config_collection};
use claw_core::protocol::{ModeReport, PACKET_LEN};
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
pub struct HidConfigChannel {
    device: HidDevice,
}

impl HidConfigChannel {
    /// Finds and opens the configuration collection. Opens nothing else: per
    /// the send policy, no other collection is ever written to.
    pub fn open() -> Result<Self, ChannelError> {
        let api = HidApi::new()?;
        let info = api
            .device_list()
            .find(|d| {
                is_config_collection(&HidCollectionInfo {
                    vendor_id: d.vendor_id(),
                    product_id: d.product_id(),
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

    fn send(&mut self, packet: &[u8; PACKET_LEN]) -> Result<(), Self::Error> {
        // Byte 0 is the report ID (0x0F), which is what hidapi expects.
        let written = self.device.write(packet)?;
        if written < PACKET_LEN {
            return Err(ChannelError::ShortWrite(written));
        }
        Ok(())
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
