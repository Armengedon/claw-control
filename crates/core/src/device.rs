//! Which HID collection is the controller's configuration channel.
//!
//! Pure matching on what Windows reports for each HID collection, so the rule
//! is tested here and `claw-platform` only enumerates. Backed by
//! `docs/hid-protocol.md` ("Device", "Send policy").

/// USB vendor ID of the Claw controller.
pub const VENDOR_ID: u16 = 0x0DB0;
/// USB product ID of the Claw controller, in both gamepad and Desktop mode on
/// our Claw (the sources' per-mode PIDs were not observed).
pub const PRODUCT_ID: u16 = 0x1901;
/// Usage page and usage of the vendor configuration collection on `MI_01`.
pub const CONFIG_USAGE_PAGE: u16 = 0xFFA0;
pub const CONFIG_USAGE: u16 = 0x0001;
/// USB interface number of the configuration collection (`MI_01`).
pub const CONFIG_INTERFACE: i32 = 1;

/// What Windows tells us about one HID collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HidCollectionInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    /// USB interface number (`MI_xx`); `-1` when Windows does not say.
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
}

/// True only for the one collection the send policy allows us to write to:
/// `MI_01`, `FFA0:0001`, on `VID_0DB0 PID_1901`.
pub fn is_config_collection(info: &HidCollectionInfo) -> bool {
    info.vendor_id == VENDOR_ID
        && info.product_id == PRODUCT_ID
        && info.interface_number == CONFIG_INTERFACE
        && info.usage_page == CONFIG_USAGE_PAGE
        && info.usage == CONFIG_USAGE
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: HidCollectionInfo = HidCollectionInfo {
        vendor_id: 0x0DB0,
        product_id: 0x1901,
        interface_number: 1,
        usage_page: 0xFFA0,
        usage: 0x0001,
    };

    #[test]
    fn rejects_the_right_usage_on_another_interface() {
        for interface_number in [0, 2, -1] {
            assert!(!is_config_collection(&HidCollectionInfo {
                interface_number,
                ..CONFIG
            }));
        }
    }

    #[test]
    fn matches_the_measured_config_collection() {
        assert!(is_config_collection(&CONFIG));
    }

    #[test]
    fn rejects_the_other_collections_of_the_controller() {
        // MI_02 keyboard, mouse, consumer; IG_02 game controller (measured).
        for (usage_page, usage) in [
            (0x0001, 0x0006),
            (0x0001, 0x0002),
            (0x000C, 0x0001),
            (0x0001, 0x0005),
        ] {
            assert!(!is_config_collection(&HidCollectionInfo {
                usage_page,
                usage,
                ..CONFIG
            }));
        }
    }

    #[test]
    fn rejects_dinput_and_other_devices() {
        // DInput per the sources: PID 0x1902, FFF0:0040. Out of scope.
        assert!(!is_config_collection(&HidCollectionInfo {
            product_id: 0x1902,
            usage_page: 0xFFF0,
            usage: 0x0040,
            ..CONFIG
        }));
        assert!(!is_config_collection(&HidCollectionInfo {
            product_id: 0x1903,
            ..CONFIG
        }));
        assert!(!is_config_collection(&HidCollectionInfo {
            vendor_id: 0x045E,
            ..CONFIG
        }));
    }
}
