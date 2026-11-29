//! Switching the controller mode (SWITCH_MODE, phase 3), as described in
//! `docs/hid-protocol.md` ("How Claw Control sends it"):
//!
//! 1. [`send_switch`]: read the mode; if it is already the target, send
//!    nothing; otherwise send SWITCH_MODE once, echoing the M-key byte just
//!    read. No ACK is awaited.
//! 2. [`confirm_mode`]: read the mode again every 200 ms for up to 5 s,
//!    tolerating errors while the controller is off USB, until it reports
//!    the target.
//!
//! Step 2 takes the read as a closure because the caller reopens the channel
//! for every read (the device may have re-enumerated in between).

use std::fmt;
use std::time::{Duration, Instant};

use crate::ControllerMode;
use crate::channel::{ConfigChannel, ReadModeError, read_mode};
use crate::protocol::{ModeReport, switch_mode_request};

/// Pause between confirmation reads.
pub const CONFIRM_INTERVAL: Duration = Duration::from_millis(200);
/// How long to keep trying to confirm the new mode.
pub const CONFIRM_TIMEOUT: Duration = Duration::from_secs(5);

/// What [`send_switch`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchOutcome {
    /// The controller was already in the target mode: nothing was sent.
    AlreadyInMode(ModeReport),
    /// SWITCH_MODE was sent; `before` is what the controller reported first.
    Sent { before: ModeReport },
}

/// Why [`send_switch`] failed. If it is `Read`, nothing was sent.
#[derive(Debug, PartialEq, Eq)]
pub enum SwitchError<E> {
    /// Reading the current mode failed, so the switch was aborted.
    Read(ReadModeError<E>),
    /// Writing SWITCH_MODE failed. It may or may not have reached the
    /// controller: confirm by reading the mode, never by resending blindly.
    Send(E),
}

impl<E: fmt::Display> fmt::Display for SwitchError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "switch aborted, nothing sent: {e}"),
            Self::Send(e) => write!(
                f,
                "SWITCH_MODE write failed (it may still have arrived): {e}"
            ),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for SwitchError<E> {}

/// Reads the mode and, if it differs from `target`, sends SWITCH_MODE once.
pub fn send_switch<C: ConfigChannel>(
    channel: &mut C,
    target: ControllerMode,
) -> Result<SwitchOutcome, SwitchError<C::Error>> {
    let before = read_mode(channel).map_err(SwitchError::Read)?;
    if before.mode == target {
        return Ok(SwitchOutcome::AlreadyInMode(before));
    }
    channel
        .send(&switch_mode_request(target, &before))
        .map_err(SwitchError::Send)?;
    Ok(SwitchOutcome::Sent { before })
}

/// One confirmation read: when it happened (since the start) and its result.
#[derive(Debug, PartialEq, Eq)]
pub struct Attempt<E> {
    pub at: Duration,
    pub result: Result<ModeReport, E>,
}

/// Every confirmation read, in order. `confirmed` is the first read that
/// reported the target mode, if any.
#[derive(Debug, PartialEq, Eq)]
pub struct Confirmation<E> {
    pub confirmed: Option<ModeReport>,
    pub attempts: Vec<Attempt<E>>,
}

/// A whole switch: what [`send_switch`] did and, if SWITCH_MODE was sent,
/// every confirmation read. `E` is the read error type of the platform.
#[derive(Debug)]
pub struct SwitchReport<E> {
    pub outcome: SwitchOutcome,
    pub confirmation: Option<Confirmation<E>>,
}

/// Reads the mode until it reports `target` or [`CONFIRM_TIMEOUT`] passes.
pub fn confirm_mode<E>(
    target: ControllerMode,
    read: impl FnMut() -> Result<ModeReport, E>,
) -> Confirmation<E> {
    confirm_mode_with(target, read, Instant::now, std::thread::sleep)
}

/// [`confirm_mode`] with the clock and the sleep passed in, for tests.
fn confirm_mode_with<E>(
    target: ControllerMode,
    mut read: impl FnMut() -> Result<ModeReport, E>,
    mut now: impl FnMut() -> Instant,
    mut sleep: impl FnMut(Duration),
) -> Confirmation<E> {
    let start = now();
    let mut attempts = Vec::new();
    loop {
        // Pause first, also before the very first read: the controller is
        // given time after SWITCH_MODE (Linux waits 25 ms before any next
        // command; 200 ms is well past that).
        sleep(CONFIRM_INTERVAL);
        let result = read();
        let at = now().saturating_duration_since(start);
        let hit = matches!(&result, Ok(r) if r.mode == target);
        let report = result.as_ref().ok().copied();
        attempts.push(Attempt { at, result });
        if hit {
            return Confirmation {
                confirmed: report,
                attempts,
            };
        }
        if at >= CONFIRM_TIMEOUT {
            return Confirmation {
                confirmed: None,
                attempts,
            };
        }
    }
}

/// Final verdict on a switch, given what was read before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Target mode reached and the M-key byte is unchanged.
    Confirmed,
    /// Target mode reached, but the M-key byte differs from the one sent.
    MkeysChanged { before: u8, after: u8 },
    /// Target mode never seen within [`CONFIRM_TIMEOUT`].
    NotConfirmed,
}

impl<E> Confirmation<E> {
    /// Success means the target mode *and* the same M-key byte we echoed.
    pub fn verdict(&self, before: &ModeReport) -> Verdict {
        match self.confirmed {
            None => Verdict::NotConfirmed,
            Some(after) if after.mkeys_function == before.mkeys_function => Verdict::Confirmed,
            Some(after) => Verdict::MkeysChanged {
                before: before.mkeys_function,
                after: after.mkeys_function,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{PACKET_LEN, read_gamepad_mode_request};
    use std::cell::Cell;
    use std::collections::VecDeque;

    // --- send_switch -------------------------------------------------------

    /// Channel that answers one mode read and records what was sent.
    struct OneReply {
        reply: Option<[u8; PACKET_LEN]>,
        sent: Vec<[u8; PACKET_LEN]>,
        fail_second_send: bool,
    }

    fn one_reply(mode: u8, mkeys: u8) -> OneReply {
        let mut p = [0u8; PACKET_LEN];
        p[..7].copy_from_slice(&[0x10, 0x00, 0x00, 0x3C, 0x27, mode, mkeys]);
        OneReply {
            reply: Some(p),
            sent: Vec::new(),
            fail_second_send: false,
        }
    }

    impl ConfigChannel for OneReply {
        type Error = &'static str;
        fn discard_pending(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
        fn send(&mut self, packet: &[u8; PACKET_LEN]) -> Result<(), Self::Error> {
            if self.fail_second_send && !self.sent.is_empty() {
                return Err("write failed");
            }
            self.sent.push(*packet);
            Ok(())
        }
        fn receive(&mut self, buf: &mut [u8], _t: Duration) -> Result<usize, Self::Error> {
            Ok(match self.reply.take() {
                Some(p) => {
                    buf[..PACKET_LEN].copy_from_slice(&p);
                    PACKET_LEN
                }
                None => 0,
            })
        }
    }

    #[test]
    fn sends_read_then_switch_with_the_mkeys_byte_read() {
        let mut ch = one_reply(0x04, 0x02); // Desktop, M-key 0x02
        let outcome = send_switch(&mut ch, ControllerMode::XInput).unwrap();
        let before = ModeReport {
            mode: ControllerMode::Desktop,
            mkeys_function: 0x02,
        };
        assert_eq!(outcome, SwitchOutcome::Sent { before });
        assert_eq!(ch.sent.len(), 2);
        assert_eq!(ch.sent[0], read_gamepad_mode_request());
        assert_eq!(ch.sent[1][..7], [0x0F, 0x00, 0x00, 0x3C, 0x24, 0x01, 0x02]);
    }

    #[test]
    fn already_in_target_mode_sends_no_switch() {
        let mut ch = one_reply(0x01, 0x00);
        let outcome = send_switch(&mut ch, ControllerMode::XInput).unwrap();
        assert!(matches!(outcome, SwitchOutcome::AlreadyInMode(_)));
        assert_eq!(ch.sent, vec![read_gamepad_mode_request()], "only the read");
    }

    #[test]
    fn a_failed_read_aborts_before_any_switch_is_sent() {
        let mut ch = one_reply(0x01, 0x00);
        ch.reply = None; // controller never answers
        assert_eq!(
            send_switch(&mut ch, ControllerMode::Desktop),
            Err(SwitchError::Read(ReadModeError::Timeout))
        );
        assert_eq!(ch.sent, vec![read_gamepad_mode_request()], "no SWITCH_MODE");
    }

    #[test]
    fn unsupported_current_mode_aborts_the_switch() {
        let mut ch = one_reply(0x02, 0x00); // DInput: out of scope
        assert!(matches!(
            send_switch(&mut ch, ControllerMode::Desktop),
            Err(SwitchError::Read(ReadModeError::BadReply(_)))
        ));
        assert_eq!(ch.sent.len(), 1, "no SWITCH_MODE");
    }

    #[test]
    fn switch_errors_have_readable_messages() {
        let e: SwitchError<&str> = SwitchError::Read(ReadModeError::Timeout);
        assert_eq!(
            e.to_string(),
            "switch aborted, nothing sent: no mode reply within 25 ms"
        );
        let e: SwitchError<&str> = SwitchError::Send("busy");
        assert_eq!(
            e.to_string(),
            "SWITCH_MODE write failed (it may still have arrived): busy"
        );
    }

    #[test]
    fn a_failed_switch_write_is_reported_as_send() {
        let mut ch = one_reply(0x01, 0x00);
        ch.fail_second_send = true;
        assert_eq!(
            send_switch(&mut ch, ControllerMode::Desktop),
            Err(SwitchError::Send("write failed"))
        );
    }

    // --- confirm_mode ------------------------------------------------------

    /// Fake time: `sleep` advances it, reads take no time. `Cell` lets both
    /// closures (`now` and `sleep`) change `offset` through a shared `&self`:
    /// "interior mutability", since two closures cannot both hold `&mut`.
    struct FakeTime {
        start: Instant,
        offset: Cell<Duration>,
    }

    impl FakeTime {
        fn new() -> Self {
            Self {
                start: Instant::now(),
                offset: Cell::new(Duration::ZERO),
            }
        }
        fn now(&self) -> Instant {
            self.start + self.offset.get()
        }
        fn sleep(&self, d: Duration) {
            self.offset.set(self.offset.get() + d);
        }
    }

    fn report(mode: ControllerMode) -> ModeReport {
        ModeReport {
            mode,
            mkeys_function: 0x00,
        }
    }

    fn run(
        target: ControllerMode,
        script: Vec<Result<ModeReport, &'static str>>,
    ) -> Confirmation<&'static str> {
        let time = FakeTime::new();
        let mut script: VecDeque<_> = script.into();
        confirm_mode_with(
            target,
            || script.pop_front().unwrap_or(Err("not found")),
            || time.now(),
            |d| time.sleep(d),
        )
    }

    #[test]
    fn confirms_after_the_controller_drops_off_and_comes_back() {
        let c = run(
            ControllerMode::Desktop,
            vec![
                Ok(report(ControllerMode::XInput)), // not switched yet
                Err("not found"),                   // off USB
                Err("not found"),
                Ok(report(ControllerMode::Desktop)),
            ],
        );
        assert_eq!(c.confirmed, Some(report(ControllerMode::Desktop)));
        let times: Vec<_> = c.attempts.iter().map(|a| a.at.as_millis()).collect();
        assert_eq!(times, [200, 400, 600, 800], "first read only after a pause");
    }

    #[test]
    fn confirms_on_the_first_read_when_already_switched() {
        let c = run(
            ControllerMode::XInput,
            vec![Ok(report(ControllerMode::XInput))],
        );
        assert!(c.confirmed.is_some());
        assert_eq!(c.attempts.len(), 1);
    }

    #[test]
    fn gives_up_after_the_timeout_without_confirming() {
        let c = run(ControllerMode::Desktop, vec![]); // always "not found"
        assert_eq!(c.confirmed, None);
        // Reads at 200, 400, ..., 5000 ms: 25 reads, the last one at the timeout.
        assert_eq!(c.attempts.len(), 25);
        assert_eq!(c.attempts.last().unwrap().at, CONFIRM_TIMEOUT);
    }

    #[test]
    fn the_old_mode_alone_never_counts_as_confirmed() {
        let c = run(
            ControllerMode::Desktop,
            vec![Ok(report(ControllerMode::XInput)); 40],
        );
        assert_eq!(c.confirmed, None);
    }

    #[test]
    fn verdict_requires_the_same_mkeys_byte() {
        let before = report(ControllerMode::XInput); // M-key 0x00
        let ok = run(
            ControllerMode::Desktop,
            vec![Ok(report(ControllerMode::Desktop))],
        );
        assert_eq!(ok.verdict(&before), Verdict::Confirmed);

        let changed = run(
            ControllerMode::Desktop,
            vec![Ok(ModeReport {
                mode: ControllerMode::Desktop,
                mkeys_function: 0x01,
            })],
        );
        assert_eq!(
            changed.verdict(&before),
            Verdict::MkeysChanged {
                before: 0x00,
                after: 0x01
            }
        );

        let none = run(ControllerMode::Desktop, vec![]);
        assert_eq!(none.verdict(&before), Verdict::NotConfirmed);
    }
}
