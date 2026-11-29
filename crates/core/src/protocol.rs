//! Configuration protocol of the controller's vendor HID channel
//! (`MI_01`, usage `FFA0:0001`), as pure bytes → bytes functions.
//!
//! Every byte here is backed by `docs/hid-protocol.md` (sections "Packet
//! format" and "Commands"). Only the commands in "Used by Claw Control" may be
//! built here: READ_GAMEPAD_MODE and SWITCH_MODE (verified, phase 3).

use std::fmt;

use crate::ControllerMode;

/// Every configuration packet, in both directions, is exactly this long
/// (report ID included).
pub const PACKET_LEN: usize = 64;

/// Byte 0 of host → controller packets (HID output report ID).
const OUTPUT_REPORT_ID: u8 = 0x0F;
/// Byte 0 of controller → host packets (HID input report ID).
const INPUT_REPORT_ID: u8 = 0x10;
/// Bytes 1 and 2 are `0x00`; byte 3 is this fixed tail.
const HEADER_TAIL: u8 = 0x3C;

/// READ_GAMEPAD_MODE: asks for the current mode. No payload.
const CMD_READ_GAMEPAD_MODE: u8 = 0x26;
/// GAMEPAD_MODE_ACK: the reply to READ_GAMEPAD_MODE.
const CMD_GAMEPAD_MODE_ACK: u8 = 0x27;
/// SWITCH_MODE: payload `[mode, mkeys_function]`.
const CMD_SWITCH_MODE: u8 = 0x24;

/// Mode bytes on the wire that Claw Control uses. `0x02` (DInput) and `0x03`
/// ("MSI" mode) exist but are out of scope, so a reply with them is rejected.
const MODE_XINPUT: u8 = 0x01;
const MODE_DESKTOP: u8 = 0x04;

/// What the controller reported in a GAMEPAD_MODE_ACK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeReport {
    pub mode: ControllerMode,
    /// M-key function byte, kept raw: the sources disagree on its meaning, so
    /// it is only ever echoed back to the controller, never interpreted.
    pub mkeys_function: u8,
}

/// Why a packet was not accepted as a GAMEPAD_MODE_ACK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyError {
    /// Not 64 bytes long.
    WrongLength(usize),
    /// Byte 0 is not `0x10` or bytes 1–3 are not `00 00 3C`: not a
    /// configuration reply at all (e.g. a gamepad input report).
    NotConfigReply,
    /// A configuration reply, but to another command (byte 4 shown).
    OtherCommand(u8),
    /// A mode reply whose mode byte is not one we use (`0x01` or `0x04`).
    UnsupportedMode(u8),
}

impl fmt::Display for ReplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength(n) => write!(f, "reply is {n} bytes, expected {PACKET_LEN}"),
            Self::NotConfigReply => f.write_str("not a configuration reply"),
            Self::OtherCommand(c) => write!(f, "reply to command {c:#04x}, not to the mode read"),
            Self::UnsupportedMode(m) => write!(f, "unsupported mode byte {m:#04x}"),
        }
    }
}

/// Lets callers pass a `ReplyError` up with `?` into a general error type.
impl std::error::Error for ReplyError {}

/// The full READ_GAMEPAD_MODE packet: `0F 00 00 3C 26` followed by zeros.
pub fn read_gamepad_mode_request() -> [u8; PACKET_LEN] {
    let mut packet = [0u8; PACKET_LEN];
    packet[..5].copy_from_slice(&[
        OUTPUT_REPORT_ID,
        0x00,
        0x00,
        HEADER_TAIL,
        CMD_READ_GAMEPAD_MODE,
    ]);
    packet
}

/// Parses a packet read from the controller as a GAMEPAD_MODE_ACK.
///
/// Any failure means the read failed: per "Send policy" the caller must not
/// fall back to a default mode or M-key byte.
pub fn parse_gamepad_mode_reply(packet: &[u8]) -> Result<ModeReport, ReplyError> {
    if packet.len() != PACKET_LEN {
        return Err(ReplyError::WrongLength(packet.len()));
    }
    if packet[..4] != [INPUT_REPORT_ID, 0x00, 0x00, HEADER_TAIL] {
        return Err(ReplyError::NotConfigReply);
    }
    if packet[4] != CMD_GAMEPAD_MODE_ACK {
        return Err(ReplyError::OtherCommand(packet[4]));
    }
    let mode = match packet[5] {
        MODE_XINPUT => ControllerMode::XInput,
        MODE_DESKTOP => ControllerMode::Desktop,
        other => return Err(ReplyError::UnsupportedMode(other)),
    };
    Ok(ModeReport {
        mode,
        mkeys_function: packet[6],
    })
}

/// The mode byte sent and received for each mode we support.
fn mode_byte(mode: ControllerMode) -> u8 {
    match mode {
        ControllerMode::XInput => MODE_XINPUT,
        ControllerMode::Desktop => MODE_DESKTOP,
    }
}

/// The full SWITCH_MODE packet: `0F 00 00 3C 24 <mode> <mkeys>` + zeros.
///
/// `mkeys_function` must be the byte just read with READ_GAMEPAD_MODE (send
/// policy); taking a [`ModeReport`] makes that the only way to get one.
pub fn switch_mode_request(target: ControllerMode, current: &ModeReport) -> [u8; PACKET_LEN] {
    let mut packet = [0u8; PACKET_LEN];
    packet[..7].copy_from_slice(&[
        OUTPUT_REPORT_ID,
        0x00,
        0x00,
        HEADER_TAIL,
        CMD_SWITCH_MODE,
        mode_byte(target),
        current.mkeys_function,
    ]);
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reply as the controller would send it, with the given bytes 4..=6.
    fn reply(cmd: u8, mode: u8, mkeys: u8) -> [u8; PACKET_LEN] {
        let mut p = [0u8; PACKET_LEN];
        p[..7].copy_from_slice(&[0x10, 0x00, 0x00, 0x3C, cmd, mode, mkeys]);
        p
    }

    #[test]
    fn switch_requests_match_the_verified_bytes() {
        // docs/hid-protocol.md, "Verification": hhd's CLAW_SET_XINPUT and
        // CLAW_SET_DESKTOP, which use M-key byte 0x00 like our Claw.
        let read = |mode| ModeReport {
            mode,
            mkeys_function: 0x00,
        };
        let to_gamepad =
            switch_mode_request(ControllerMode::XInput, &read(ControllerMode::Desktop));
        let to_desktop =
            switch_mode_request(ControllerMode::Desktop, &read(ControllerMode::XInput));
        assert_eq!(to_gamepad[..7], [0x0F, 0x00, 0x00, 0x3C, 0x24, 0x01, 0x00]);
        assert_eq!(to_desktop[..7], [0x0F, 0x00, 0x00, 0x3C, 0x24, 0x04, 0x00]);
        for p in [to_gamepad, to_desktop] {
            assert!(p[7..].iter().all(|&b| b == 0), "padding must be zeros");
        }
    }

    #[test]
    fn switch_request_echoes_the_mkeys_byte_it_read() {
        let read = ModeReport {
            mode: ControllerMode::XInput,
            mkeys_function: 0x02,
        };
        assert_eq!(switch_mode_request(ControllerMode::Desktop, &read)[6], 0x02);
    }

    #[test]
    fn mode_bytes_round_trip_through_the_reply_parser() {
        for mode in ControllerMode::ALL {
            assert_eq!(
                parse_gamepad_mode_reply(&reply(0x27, mode_byte(mode), 0)).map(|r| r.mode),
                Ok(mode)
            );
        }
    }

    #[test]
    fn read_request_is_the_documented_packet() {
        let p = read_gamepad_mode_request();
        assert_eq!(p.len(), 64);
        assert_eq!(p[..5], [0x0F, 0x00, 0x00, 0x3C, 0x26]);
        assert!(p[5..].iter().all(|&b| b == 0), "payload must be all zeros");
    }

    #[test]
    fn parses_both_modes_and_keeps_mkeys_raw() {
        for (byte, mode) in [
            (0x01, ControllerMode::XInput),
            (0x04, ControllerMode::Desktop),
        ] {
            assert_eq!(
                parse_gamepad_mode_reply(&reply(0x27, byte, 0x02)),
                Ok(ModeReport {
                    mode,
                    mkeys_function: 0x02
                })
            );
        }
    }

    #[test]
    fn rejects_unsupported_modes_including_dinput_and_msi() {
        for byte in [0x00, 0x02, 0x03, 0x05, 0xFF] {
            assert_eq!(
                parse_gamepad_mode_reply(&reply(0x27, byte, 0)),
                Err(ReplyError::UnsupportedMode(byte))
            );
        }
    }

    #[test]
    fn rejects_wrong_length() {
        let p = reply(0x27, 0x01, 0);
        assert_eq!(
            parse_gamepad_mode_reply(&p[..63]),
            Err(ReplyError::WrongLength(63))
        );
        assert_eq!(
            parse_gamepad_mode_reply(&[]),
            Err(ReplyError::WrongLength(0))
        );
        let mut too_long = p.to_vec();
        too_long.push(0);
        assert_eq!(
            parse_gamepad_mode_reply(&too_long),
            Err(ReplyError::WrongLength(65))
        );
    }

    #[test]
    fn errors_have_readable_messages() {
        assert_eq!(
            ReplyError::WrongLength(63).to_string(),
            "reply is 63 bytes, expected 64"
        );
        assert_eq!(
            ReplyError::NotConfigReply.to_string(),
            "not a configuration reply"
        );
        assert_eq!(
            ReplyError::OtherCommand(0x06).to_string(),
            "reply to command 0x06, not to the mode read"
        );
        assert_eq!(
            ReplyError::UnsupportedMode(0x03).to_string(),
            "unsupported mode byte 0x03"
        );
    }

    #[test]
    fn rejects_packets_that_are_not_config_replies() {
        let mut gamepad_input = reply(0x27, 0x01, 0);
        gamepad_input[0] = 0x01;
        let mut our_own_request = reply(0x27, 0x01, 0);
        our_own_request[0] = 0x0F;
        let mut bad_tail = reply(0x27, 0x01, 0);
        bad_tail[3] = 0x3D;
        let mut bad_padding = reply(0x27, 0x01, 0);
        bad_padding[1] = 0x01;
        for p in [gamepad_input, our_own_request, bad_tail, bad_padding] {
            assert_eq!(
                parse_gamepad_mode_reply(&p),
                Err(ReplyError::NotConfigReply)
            );
        }
    }

    #[test]
    fn rejects_replies_to_other_commands() {
        // 0x06 is the generic ACK, e.g. an orphan ACK from an earlier command.
        assert_eq!(
            parse_gamepad_mode_reply(&reply(0x06, 0x01, 0)),
            Err(ReplyError::OtherCommand(0x06))
        );
    }
}
