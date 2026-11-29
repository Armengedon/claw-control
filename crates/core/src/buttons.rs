//! Decoding the Claw's front buttons from the WMI `MSI_Event` property
//! `MSIEvt` (`docs/hid-protocol.md`, "MSI button"). Pure: the platform crate
//! reads the event, this decides what it means.

/// A front button the firmware reports through `MSI_Event`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsiButton {
    /// The MSI button (left of the screen). Short and long presses give the
    /// same event, so there is only "pressed".
    Msi,
    /// The Quick Settings button.
    QuickSettings,
}

/// Low byte of `MSIEvt` for each button (HC, confirmed on our Claw).
const CODE_MSI: u8 = 0x29;
const CODE_QUICK_SETTINGS: u8 = 0x58;

/// What an `MSIEvt` value means, or `None` for any other event code.
pub fn decode_msi_event(msievt: u32) -> Option<MsiButton> {
    // `as u8` keeps only the low 8 bits; the high word (0x0022 on our Claw)
    // is ignored, as HC does.
    match msievt as u8 {
        CODE_MSI => Some(MsiButton::Msi),
        CODE_QUICK_SETTINGS => Some(MsiButton::QuickSettings),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_values_measured_on_our_claw() {
        assert_eq!(decode_msi_event(2_228_265), Some(MsiButton::Msi)); // 0x00220029
        assert_eq!(
            decode_msi_event(2_228_312),
            Some(MsiButton::QuickSettings) // 0x00220058
        );
    }

    #[test]
    fn only_the_low_byte_matters() {
        assert_eq!(decode_msi_event(0x29), Some(MsiButton::Msi));
        assert_eq!(
            decode_msi_event(0xFFFF_FF58),
            Some(MsiButton::QuickSettings)
        );
    }

    #[test]
    fn other_codes_are_ignored() {
        for v in [0, 0x0022_0000, 0x0022_002A, 0x0022_0057, 0x0029_0000] {
            assert_eq!(decode_msi_event(v), None, "{v:#010x}");
        }
    }
}
