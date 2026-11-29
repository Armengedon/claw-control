//! What the on-screen notice says. Pure, so both the decision (what a switch
//! result means for the user) and the wording are tested here; the app only
//! shows it.

use std::fmt;

use crate::ControllerMode;
use crate::switch::{SwitchError, SwitchOutcome, SwitchReport, Verdict};

/// Something the user should see after pressing the MSI button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeEvent {
    /// The controller switched to this mode (confirmed by a read).
    Switched(ControllerMode),
    /// It switched, but something looks off (shown in the body).
    SwitchedWithWarning(ControllerMode, String),
    /// It was already in this mode, so nothing was sent.
    AlreadyIn(ControllerMode),
    /// The switch failed or could not be confirmed; the reason is shown.
    Failed(String),
}

impl NoticeEvent {
    /// The MSI button was pressed but the controller could not be read.
    pub fn controller_not_found() -> Self {
        Self::Failed("Controller not found.".to_owned())
    }
}

/// What a finished switch to `target` means for the user.
pub fn notice_for<R, E: fmt::Display>(
    target: ControllerMode,
    result: &Result<SwitchReport<R>, SwitchError<E>>,
) -> NoticeEvent {
    let report = match result {
        Err(SwitchError::Read(e)) => return NoticeEvent::Failed(e.to_string()),
        Err(SwitchError::Send(e)) => return NoticeEvent::Failed(format!("Write failed: {e}")),
        Ok(report) => report,
    };
    match (&report.outcome, &report.confirmation) {
        (SwitchOutcome::AlreadyInMode(r), _) => NoticeEvent::AlreadyIn(r.mode),
        (SwitchOutcome::Sent { before }, Some(c)) => match c.verdict(before) {
            Verdict::Confirmed => NoticeEvent::Switched(target),
            Verdict::MkeysChanged { .. } => NoticeEvent::SwitchedWithWarning(
                target,
                "M-key setting changed during the switch.".to_owned(),
            ),
            Verdict::NotConfirmed => NoticeEvent::Failed("Switch not confirmed.".to_owned()),
        },
        (SwitchOutcome::Sent { .. }, None) => {
            NoticeEvent::Failed("Switch not confirmed.".to_owned())
        }
    }
}

/// Title and body of the notice.
pub fn notice_text(event: &NoticeEvent) -> (String, String) {
    match event {
        NoticeEvent::Switched(mode) => (format!("{mode} mode"), hint(*mode).to_owned()),
        NoticeEvent::SwitchedWithWarning(mode, warning) => {
            (format!("{mode} mode"), warning.clone())
        }
        NoticeEvent::AlreadyIn(mode) => (format!("{mode} mode"), "Already active.".to_owned()),
        NoticeEvent::Failed(why) => ("Mode not changed".to_owned(), why.clone()),
    }
}

/// One line on what the mode does, for the notice body.
fn hint(mode: ControllerMode) -> &'static str {
    match mode {
        ControllerMode::XInput => "Controller acts as an Xbox gamepad.",
        ControllerMode::Desktop => "Sticks move the mouse.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel::ReadModeError;
    use crate::protocol::ModeReport;
    use crate::switch::{Attempt, Confirmation};
    use std::time::Duration;

    type Result = std::result::Result<SwitchReport<&'static str>, SwitchError<&'static str>>;

    fn report(mode: ControllerMode, mkeys: u8) -> ModeReport {
        ModeReport {
            mode,
            mkeys_function: mkeys,
        }
    }

    fn sent(before: ModeReport, confirmed: Option<ModeReport>) -> Result {
        Ok(SwitchReport {
            outcome: SwitchOutcome::Sent { before },
            confirmation: Some(Confirmation {
                confirmed,
                attempts: vec![Attempt {
                    at: Duration::from_millis(200),
                    result: confirmed.ok_or("not found"),
                }],
            }),
        })
    }

    const D: ControllerMode = ControllerMode::Desktop;
    const G: ControllerMode = ControllerMode::XInput;

    #[test]
    fn confirmed_with_same_mkeys_is_switched() {
        let r = sent(report(G, 0), Some(report(D, 0)));
        assert_eq!(notice_for(D, &r), NoticeEvent::Switched(D));
    }

    #[test]
    fn changed_mkeys_is_a_warning_not_a_failure() {
        let r = sent(report(G, 0), Some(report(D, 1)));
        assert!(matches!(
            notice_for(D, &r),
            NoticeEvent::SwitchedWithWarning(D, _)
        ));
    }

    #[test]
    fn not_confirmed_is_a_failure() {
        let r = sent(report(G, 0), None);
        assert_eq!(
            notice_for(D, &r),
            NoticeEvent::Failed("Switch not confirmed.".into())
        );
    }

    #[test]
    fn already_in_mode_and_errors() {
        let r: Result = Ok(SwitchReport {
            outcome: SwitchOutcome::AlreadyInMode(report(D, 0)),
            confirmation: None,
        });
        assert_eq!(notice_for(D, &r), NoticeEvent::AlreadyIn(D));

        let r: Result = Err(SwitchError::Read(ReadModeError::Timeout));
        assert_eq!(
            notice_for(D, &r),
            NoticeEvent::Failed("no mode reply within 25 ms".into())
        );

        let r: Result = Err(SwitchError::Send("busy"));
        assert_eq!(
            notice_for(D, &r),
            NoticeEvent::Failed("Write failed: busy".into())
        );
    }

    #[test]
    fn wording() {
        assert_eq!(
            notice_text(&NoticeEvent::Switched(D)),
            ("Desktop mode".into(), "Sticks move the mouse.".into())
        );
        assert_eq!(notice_text(&NoticeEvent::Switched(G)).0, "Gamepad mode");
        assert_eq!(
            notice_text(&NoticeEvent::controller_not_found()),
            ("Mode not changed".into(), "Controller not found.".into())
        );
        assert_eq!(notice_text(&NoticeEvent::AlreadyIn(G)).1, "Already active.");
        assert_eq!(
            notice_text(&NoticeEvent::SwitchedWithWarning(D, "w".into())),
            ("Desktop mode".into(), "w".into())
        );
    }
}
