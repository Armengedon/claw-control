//! The read-mode exchange with the controller, written against a trait so it
//! can be tested without hardware. `claw-platform` implements the trait on the
//! real `MI_01` `FFA0:0001` HID collection.
//!
//! Behaviour follows `docs/hid-protocol.md` ("READ_GAMEPAD_MODE", "Send
//! policy"): drop anything already queued, send the request, wait up to 25 ms
//! for a GAMEPAD_MODE_ACK, skip unrelated packets (as Linux does), and fail with
//! no default on anything else.

use std::fmt;
use std::time::{Duration, Instant};

use crate::protocol::{
    ModeReport, PACKET_LEN, ReplyError, parse_gamepad_mode_reply, read_gamepad_mode_request,
};

/// How long to wait for the GAMEPAD_MODE_ACK (Linux uses the same).
pub const READ_MODE_TIMEOUT: Duration = Duration::from_millis(25);

/// At most this many unrelated packets are skipped while waiting; the next
/// unrelated one ends the read, so a flood cannot keep us looping.
pub const MAX_SKIPPED_PACKETS: usize = 32;

/// The controller's configuration channel: one 64-byte packet out, one in.
pub trait ConfigChannel {
    /// The adapter's own error type (e.g. a HID error on Windows).
    type Error;

    /// Throws away every packet already received but not yet read, so a late
    /// reply to an earlier request can never be taken as the current one.
    fn discard_pending(&mut self) -> Result<(), Self::Error>;

    /// Sends one host → controller packet.
    fn send(&mut self, packet: &[u8; PACKET_LEN]) -> Result<(), Self::Error>;

    /// Waits up to `timeout` for one controller → host packet and writes it
    /// into `buf`. Returns the number of bytes written into `buf` (never more
    /// than `buf.len()`), or `0` on timeout.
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
    /// More than [`MAX_SKIPPED_PACKETS`] unrelated packets arrived first.
    TooManyUnrelatedPackets,
    /// A GAMEPAD_MODE_ACK arrived but reported a mode we do not use.
    BadReply(ReplyError),
    /// The adapter claimed to receive more bytes than the buffer holds
    /// (a bug in the adapter, reported instead of panicking).
    AdapterOverrun(usize),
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
            Self::TooManyUnrelatedPackets => write!(
                f,
                "more than {MAX_SKIPPED_PACKETS} unrelated packets before the mode reply"
            ),
            Self::BadReply(e) => write!(f, "bad mode reply: {e}"),
            Self::AdapterOverrun(n) => {
                write!(
                    f,
                    "adapter reported {n} bytes for a {PACKET_LEN}-byte buffer"
                )
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ReadModeError<E> {}

/// Asks the controller for its current mode (READ_GAMEPAD_MODE, read only).
pub fn read_mode<C: ConfigChannel>(channel: &mut C) -> Result<ModeReport, ReadModeError<C::Error>> {
    read_mode_with_clock(channel, Instant::now)
}

/// [`read_mode`] with the clock passed in, so the deadline can be tested.
fn read_mode_with_clock<C: ConfigChannel>(
    channel: &mut C,
    mut now: impl FnMut() -> Instant,
) -> Result<ModeReport, ReadModeError<C::Error>> {
    channel.discard_pending().map_err(ReadModeError::Channel)?;
    channel
        .send(&read_gamepad_mode_request())
        .map_err(ReadModeError::Channel)?;

    let deadline = now() + READ_MODE_TIMEOUT;
    let mut buf = [0u8; PACKET_LEN];
    let mut skipped = 0;
    loop {
        let remaining = deadline.saturating_duration_since(now());
        if remaining.is_zero() {
            return Err(ReadModeError::Timeout);
        }
        let n = channel
            .receive(&mut buf, remaining)
            .map_err(ReadModeError::Channel)?;
        if n == 0 {
            return Err(ReadModeError::Timeout);
        }
        let packet = buf.get(..n).ok_or(ReadModeError::AdapterOverrun(n))?;
        match parse_gamepad_mode_reply(packet) {
            Ok(report) => return Ok(report),
            // Not our reply (input report, orphan ACK, short packet): skip it.
            Err(
                ReplyError::WrongLength(_)
                | ReplyError::NotConfigReply
                | ReplyError::OtherCommand(_),
            ) => {
                skipped += 1;
                if skipped > MAX_SKIPPED_PACKETS {
                    return Err(ReadModeError::TooManyUnrelatedPackets);
                }
            }
            Err(e @ ReplyError::UnsupportedMode(_)) => return Err(ReadModeError::BadReply(e)),
        }
    }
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
        /// Claims more bytes than the buffer holds (a buggy adapter).
        Overrun,
    }

    /// Everything the fake saw, in order, to check the exchange's shape.
    #[derive(Debug, PartialEq)]
    enum Call {
        Discard,
        Send([u8; PACKET_LEN]),
        Receive(Duration),
    }

    /// In-memory channel: records calls, replays scripted replies. `pending`
    /// models packets already queued before the read starts.
    struct FakeChannel {
        calls: Vec<Call>,
        pending: VecDeque<Rx>,
        replies: VecDeque<Rx>,
        fail_send: bool,
    }

    impl FakeChannel {
        fn new(replies: Vec<Rx>) -> Self {
            Self {
                calls: Vec::new(),
                pending: VecDeque::new(),
                replies: replies.into(),
                fail_send: false,
            }
        }
    }

    impl ConfigChannel for FakeChannel {
        type Error = &'static str;

        fn discard_pending(&mut self) -> Result<(), Self::Error> {
            self.calls.push(Call::Discard);
            self.pending.clear();
            Ok(())
        }

        fn send(&mut self, packet: &[u8; PACKET_LEN]) -> Result<(), Self::Error> {
            if self.fail_send {
                return Err("unplugged");
            }
            self.calls.push(Call::Send(*packet));
            Ok(())
        }

        fn receive(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, Self::Error> {
            self.calls.push(Call::Receive(timeout));
            let next = self
                .pending
                .pop_front()
                .or_else(|| self.replies.pop_front());
            match next.unwrap_or(Rx::Timeout) {
                Rx::Packet(p) => {
                    buf[..p.len()].copy_from_slice(&p);
                    Ok(p.len())
                }
                Rx::Timeout => Ok(0),
                Rx::Fail(e) => Err(e),
                Rx::Overrun => Ok(buf.len() + 1),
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

    fn unrelated() -> Rx {
        Rx::Packet(packet(&[0x01, 0x80, 0x80]))
    }

    /// A clock that moves forward by `step` every time it is read.
    fn ticking_clock(step: Duration) -> impl FnMut() -> Instant {
        let mut t = Instant::now();
        move || {
            let now = t;
            t += step;
            now
        }
    }

    #[test]
    fn discards_then_sends_one_request_then_returns_the_mode() {
        let mut ch = FakeChannel::new(vec![mode_ack(0x04, 0x01)]);
        let report = read_mode(&mut ch).unwrap();
        assert_eq!(report.mode, ControllerMode::Desktop);
        assert_eq!(report.mkeys_function, 0x01);
        assert_eq!(ch.calls[0], Call::Discard);
        assert_eq!(ch.calls[1], Call::Send(read_gamepad_mode_request()));
        assert_eq!(ch.calls.len(), 3, "one receive: {:?}", ch.calls);
    }

    #[test]
    fn a_stale_reply_queued_before_the_request_is_not_used() {
        let mut ch = FakeChannel::new(vec![mode_ack(0x01, 0x00)]);
        ch.pending.push_back(mode_ack(0x04, 0x02)); // late reply to an old read
        let report = read_mode(&mut ch).unwrap();
        assert_eq!(report.mode, ControllerMode::XInput);
        assert_eq!(report.mkeys_function, 0x00);
    }

    #[test]
    fn skips_unrelated_packets_before_the_reply() {
        let mut ch = FakeChannel::new(vec![
            Rx::Packet(packet(&[0x10, 0x00, 0x00, 0x3C, 0x06])), // orphan ACK
            unrelated(),                                         // gamepad input
            Rx::Packet(vec![0x10, 0x00]),                        // short packet
            mode_ack(0x01, 0x00),
        ]);
        assert_eq!(read_mode(&mut ch).unwrap().mode, ControllerMode::XInput);
    }

    #[test]
    fn skips_exactly_max_unrelated_packets_and_no_more() {
        let script = |n| -> Vec<Rx> {
            (0..n)
                .map(|_| unrelated())
                .chain([mode_ack(0x01, 0)])
                .collect()
        };
        let clock = || ticking_clock(Duration::ZERO);

        let mut ch = FakeChannel::new(script(MAX_SKIPPED_PACKETS));
        assert!(read_mode_with_clock(&mut ch, clock()).is_ok());

        let mut ch = FakeChannel::new(script(MAX_SKIPPED_PACKETS + 1));
        assert_eq!(
            read_mode_with_clock(&mut ch, clock()),
            Err(ReadModeError::TooManyUnrelatedPackets)
        );
    }

    #[test]
    fn times_out_when_no_reply_arrives() {
        let mut ch = FakeChannel::new(vec![Rx::Timeout]);
        assert_eq!(read_mode(&mut ch), Err(ReadModeError::Timeout));
    }

    #[test]
    fn the_wait_shrinks_and_the_deadline_ends_the_read() {
        // Clock read at: deadline (t=0), then before each receive (10, 20, 30 ms).
        let mut ch = FakeChannel::new(vec![unrelated(), unrelated(), mode_ack(0x01, 0)]);
        let result = read_mode_with_clock(&mut ch, ticking_clock(Duration::from_millis(10)));
        assert_eq!(result, Err(ReadModeError::Timeout));
        let waits: Vec<_> = ch
            .calls
            .iter()
            .filter_map(|c| match c {
                Call::Receive(t) => Some(*t),
                _ => None,
            })
            .collect();
        assert_eq!(waits, [Duration::from_millis(15), Duration::from_millis(5)]);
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
    fn an_adapter_overrun_is_an_error_not_a_panic() {
        let mut ch = FakeChannel::new(vec![Rx::Overrun]);
        assert_eq!(
            read_mode(&mut ch),
            Err(ReadModeError::AdapterOverrun(PACKET_LEN + 1))
        );
    }

    #[test]
    fn channel_errors_are_passed_up() {
        let mut ch = FakeChannel::new(vec![Rx::Fail("unplugged")]);
        assert_eq!(read_mode(&mut ch), Err(ReadModeError::Channel("unplugged")));

        let mut ch = FakeChannel::new(vec![]);
        ch.fail_send = true;
        assert_eq!(read_mode(&mut ch), Err(ReadModeError::Channel("unplugged")));
        assert!(!ch.calls.iter().any(|c| matches!(c, Call::Send(_))));
    }

    #[test]
    fn errors_have_readable_messages() {
        let cases: [(ReadModeError<&str>, &str); 5] = [
            (ReadModeError::Timeout, "no mode reply within 25 ms"),
            (
                ReadModeError::Channel("unplugged"),
                "config channel error: unplugged",
            ),
            (
                ReadModeError::TooManyUnrelatedPackets,
                "more than 32 unrelated packets before the mode reply",
            ),
            (
                ReadModeError::BadReply(ReplyError::UnsupportedMode(0x02)),
                "bad mode reply: unsupported mode byte 0x02",
            ),
            (
                ReadModeError::AdapterOverrun(65),
                "adapter reported 65 bytes for a 64-byte buffer",
            ),
        ];
        for (e, msg) in cases {
            assert_eq!(e.to_string(), msg);
        }
    }
}
