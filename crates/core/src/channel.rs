//! The read-mode exchange with the controller, written against a trait so it
//! can be tested without hardware. `claw-platform` implements the trait on the
//! real `MI_01` `FFA0:0001` HID collection.
//!
//! Behaviour follows `docs/hid-protocol.md` ("READ_GAMEPAD_MODE", "Send
//! policy"): send the request, wait up to 25 ms for a GAMEPAD_MODE_ACK, ignore
//! unrelated packets (as Linux does), and fail with no default on anything else.

use std::fmt;
use std::time::{Duration, Instant};

use crate::protocol::{
    ModeReport, PACKET_LEN, ReplyError, parse_gamepad_mode_reply, read_gamepad_mode_request,
};

/// How long to wait for the GAMEPAD_MODE_ACK (Linux uses the same).
pub const READ_MODE_TIMEOUT: Duration = Duration::from_millis(25);

/// Safety cap on how many unrelated packets are skipped before giving up,
/// so a channel that floods packets cannot keep us looping.
const MAX_SKIPPED_PACKETS: usize = 32;

/// The controller's configuration channel: one 64-byte packet out, one in.
pub trait ConfigChannel {
    /// The adapter's own error type (e.g. a HID error on Windows).
    type Error;

    /// Sends one host → controller packet.
    fn send(&mut self, packet: &[u8; PACKET_LEN]) -> Result<(), Self::Error>;

    /// Waits up to `timeout` for one controller → host packet and writes it
    /// into `buf`. Returns the number of bytes received, `0` on timeout.
    fn receive(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, Self::Error>;
}

/// Why reading the mode failed. Every case means "mode unknown": the caller
/// must not fall back to a default.
#[derive(Debug, PartialEq, Eq)]
pub enum ReadModeError<E> {
    /// The channel itself failed (device gone, write refused...).
    Channel(E),
    /// No GAMEPAD_MODE_ACK within [`READ_MODE_TIMEOUT`].
    Timeout,
    /// A GAMEPAD_MODE_ACK arrived but reported a mode we do not use.
    BadReply(ReplyError),
}

impl<E: fmt::Display> fmt::Display for ReadModeError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Channel(e) => write!(f, "config channel error: {e}"),
            Self::Timeout => write!(
                f,
                "no mode reply within {} ms",
                READ_MODE_TIMEOUT.as_millis()
            ),
            Self::BadReply(e) => write!(f, "bad mode reply: {e}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ReadModeError<E> {}

/// Asks the controller for its current mode (READ_GAMEPAD_MODE, read only).
pub fn read_mode<C: ConfigChannel>(channel: &mut C) -> Result<ModeReport, ReadModeError<C::Error>> {
    channel
        .send(&read_gamepad_mode_request())
        .map_err(ReadModeError::Channel)?;

    let deadline = Instant::now() + READ_MODE_TIMEOUT;
    let mut buf = [0u8; PACKET_LEN];
    for _ in 0..=MAX_SKIPPED_PACKETS {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(ReadModeError::Timeout);
        }
        let n = channel
            .receive(&mut buf, remaining)
            .map_err(ReadModeError::Channel)?;
        if n == 0 {
            return Err(ReadModeError::Timeout);
        }
        match parse_gamepad_mode_reply(&buf[..n]) {
            Ok(report) => return Ok(report),
            // Not our reply (input report, orphan ACK, short packet): skip it.
            Err(
                ReplyError::WrongLength(_)
                | ReplyError::NotConfigReply
                | ReplyError::OtherCommand(_),
            ) => continue,
            Err(e @ ReplyError::UnsupportedMode(_)) => return Err(ReadModeError::BadReply(e)),
        }
    }
    Err(ReadModeError::Timeout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ControllerMode;
    use std::collections::VecDeque;

    /// What the fake channel does on each `receive` call.
    enum Rx {
        Packet(Vec<u8>),
        Timeout,
        Fail(&'static str),
    }

    /// In-memory channel: records what was sent, replays scripted replies.
    struct FakeChannel {
        sent: Vec<[u8; PACKET_LEN]>,
        replies: VecDeque<Rx>,
        fail_send: bool,
    }

    impl FakeChannel {
        fn new(replies: Vec<Rx>) -> Self {
            Self {
                sent: Vec::new(),
                replies: replies.into(),
                fail_send: false,
            }
        }
    }

    impl ConfigChannel for FakeChannel {
        type Error = &'static str;

        fn send(&mut self, packet: &[u8; PACKET_LEN]) -> Result<(), Self::Error> {
            if self.fail_send {
                return Err("unplugged");
            }
            self.sent.push(*packet);
            Ok(())
        }

        fn receive(&mut self, buf: &mut [u8], _timeout: Duration) -> Result<usize, Self::Error> {
            match self.replies.pop_front().unwrap_or(Rx::Timeout) {
                Rx::Packet(p) => {
                    buf[..p.len()].copy_from_slice(&p);
                    Ok(p.len())
                }
                Rx::Timeout => Ok(0),
                Rx::Fail(e) => Err(e),
            }
        }
    }

    fn packet(head: &[u8]) -> Vec<u8> {
        let mut p = vec![0u8; PACKET_LEN];
        p[..head.len()].copy_from_slice(head);
        p
    }

    fn mode_ack(mode: u8, mkeys: u8) -> Rx {
        Rx::Packet(packet(&[0x10, 0x00, 0x00, 0x3C, 0x27, mode, mkeys]))
    }

    #[test]
    fn sends_exactly_one_read_request_and_returns_the_mode() {
        let mut ch = FakeChannel::new(vec![mode_ack(0x04, 0x01)]);
        let report = read_mode(&mut ch).unwrap();
        assert_eq!(report.mode, ControllerMode::Desktop);
        assert_eq!(report.mkeys_function, 0x01);
        assert_eq!(ch.sent, vec![read_gamepad_mode_request()]);
    }

    #[test]
    fn skips_unrelated_packets_before_the_reply() {
        let mut ch = FakeChannel::new(vec![
            Rx::Packet(packet(&[0x10, 0x00, 0x00, 0x3C, 0x06])), // orphan ACK
            Rx::Packet(packet(&[0x01, 0x80, 0x80])),             // gamepad input
            Rx::Packet(vec![0x10, 0x00]),                        // short packet
            mode_ack(0x01, 0x00),
        ]);
        assert_eq!(read_mode(&mut ch).unwrap().mode, ControllerMode::XInput);
    }

    #[test]
    fn times_out_when_no_reply_arrives() {
        let mut ch = FakeChannel::new(vec![Rx::Timeout]);
        assert_eq!(read_mode(&mut ch), Err(ReadModeError::Timeout));
    }

    #[test]
    fn gives_up_after_too_many_unrelated_packets() {
        let flood = (0..=MAX_SKIPPED_PACKETS)
            .map(|_| Rx::Packet(packet(&[0x01])))
            .chain([mode_ack(0x01, 0)])
            .collect();
        let mut ch = FakeChannel::new(flood);
        assert_eq!(read_mode(&mut ch), Err(ReadModeError::Timeout));
    }

    #[test]
    fn unsupported_mode_is_an_error_not_a_default() {
        let mut ch = FakeChannel::new(vec![mode_ack(0x02, 0)]);
        assert_eq!(
            read_mode(&mut ch),
            Err(ReadModeError::BadReply(ReplyError::UnsupportedMode(0x02)))
        );
    }

    #[test]
    fn channel_errors_are_passed_up() {
        let mut ch = FakeChannel::new(vec![Rx::Fail("unplugged")]);
        assert_eq!(read_mode(&mut ch), Err(ReadModeError::Channel("unplugged")));

        let mut ch = FakeChannel::new(vec![]);
        ch.fail_send = true;
        assert_eq!(read_mode(&mut ch), Err(ReadModeError::Channel("unplugged")));
        assert!(ch.sent.is_empty());
    }

    #[test]
    fn errors_have_readable_messages() {
        let e: ReadModeError<&str> = ReadModeError::Timeout;
        assert_eq!(e.to_string(), "no mode reply within 25 ms");
        let e: ReadModeError<&str> = ReadModeError::Channel("unplugged");
        assert_eq!(e.to_string(), "config channel error: unplugged");
    }
}
