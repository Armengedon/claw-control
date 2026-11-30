//! Static RGB lights through WRITE_PROFILE_DATA (`0x21`), as pure bytes
//! functions. Backed by `docs/hid-protocol.md`, section "RGB lights
//! (WRITE_PROFILE_DATA 0x21)".
//!
//! This only writes the controller's RAM profile. SYNC_TO_ROM (`0x22`) is
//! deliberately not implemented: it likely writes the profile to flash, and
//! the project forbids persistent writes.

use crate::protocol::PACKET_LEN;

const OUTPUT_REPORT_ID: u8 = 0x0F;
const INPUT_REPORT_ID: u8 = 0x10;
const HEADER_TAIL: u8 = 0x3C;
const CMD_WRITE_PROFILE_DATA: u8 = 0x21;
const CMD_ACK: u8 = 0x06;
const PROFILE: u8 = 0x01;
/// Byte 8. HHD and HC send `0x20`; Linux sends `0x24` (open question).
/// Probably a write-length field: HHD/HC send 0x20 ("write 31 bytes"); Linux sends 0x24. Unconfirmed.
const WRITE_LEN: u8 = 0x20;
const FRAME_COUNT: u8 = 0x01;
const EFFECT_BYTE: u8 = 0x09;
const SPEED: u8 = 0x03;
const MAX_BRIGHTNESS: u8 = 100;

/// Number of light zones in a frame.
pub const ZONES: usize = 9;

/// An RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Firmware memory layout, chosen from bcdDevice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Old,
    New,
}

impl Layout {
    /// New layout: 1.66+ within major 1, 2.17+ within major 2, or major 3+.
    pub fn from_bcd_device(bcd: u16) -> Self {
        let major = bcd >> 8;
        let minor = bcd & 0xFF;
        let new = match major {
            0 => false,
            1 => minor >= 0x66,
            2 => minor >= 0x17,
            _ => true,
        };
        if new { Layout::New } else { Layout::Old }
    }

    /// RAM address of the RGB block for this layout.
    fn address(self) -> u16 {
        match self {
            Layout::Old => 0x01FA,
            Layout::New => 0x024A,
        }
    }
}

/// Builds a static RGB packet with one color per zone. Brightness is clamped
/// to `0..=100`.
pub fn static_zones(layout: Layout, brightness: u8, zones: [Rgb; ZONES]) -> [u8; PACKET_LEN] {
    let mut p = [0u8; PACKET_LEN];
    let addr = layout.address().to_be_bytes();
    p[..14].copy_from_slice(&[
        OUTPUT_REPORT_ID,
        0x00,
        0x00,
        HEADER_TAIL,
        CMD_WRITE_PROFILE_DATA,
        PROFILE,
        addr[0],
        addr[1],
        WRITE_LEN,
        0x00,
        FRAME_COUNT,
        EFFECT_BYTE,
        SPEED,
        brightness.min(MAX_BRIGHTNESS),
    ]);
    for (i, c) in zones.iter().enumerate() {
        let o = 14 + i * 3;
        p[o..o + 3].copy_from_slice(&[c.r, c.g, c.b]);
    }
    p
}

/// Builds a static RGB packet with every zone the same color.
pub fn static_color(layout: Layout, brightness: u8, color: Rgb) -> [u8; PACKET_LEN] {
    static_zones(layout, brightness, [color; ZONES])
}

/// Lights off: brightness 0 and every color 0.
pub fn off(layout: Layout) -> [u8; PACKET_LEN] {
    static_color(layout, 0, Rgb::default())
}

/// True if `reply` is the generic ACK `10 00 00 3C 06`.
pub fn is_ack(reply: &[u8]) -> bool {
    reply.len() == PACKET_LEN && reply[..5] == [INPUT_REPORT_ID, 0x00, 0x00, HEADER_TAIL, CMD_ACK]
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb {
        r: 0xFF,
        g: 0,
        b: 0,
    };

    #[test]
    fn golden_red_new_layout() {
        let p = static_color(Layout::New, 100, RED);
        let head = [
            0x0F, 0x00, 0x00, 0x3C, 0x21, 0x01, 0x02, 0x4A, 0x20, 0x00, 0x01, 0x09, 0x03, 0x64,
        ];
        assert_eq!(p[..14], head);
        for z in 0..ZONES {
            assert_eq!(p[14 + z * 3..17 + z * 3], [0xFF, 0x00, 0x00]);
        }
        assert!(p[41..].iter().all(|&b| b == 0));
    }

    #[test]
    fn old_layout_address() {
        let p = static_color(Layout::Old, 100, RED);
        assert_eq!(p[6..8], [0x01, 0xFA]);
    }

    #[test]
    fn layout_thresholds() {
        let cases = [
            (0x0165, Layout::Old),
            (0x0166, Layout::New),
            (0x0216, Layout::Old),
            (0x0217, Layout::New),
            (0x0230, Layout::New),
            (0x0300, Layout::New),
            (0x0100, Layout::Old),
            (0x0099, Layout::Old),
            (0x0411, Layout::New),
        ];
        for (bcd, want) in cases {
            assert_eq!(Layout::from_bcd_device(bcd), want, "bcd {bcd:#06x}");
        }
    }

    #[test]
    fn brightness_clamped() {
        assert_eq!(static_color(Layout::New, 255, RED)[13], 100);
        assert_eq!(static_color(Layout::New, 101, RED)[13], 100);
        assert_eq!(static_color(Layout::New, 42, RED)[13], 42);
    }

    #[test]
    fn per_zone_order() {
        let mut zones = [Rgb::default(); ZONES];
        zones[8] = Rgb { r: 1, g: 2, b: 3 };
        let p = static_zones(Layout::New, 50, zones);
        assert_eq!(p[38..41], [1, 2, 3]);
        assert!(p[14..38].iter().all(|&b| b == 0));
    }

    #[test]
    fn off_is_dark() {
        let p = off(Layout::New);
        assert_eq!(p[13], 0);
        assert!(p[14..].iter().all(|&b| b == 0));
    }

    #[test]
    fn ack_accept_and_reject() {
        let mut r = [0u8; PACKET_LEN];
        r[..5].copy_from_slice(&[0x10, 0x00, 0x00, 0x3C, 0x06]);
        assert!(is_ack(&r));
        r[4] = 0x27;
        assert!(!is_ack(&r));
        r[4] = 0x06;
        r[0] = 0x0F;
        assert!(!is_ack(&r));
        assert!(!is_ack(&[0x10, 0x00, 0x00, 0x3C, 0x06]));
    }
}
