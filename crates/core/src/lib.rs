//! Claw Control core.
//!
//! Everything that can be tested without the Claw lives here: the HID protocol
//! (as pure bytes → bytes functions), the mode logic and the MSI support API
//! parser. Nothing in this crate touches Windows or does I/O.

pub mod buttons;
pub mod channel;
pub mod device;
pub mod mode;
pub mod notice;
pub mod protocol;
pub mod rgb;
pub mod settings;
pub mod shortcut;
pub mod switch;

pub use mode::ControllerMode;
