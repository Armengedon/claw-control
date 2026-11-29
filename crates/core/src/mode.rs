//! Modos del mando de la Claw.

use std::fmt;

/// Modo en el que puede estar el mando.
///
/// Los bytes que corresponden a cada modo en el protocolo HID se añadirán
/// cuando estén documentados en `docs/protocolo-hid.md` (fase 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerMode {
    /// Mando Xbox 360 estándar (lo que esperan casi todos los juegos y Moonlight).
    XInput,
    /// DirectInput, para juegos antiguos.
    DInput,
    /// Teclado y ratón, para manejar el escritorio.
    Desktop,
}

impl ControllerMode {
    /// Todos los modos, en el orden en que se recorren al pulsar el botón MSI.
    pub const ALL: [ControllerMode; 3] = [Self::XInput, Self::DInput, Self::Desktop];

    /// Siguiente modo del ciclo (vuelve al primero tras el último).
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
            Self::Desktop => "Escritorio",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_recorre_todos_los_modos_y_vuelve_al_principio() {
        let mut m = ControllerMode::XInput;
        for esperado in [
            ControllerMode::DInput,
            ControllerMode::Desktop,
            ControllerMode::XInput,
        ] {
            m = m.next();
            assert_eq!(m, esperado);
        }
    }

    #[test]
    fn nombres_para_el_aviso_en_pantalla() {
        assert_eq!(ControllerMode::Desktop.to_string(), "Escritorio");
    }
}
