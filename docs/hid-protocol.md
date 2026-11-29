# MSI Claw controller HID protocol

How Claw Control talks to the controller. Everything here is described in our
own words from the sources below; no code is copied, it is reimplemented.

Status: studied from sources (phase 1). Nothing here has been sent to the real
controller yet. Items marked **(to confirm on the Claw)** are checked in phase 2.

## Device

The USB product ID changes with the controller mode (source: Linux, HC, hhd):

| PID | Mode | Notes |
|---|---|---|
| `0x1901` | XInput | Default mode |
| `0x1902` | DInput | |
| `0x1903` | Desktop | Linux calls it `DESKTOP`, HC calls it `TESTING` **(to confirm on the Claw)** |
| `0x1904` | BIOS | Linux only; never switched to by us |

All share `VID_0DB0`. Interfaces in XInput mode:

| Interface | Role |
|---|---|
| `MI_00` | Xbox 360 controller (XInput) |
| `MI_01` | Vendor-defined HID: configuration channel (mode, RGB) |
| `MI_02` | Keyboard / mouse / consumer: the MSI button arrives here |

The configuration collection is found by HID usage page / usage (source: HC):

| PID | Usage page | Usage |
|---|---|---|
| `0x1901` | `0xFFA0` | `0x0001` |
| `0x1902` | `0xFFF0` | `0x0040` |

Linux identifies the same channel by its USB IN endpoint: `0x83` in XInput,
`0x82` in DInput.

The controller firmware version is the USB `bcdDevice` field. It decides the
MCU RAM addresses for RGB and M-key data (old layout before `0x0166` on 1.x and
before `0x0217` on 2.x; new layout from those versions and on 3.x and later). It
does **not** affect the mode commands.

## Reading the mode without sending anything

Because the PID changes with the mode, the current mode can be read from the
device list alone: no HID report is sent. This is the phase 2 approach.

## Packet format

All configuration traffic is 64-byte packets on the vendor channel.

Host → controller: **HID output report**, zero-padded to 64 bytes.

| Byte | Value | Meaning |
|---|---|---|
| 0 | `0x0F` | Report ID |
| 1 | `0x00` | Fixed |
| 2 | `0x00` | Fixed |
| 3 | `0x3C` | Fixed header tail |
| 4 | command | See the command table |
| 5..63 | payload, then `0x00` | Command-specific |

Controller → host: **HID input report**, 64 bytes, same shape with report ID
`0x10` in byte 0 (bytes 1–3 = `00 00 3C`, byte 4 = reply command, then data).
Linux ignores any packet that is not 64 bytes, or whose byte 0 is not `0x10`, or
whose byte 3 is not `0x3C`. We do the same.

## Commands

### Used by Claw Control

| Command | Name | Payload | Reply | Phase |
|---|---|---|---|---|
| `0x26` | READ_GAMEPAD_MODE | none | `0x27` | 3 |
| `0x24` | SWITCH_MODE | `[mode, mkeys_function]` | usually none, see below | 3 |

**READ_GAMEPAD_MODE (`0x26`)**. Full packet:
`0F 00 00 3C 26` + 59 × `00`. The controller answers with an input report
whose byte 4 is `0x27` (GAMEPAD_MODE_ACK). Then byte 5 is the mode and byte 6
is the M-key function. Linux waits 25 ms for it. Sources: Linux (read and parse),
HC (command values only).

**SWITCH_MODE (`0x24`)**. Full packet:
`0F 00 00 3C 24 <mode> <mkeys_function>` + 57 × `00`.

- Mode byte: `0x01` XInput, `0x02` DInput, `0x04` Desktop. Linux, HC and hhd
  agree on these three.
- M-key function byte: **always send back the value just read with `0x26`**.
  The sources disagree on what the values mean (Linux: 0 macro, 1 disabled,
  2 combo; HC: 0 macro, 1 combination; hhd always sends 0). Linux does exactly
  this: it keeps the last value the controller reported.
- The controller drops off USB and comes back with the PID of the new mode. A
  plain ACK may or may not arrive first, so Linux does not wait for one. The
  only reply it handles is a short "orphan" ACK, with a 25 ms grace period
  before the next command. **(to confirm on the Claw)**
- No RESET is needed after the switch: Linux, HC and hhd send SWITCH_MODE
  alone.

Mode `0x03` ("MSI" mode in hhd and HC) is not exposed by Linux and is
**not** used by us.

### Replies

| Byte 4 | Name | Meaning |
|---|---|---|
| `0x06` | ACK | Generic acknowledgement |
| `0x27` | GAMEPAD_MODE_ACK | Reply to `0x26`, see above |
| `0x05` | READ_PROFILE_ACK | Reply to `0x04` (not used yet) |

### Not used: persistent or risky

None of the sources has a command that writes firmware, and no bootloader,
DFU or flash command appears in any of them. Firmware updates stay with MSI
Center M. These commands do exist. They are **not** used without a separate
decision by the user:

| Command | Name | Why not |
|---|---|---|
| `0x22` | SYNC_TO_ROM | Writes the current profile to the controller's EEPROM (persistent). hhd and HC send it at startup. We do not. |
| `0x23` | RESTORE_FROM_ROM | Overwrites the RAM profile from EEPROM (HC only) |
| `0x08` | WRITE_PROFILE_TO_EEPROM | Persistent write (HC only) |
| `0x28` | RESET_DEVICE | Not needed for mode switching |
| `0x2D` | DISABLE_DEVICE | Could leave the controller unusable |
| `0x2C`, `0x2F`, `0xE0`, `0xFD` | Feature state, motion, RGB control, calibration | Not studied; not needed |
| `0x21` | WRITE_PROFILE_DATA | MCU RAM writes for RGB and M keys. Studied separately in phase 3 (lights), with its own byte-by-byte check |

## Sources

Each was read at the commit shown. Studied only, nothing copied.

| Project | Files | Commit | License | What it provided |
|---|---|---|---|---|
| Linux kernel `hid-msi` driver (Zhouwang Huang, Denis Benato, Valve) | `drivers/hid/hid-msi.c`, `drivers/hid/hid-ids.h` | `4dd10fbb` (2026-11-06) | GPL-2.0-or-later | Packet format, read/switch mode flow, ACK handling, PIDs, firmware-version layouts. **Primary source.** |
| Handheld Daemon (hhd) | `src/hhd/device/claw/base.py` | `1f21679f` | LGPL-2.1 | Mode bytes, PIDs, vendor usages, SYNC_TO_ROM use |
| Handheld Companion (Valkirie) | `HandheldCompanion/Devices/MSI/ClawA1M.cs` | `51ede17c` | CC BY-NC-SA 4.0 (`LICENSE.md`) | Full command list, Windows HID usage page/usage per PID |
| InputPlumber (ShadowBlip) | `src/drivers/msi_claw/*` | `ed1cbcbe` | GPL-3.0 | Gamepad input and rumble reports only; no config commands |

Links: <https://github.com/torvalds/linux/blob/master/drivers/hid/hid-msi.c>,
<https://github.com/hhd-dev/hhd>, <https://github.com/Valkirie/HandheldCompanion>,
<https://github.com/ShadowBlip/InputPlumber>.

## Rules

- Firmware is **never** written to the controller.
- Every command that is sent is first checked byte by byte against at least one
  source here (skill `verify-hid`).
- Only the commands in "Used by Claw Control" are sent. Adding another one means
  updating this file first.
