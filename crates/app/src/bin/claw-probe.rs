//! `claw-probe`: hardware tests for the Claw, as a console program (no
//! `windows_subsystem` attribute) so the output is visible.
//!
//! - `claw-probe`: phase 2, read only. Reads the mode three times.
//! - `claw-probe switch gamepad` / `claw-probe switch desktop`: phase 3.
//!   Switches once (SWITCH_MODE) and prints every confirmation read.
//!
//! - `claw-probe buttons`: listens for MSI WMI events (MSI button) and prints
//!   them; sends nothing to the controller.
//!
//! Only READ_GAMEPAD_MODE and SWITCH_MODE can be sent (`docs/hid-protocol.md`,
//! "Send policy"). Double-clicking it runs the read-only test.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use claw_core::ControllerMode;
use claw_core::switch::{CONFIRM_TIMEOUT, SwitchError, SwitchOutcome, Verdict};

/// A few reads in a row, to see whether the answer is stable.
const READS: usize = 3;
const PAUSE: Duration = Duration::from_millis(500);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ok = match args.as_slice() {
        [] => read_test(),
        ["switch", "gamepad"] => switch_test(ControllerMode::XInput),
        ["switch", "desktop"] => switch_test(ControllerMode::Desktop),
        ["buttons"] => buttons_test(),
        ["shortcut", path] => shortcut_test(path),
        _ => {
            println!(
                "usage: claw-probe [switch gamepad|switch desktop|buttons|shortcut <file.lnk>]"
            );
            false
        }
    };

    // Keep the window open when started by double-click.
    print!("Press Enter to close.");
    let _ = io::stdout().flush();
    let _ = io::stdin().lock().lines().next();

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn read_test() -> bool {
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
    ok == READS
}

fn switch_test(target: ControllerMode) -> bool {
    println!(
        "claw-probe {} (switch to {target})",
        env!("CARGO_PKG_VERSION")
    );
    let report = match claw_platform::switch_controller_mode(target) {
        Ok(r) => r,
        Err(SwitchError::Read(e)) => {
            println!("ABORTED, nothing sent: could not read the mode first: {e}");
            return false;
        }
        Err(SwitchError::Send(e)) => {
            println!("SWITCH_MODE write FAILED ({e}); it may or may not have arrived.");
            println!("Run `claw-probe` (read only) to see the current mode. Do not resend.");
            return false;
        }
    };

    let before = match report.outcome {
        SwitchOutcome::AlreadyInMode(r) => {
            println!(
                "Already in {} (M-key byte {:#04x}): nothing sent.",
                r.mode, r.mkeys_function
            );
            return true;
        }
        SwitchOutcome::Sent { before } => before,
    };
    println!(
        "before: mode = {} (M-key byte {:#04x}); SWITCH_MODE sent.",
        before.mode, before.mkeys_function
    );

    let Some(confirmation) = report.confirmation else {
        println!("no confirmation reads (unexpected)");
        return false;
    };
    for a in &confirmation.attempts {
        let ms = a.at.as_millis();
        match &a.result {
            Ok(r) => println!(
                "  +{ms:>4} ms: mode = {} (M-key byte {:#04x})",
                r.mode, r.mkeys_function
            ),
            Err(e) => println!("  +{ms:>4} ms: {e}"),
        }
    }
    match confirmation.verdict(&before) {
        Verdict::Confirmed => {
            println!("CONFIRMED: now {target}, M-key byte unchanged.");
            true
        }
        Verdict::MkeysChanged { before, after } => {
            println!(
                "CONFIRMED {target}, but the M-key byte changed: {before:#04x} -> {after:#04x}."
            );
            false
        }
        Verdict::NotConfirmed => {
            println!("NOT CONFIRMED within {} s.", CONFIRM_TIMEOUT.as_secs());
            false
        }
    }
}

/// How many events to print before stopping.
const BUTTON_EVENTS: usize = 10;

fn buttons_test() -> bool {
    use std::ops::ControlFlow;

    println!(
        "claw-probe {} (buttons: listening only, nothing is sent)",
        env!("CARGO_PKG_VERSION")
    );
    println!(
        "Press each button (MSI, Quick Settings, ...) once, slowly, and note which \
         you pressed. Stops after {BUTTON_EVENTS} events; Ctrl+C to quit early."
    );
    println!(
        "Waiting for events... If nothing appears after pressing a button, no MSI_Event reached Windows: say so and press Ctrl+C."
    );
    let start = std::time::Instant::now();
    let mut seen = 0;
    let result = claw_platform::buttons::watch_msi_events(|event| {
        seen += 1;
        let ms = start.elapsed().as_millis();
        match event {
            Ok(props) => {
                let mut props: Vec<_> = props.into_iter().collect();
                props.sort_by(|a, b| a.0.cmp(&b.0));
                println!("event {seen} at +{ms} ms:");
                for (name, value) in props {
                    println!("    {name} = {value:?}");
                }
            }
            Err(e) => println!("event {seen} at +{ms} ms: ERROR {e}"),
        }
        if seen >= BUTTON_EVENTS {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    match result {
        Ok(()) => true,
        Err(e) => {
            println!("FAILED to listen for MSI_Event: {e}");
            false
        }
    }
}

/// Writes a Claw Control shortcut (with its AppUserModelID) at `path`, so it
/// can be inspected without touching the real Start menu or Startup folder.
fn shortcut_test(path: &str) -> bool {
    match claw_platform::settings::write_shortcut_at(std::path::Path::new(path)) {
        Ok(()) => {
            println!("wrote {path}");
            true
        }
        Err(e) => {
            println!("FAILED to write {path}: {e}");
            false
        }
    }
}
