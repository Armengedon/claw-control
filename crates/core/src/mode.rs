//! Claw controller modes.

use std::fmt;

/// Mode the controller can be in, as far as Claw Control is concerned.
///
/// Only the two modes the Claw itself offers (MSI Center M, Start long-press).
/// DInput exists in the protocol but is out of scope: see "Scope" in
/// `docs/hid-protocol.md`. The bytes on the wire live in `crate::protocol`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerMode {
    /// Gamepad: standard Xbox 360 controller (what almost every game and Moonlight expect).
    XInput,
    /// Keyboard and mouse, to drive the desktop.
    Desktop,
}

impl ControllerMode {
    /// All modes, in the order they cycle through when pressing the MSI button.
    pub const ALL: [ControllerMode; 2] = [Self::XInput, Self::Desktop];

    /// Next mode in the cycle (wraps around to the first after the last).
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

impl fmt::Display for ControllerMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::XInput => "Gamepad",
            Self::Desktop => "Desktop",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_toggles_between_the_two_modes() {
        assert_eq!(ControllerMode::XInput.next(), ControllerMode::Desktop);
        assert_eq!(ControllerMode::Desktop.next(), ControllerMode::XInput);
    }

    #[test]
    fn names_for_the_on_screen_notice() {
        assert_eq!(ControllerMode::XInput.to_string(), "Gamepad");
        assert_eq!(ControllerMode::Desktop.to_string(), "Desktop");
    }
}
