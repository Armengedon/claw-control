//! Claw controller modes.

use std::fmt;

/// Mode the controller can be in.
///
/// The bytes for each mode in the HID protocol will be added once they are
/// documented in `docs/hid-protocol.md` (phase 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerMode {
    /// Standard Xbox 360 controller (what almost every game and Moonlight expect).
    XInput,
    /// DirectInput, for older games.
    DInput,
    /// Keyboard and mouse, to drive the desktop.
    Desktop,
}

impl ControllerMode {
    /// All modes, in the order they cycle through when pressing the MSI button.
    pub const ALL: [ControllerMode; 3] = [Self::XInput, Self::DInput, Self::Desktop];

    /// Next mode in the cycle (wraps around to the first after the last).
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

impl fmt::Display for ControllerMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::XInput => "XInput",
            Self::DInput => "DInput",
            Self::Desktop => "Desktop",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_cycles_through_all_modes_and_wraps_around() {
        let mut m = ControllerMode::XInput;
        for expected in [
            ControllerMode::DInput,
            ControllerMode::Desktop,
            ControllerMode::XInput,
        ] {
            m = m.next();
            assert_eq!(m, expected);
        }
    }

    #[test]
    fn names_for_the_on_screen_notice() {
        assert_eq!(ControllerMode::Desktop.to_string(), "Desktop");
    }
}
