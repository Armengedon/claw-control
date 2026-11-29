//! `claw-probe`: phase 2 hardware test. Asks the controller for its mode a few
//! times and prints what happened. Read only: the only packet it can send is
//! READ_GAMEPAD_MODE (see `docs/hid-protocol.md`, "Send policy").
//!
//! Console program on purpose (no `windows_subsystem` attribute), so the output
//! is visible when run on the Claw.

use std::io::{self, BufRead, Write};
use std::thread;
use std::time::Duration;

/// A few reads in a row, to see whether the answer is stable.
const READS: usize = 3;
const PAUSE: Duration = Duration::from_millis(500);

fn main() {
    println!("claw-probe {} (read only)", env!("CARGO_PKG_VERSION"));

    let mut ok = 0;
    for i in 1..=READS {
        match claw_platform::read_controller_mode() {
            Ok(report) => {
                ok += 1;
                println!(
                    "read {i}: mode = {} (M-key byte {:#04x})",
                    report.mode, report.mkeys_function
                );
            }
            Err(e) => println!("read {i}: FAILED: {e}"),
        }
        if i < READS {
            thread::sleep(PAUSE);
        }
    }
    println!("{ok} of {READS} reads succeeded.");

    // Keep the window open when started by double-click.
    print!("Press Enter to close.");
    let _ = io::stdout().flush();
    let _ = io::stdin().lock().lines().next();

    std::process::exit(if ok == READS { 0 } else { 1 });
}
