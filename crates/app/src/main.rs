// En release no abrimos ventana de consola: es una app de bandeja.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use claw_core::ControllerMode;

fn main() {
    // Esqueleto: la bandeja y la UI con Slint llegan en las siguientes fases.
    for m in ControllerMode::ALL {
        println!("{m} → siguiente: {}", m.next());
    }
}
