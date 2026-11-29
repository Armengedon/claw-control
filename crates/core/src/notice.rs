//! What the on-screen notice says. Pure, so the wording is tested here and
//! the app only shows it.

use crate::ControllerMode;

/// Something the user should see after pressing the MSI button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeEvent {
    /// The controller switched to this mode (confirmed by a read).
    Switched(ControllerMode),
    /// It was already in this mode, so nothing was sent.
    AlreadyIn(ControllerMode),
    /// The switch failed or could not be confirmed; the reason is shown.
    Failed(String),
}

/// Title and body of the notice.
pub fn notice_text(event: &NoticeEvent) -> (String, String) {
    match event {
        NoticeEvent::Switched(mode) => (format!("{mode} mode"), hint(*mode).to_owned()),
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

    #[test]
    fn switched_names_the_mode_and_what_it_does() {
        assert_eq!(
            notice_text(&NoticeEvent::Switched(ControllerMode::Desktop)),
            ("Desktop mode".into(), "Sticks move the mouse.".into())
        );
        assert_eq!(
            notice_text(&NoticeEvent::Switched(ControllerMode::XInput)).0,
            "Gamepad mode"
        );
    }

    #[test]
    fn failure_shows_the_reason() {
        let (title, body) = notice_text(&NoticeEvent::Failed("not found".into()));
        assert_eq!(title, "Mode not changed");
        assert_eq!(body, "not found");
    }

    #[test]
    fn already_in_mode_says_so() {
        assert_eq!(
            notice_text(&NoticeEvent::AlreadyIn(ControllerMode::XInput)).1,
            "Already active."
        );
    }
}
