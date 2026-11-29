// No console window in release: this is a tray app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use claw_core::ControllerMode;

fn main() {
    // Skeleton: the tray and the Slint UI arrive in later phases.
    for m in ControllerMode::ALL {
        println!("{m} → next: {}", m.next());
    }
}
