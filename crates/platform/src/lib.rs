//! Windows adapters.
//!
//! This crate connects `claw-core` with the real hardware: opening the
//! controller's MI_01 HID interface (VID_0DB0 PID_1901), listening to the MSI
//! button on MI_02, detecting the USB reconnection that happens when the mode
//! changes, and handling start with Windows. Filled in from phase 2 onwards.

/// USB identifiers of the MSI Claw 8 AI+ A2VM controller.
pub mod ids {
    pub const VENDOR_ID: u16 = 0x0DB0;
    pub const PRODUCT_ID: u16 = 0x1901;
}
