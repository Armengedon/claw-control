//! Núcleo de Claw Control.
//!
//! Aquí vive todo lo que se puede probar sin la Claw: el protocolo HID
//! (como funciones puras bytes → bytes), la lógica de modos y el parser de
//! la API de soporte de MSI. Nada de este crate toca Windows ni hace E/S.

pub mod mode;

pub use mode::ControllerMode;
