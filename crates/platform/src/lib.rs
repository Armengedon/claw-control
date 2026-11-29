//! Adaptadores de Windows.
//!
//! Este crate conecta `claw-core` con el hardware real: abrir la interfaz
//! HID MI_01 del mando (VID_0DB0 PID_1901), escuchar el botón MSI por MI_02,
//! detectar la reconexión USB que ocurre al cambiar de modo, y gestionar el
//! arranque con Windows. Se rellena a partir de la fase 2.

/// Identificadores USB del mando de la MSI Claw 8 AI+ A2VM.
pub mod ids {
    pub const VENDOR_ID: u16 = 0x0DB0;
    pub const PRODUCT_ID: u16 = 0x1901;
}
