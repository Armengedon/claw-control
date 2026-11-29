# MSI Claw controller HID protocol

> Work in progress (phase 1). This documents how to talk to the controller,
> based on open-source projects. No code is copied: it is reimplemented.

## Device

| Interface | Role |
|---|---|
| `VID_0DB0 PID_1901 MI_00` | Xbox 360 controller (XInput) |
| `VID_0DB0 PID_1901 MI_01` | Vendor-defined HID: configuration channel (mode, RGB) |
| `VID_0DB0 PID_1901 MI_02` | Keyboard / mouse / consumer: the MSI button arrives here |

## Known behavior

- Switching mode (SWITCH_MODE + RESET commands) **causes a USB disconnect**
  and the controller re-enumerates. The app must tolerate the reconnection.

## Sources to study

| Project | Language | License | What it provides |
|---|---|---|---|
| Linux kernel `hid-msi` driver (patches on LKML) | C | GPL-2.0 (to be confirmed) | Modes, RGB, rumble, M keys |
| InputPlumber | Rust | to be confirmed | Claw support |
| Handheld Daemon (hhd) | Python | to be confirmed | Claw support |
| Handheld Companion | C# | to be confirmed | Claw support on Windows |

## Rules

- Firmware is **never** written to the controller.
- Every command that is sent is first checked against at least one source.
