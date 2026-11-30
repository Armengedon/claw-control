# MSI Claw controller HID protocol

How Claw Control talks to the controller. Everything here is described in our
own words from the sources below; no code is copied, it is reimplemented.

Status: studied from sources (phase 1), plus measurements on our Claw on
2026-11-29: a read-only device listing and the phase 2 test, in which
READ_GAMEPAD_MODE is the only command ever sent (see "Hardware results"). Where
sources and measurements disagree, the measurement wins. Items marked **(to
confirm on the Claw, phase N)** are checked on the hardware in that phase.

## Device

The sources list one USB product ID per mode (Linux, HC, hhd):

| PID | Mode in the sources | Seen on our Claw |
|---|---|---|
| `0x1901` | XInput | Yes, in XInput **and** Desktop mode |
| `0x1902` | DInput | **Never**; DInput is not offered on our Claw (see "Scope") |
| `0x1903` | Desktop (Linux) / `TESTING` (HC) | **Never**, not even as a non-present device |
| `0x1904` | BIOS (Linux only) | Never switched to by us |

**Measured on our Claw 8 AI+ A2VM, 2026-11-29** (controller `REV_0230`, i.e.
`bcdDevice` `0x0230`, so the new RAM layout). These results come from
`Get-PnpDevice` on `VID_0DB0`, switching with MSI Center M:

- The controller stays `PID_1901 REV_0230` in both modes.
- Re-enumeration: in the first check, `LastArrivalDate` changed around a switch
  made in MSI Center M. In two later checks it did **not** change across several
  gamepad ↔ Desktop switches, made with MSI Center M and with a long press on
  Start. It also changed once with no probe and no known switch, most likely
  sleep/resume. The one switch that did change it was made in MSI Center M,
  which sends its command from the PC, the closest stand-in for our own
  SWITCH_MODE. Phase 3 then showed that **our SWITCH_MODE does not drop the
  controller off USB** on this firmware, in either direction (see "Hardware
  results"). That contradicts the Linux patch comment. `crates/platform` still
  must work either way.
- The PnP entries are identical in both modes (10 entries, same instance IDs).
  Desktop mode adds and removes no interfaces. It only changes which collections
  send input.

So on this firmware **the PID does not tell the mode**.

Interfaces of `VID_0DB0 PID_1901`, measured in both XInput and Desktop mode:

| Interface | Role | HID collections (usage page : usage) |
|---|---|---|
| `MI_00` | Xbox 360 controller (XInput, `XnaComposite`) | none |
| `MI_01` | Vendor-defined HID: configuration channel (mode, RGB) | `FFA0:0001` |
| `MI_02` | Keyboard / mouse / consumer: the MSI button arrives here | `0001:0006`, `0001:0002`, `000C:0001` |
| `IG_02` | Windows' HID shim for the XInput pad | `0001:0005` |

The configuration collection is found by HID usage page / usage (source: HC):

| PID | Usage page | Usage |
|---|---|---|
| `0x1901` | `0xFFA0` | `0x0001` |
| `0x1902` | `0xFFF0` | `0x0040` |

Linux identifies the same channel by its USB IN endpoint: `0x83` in XInput,
`0x82` in DInput.

**Desktop mode on our Claw:** the controller stays at `PID_1901`, and the
`FFA0:0001` collection on `MI_01` is still there. That matches the HC filter for
`0x1901`, and it is the same config channel as in gamepad mode: it answers
READ_GAMEPAD_MODE in both modes (see "Hardware results").

## Scope

On our Claw, MSI Center M offers only two modes, "Modo Panel de mandos"
(gamepad) and "Modo Escritorio" (Desktop), and a long press on Start toggles
between them. DInput (`0x02`) can only be reached with a SWITCH_MODE write, so it
has never been tested here. **Claw Control supports only gamepad (`0x01`,
XInput) and Desktop (`0x04`).** It never sends `0x02` or `0x03`, and it treats a
reply that reports either one as a failed read. The DInput rows in this file
are source notes only.

## Send policy

The mode cannot be known before asking the controller, so the rules depend on
the command, not on the mode:

- **READ_GAMEPAD_MODE (`0x26`)** may be sent in any mode, but only to the
  `MI_01` `FFA0:0001` collection of `VID_0DB0 PID_1901`. It only reads.
  If that collection is not there, nothing is sent.
- **SWITCH_MODE (`0x24`)**: the condition for it, a valid `0x26` reply on our
  Claw in both gamepad and Desktop mode, was **met in phase 2**. It may now be
  built in phase 3, gamepad ↔ Desktop only, after its own byte-by-byte check
  (skill `verify-hid`). Its M-key byte is always the one just read.
- Every other command that writes stays blocked.

The controller firmware version is the USB `bcdDevice` field. It decides the
MCU RAM addresses for RGB and M-key data (old layout before `0x0166` on 1.x and
before `0x0217` on 2.x; new layout from those versions and on 3.x and later). It
does **not** affect the mode commands.

## Reading the mode

The PID does not change on our Claw (see above), so the mode has to be
**queried** with READ_GAMEPAD_MODE (`0x26`) on the `MI_01` `FFA0:0001`
collection. It is a read: it changes nothing on the controller.

## Hardware results

**Phase 2, 2026-11-29: PASS.** `claw-probe` from CI run
[46290719896](https://github.com/Armengedon/claw-control/actions/runs/46290719896)
(commit `1900ef5`) ran three times on our Claw, three reads per run:

| Run | Mode set by the user | Result | M-key byte | Exit code |
|---|---|---|---|---|
| 1 | Desktop (sticks move the mouse) | `mode = Desktop`, 3 of 3 | `0x00` | 0 |
| 2 | Gamepad | `mode = Gamepad`, 3 of 3 | `0x00` | 0 |
| 3 | Desktop | `mode = Desktop`, 3 of 3 | `0x00` | 0 |

What this confirms:

- The packet format, READ_GAMEPAD_MODE and the GAMEPAD_MODE_ACK layout work as
  documented. The reply arrives within the 25 ms wait.
- No `ShortWrite` was seen. This does **not** prove all 64 bytes went out:
  hidapi reports `0` bytes when the write finishes at once, and it cuts the
  buffer to `OutputReportByteLength` before sending. The reply only proves the
  controller got bytes 0–4. SWITCH_MODE also needs bytes 5–6; the phase 3 test
  shows whether they arrive (the mode changes, and the M-key byte read back
  afterwards is unchanged).
- The config channel answers in Desktop mode too.
- The mode byte is `0x01` in gamepad mode and `0x04` in Desktop mode, the same
  values as the sources.
- The M-key byte is `0x00` in both modes.
- No USB re-enumeration from the reads or from the switches between runs (long
  press on Start): `LastArrivalDate` stayed the same.

- The controller did nothing unexpected during the runs: no disconnect sound,
  no light change, no mode change (confirmed by the user afterwards).

**Phase 3 mode switch, 2026-11-29: PASS in both directions.** This was
`claw-probe switch` from CI run
[46306895410](https://github.com/Armengedon/claw-control/actions/runs/46306895410)
(commit `0397e17`), one switch per test, each OK'd by the user:

| Test | Before (read) | Sent | First confirmation read | Result | After (read-only run) |
|---|---|---|---|---|---|
| 1 | Desktop, M-key `0x00` | `0F 00 00 3C 24 01 00` + zeros | +213 ms: Gamepad, `0x00` | CONFIRMED, exit 0 | Gamepad, 3 of 3 |
| 2 | Gamepad, M-key `0x00` | `0F 00 00 3C 24 04 00` + zeros | +213 ms: Desktop, `0x00` | CONFIRMED, exit 0 | Desktop, 3 of 3 |

What this confirms:

- SWITCH_MODE works as verified. Bytes 5–6 reach the controller, since the
  mode changes as asked and the M-key byte read back is unchanged.
- The user checked by hand that the sticks then acted as a gamepad and as a
  mouse respectively. The switch felt instant, and there was no disconnect
  sound.
- **No USB re-enumeration** in either direction: `LastArrivalDate` stayed at
  the same value before and after both switches.
- No error reads during confirmation: the first read, after the 200 ms pause,
  already reports the new mode.

**Tray app, 2026-11-29** (`claw-control.exe`, CI run
[46316667314](https://github.com/Armengedon/claw-control/actions/runs/46316667314),
commit `8991541`):

- **With MSI Center M running:**
  - Tray menu → Desktop / Gamepad: both switched, confirmed with `claw-probe`.
    MSI Center M then showed its own "you are using … mode" overlay, but did
    not switch the mode back.
  - MSI button: Claw Control switched and showed its toast. Then MSI Center M
    opened and **switched the controller back**. So the button cannot be used
    while MSI Center M runs (phase 5).
- **With MSI Center M's 14 user-session processes stopped** (the user's OK;
  only the `MSIAPService` service left running, and nothing restarted):
  - The MSI button toggled correctly both ways.
  - Three quick presses gave exactly one switch and one toast.
  - `MSI_Event` arrives without any MSI user process.
- No USB re-enumeration during either test.
- Quit from the tray menu ends the process.
- The toast showed its sender as "Windows PowerShell". v0.2.0 tried a custom
  AppUserModelID (per-user registry only). On the Claw, Windows then **dropped
  every toast**, because an unpackaged app also needs a Start-menu shortcut
  carrying the id, and creating one needs `unsafe` COM. So v0.2.1 reverts to
  the default sender: the toasts show again, labelled "Windows PowerShell".
  v0.2.2 adds a per-user Start-menu shortcut carrying the id (built in pure
  Rust, `crates/core/src/shortcut.rs`), and uses the id only when that
  shortcut is in place.
- "Start with Windows" (v0.2.0, `HKCU…Run` value) did not start the app
  after a reboot. The Claw's Run key is owned by SYSTEM, and Explorer ran
  nothing from it at sign-in (Shell-Core log). v0.2.2 uses a Startup-folder
  shortcut instead and migrates the old value.
- Not tested: the toast during a full-screen game.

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
whose byte 3 is not `0x3C`. We are slightly stricter: we also require bytes 1–2
to be `00`, as the reply format above says. If a real reply ever fails only that
check, the read fails (safe) and this rule is revisited.

## Commands

### Used by Claw Control

| Command | Name | Payload | Reply | Phase |
|---|---|---|---|---|
| `0x26` | READ_GAMEPAD_MODE | none | `0x27` | 2 |
| `0x24` | SWITCH_MODE | `[mode, mkeys_function]` | usually none, see below | 3 (verified, see below) |

**READ_GAMEPAD_MODE (`0x26`)**. Full packet:
`0F 00 00 3C 26` + 59 × `00`. The controller answers with an input report
whose byte 4 is `0x27` (GAMEPAD_MODE_ACK). Then byte 5 is the mode and byte 6
is the M-key function. Linux waits 25 ms for it. Sources: Linux (read and parse),
HC (command values only).

Before sending, every packet already queued on the channel is thrown away, so a
late reply to an earlier read is never taken as the current mode.

While waiting, any packet that is not a `0x27` reply is skipped, as Linux does
(it ignores packets of the wrong size, other report IDs and other commands such
as a stray `0x06` ACK). At most 32 are skipped; a 33rd ends the read with its
own error, so a flood can't keep us waiting. A `0x27` reply whose mode byte is
not one we use is not skipped: the read fails at once.

**SWITCH_MODE (`0x24`)**. Full packet:
`0F 00 00 3C 24 <mode> <mkeys_function>` + 57 × `00`.

- Mode byte: `0x01` XInput, `0x02` DInput, `0x04` Desktop. Linux, HC and hhd
  agree on these three. We only send `0x01` and `0x04` (see "Scope").
- M-key function byte: **always send back the value just read with `0x26`**.
  The sources disagree on what the values mean (Linux: 0 macro, 1 disabled,
  2 combo; HC: 0 macro, 1 combination; hhd always sends 0). Linux does exactly
  this: it keeps the last value the controller reported.
- **If the read fails, the switch is aborted.** A read fails when no `0x27`
  reply arrives within 25 ms, or when the reply fails the checks in "Packet
  format", or when the mode byte is not `0x01` or `0x04`. There is no
  default M-key value: any default would be one the sources disagree on.
- The sources say the controller drops off USB and comes back. On our Claw it
  stays connected and keeps `PID_1901` (phase 3). A plain ACK may or may not
  arrive first, so Linux does not wait for one. The only reply it handles is a
  short "orphan" ACK, with a 25 ms grace period before the next command. We
  wait 200 ms instead and drain the queue before each read, so a stray ACK is
  never read as a reply. On our Claw the first read, at about +213 ms, already
  reports the new mode.
- No RESET is needed after the switch: Linux, HC and hhd send SWITCH_MODE
  alone.
- **How Claw Control sends it**: read the mode first. If the controller is
  already in the target mode, send nothing. Otherwise send SWITCH_MODE once
  with the M-key byte just read, close the channel, and do not wait for an
  ACK. Then confirm by reading the mode again every 200 ms for up to 5 s. The
  first read also waits 200 ms, well past Linux's 25 ms grace period after
  SWITCH_MODE, so no command follows it straight away.
  Errors (the controller is off USB) are tolerated during that time. The switch
  is confirmed only when a read reports the target mode.

**Verification (skill `verify-hid`), 2026-11-29: VERIFIED** (Linux, hhd, HC).
Our two packets, with the M-key byte `0x00` measured in phase 2:

| Byte | Ours (→ gamepad / → Desktop) | Linux `hid-msi.c` L570, L656-L678 | hhd L38, L41 | HC L482-L502 | Meaning |
|---|---|---|---|---|---|
| 0 | `0F` | `CLAW_OUTPUT_REPORT_ID` = `0x0f` | `0x0F` | `15` | Output report ID |
| 1 | `00` | `0` | `0x00` | `0` | Fixed |
| 2 | `00` | `0` | `0x00` | `0` | Fixed |
| 3 | `3C` | `0x3c` | `0x3C` | `60` | Header tail |
| 4 | `24` | `CLAW_COMMAND_TYPE_SWITCH_MODE` = `0x24` | `0x24` | `CommandType.SwitchMode` = `36` | SWITCH_MODE |
| 5 | `01` / `04` | `data[0]` = mode (`XINPUT` 1, `DESKTOP` 4) | `0x01` / `0x04` | `GamepadMode.XInput` 1 / `Desktop` 4 | Target mode |
| 6 | M-key byte read (`00`) | `data[1]` = last reported `mkeys_function` | `0x00` | `MKeysFunction.Macro` = 0 | M-key function |
| 7–63 | `00` | zero-filled 64-byte buffer (`kzalloc`) | zero-padded to 64 | 64-byte report | Padding |

No unexplained difference. Firmware check: none of the three ties SWITCH_MODE
to firmware, a bootloader, flash, DFU or an update. Linux mentions firmware
only to pick RAM addresses by version, and SWITCH_MODE uses no RAM address.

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

## RGB lights (WRITE_PROFILE_DATA 0x21)

Static color, RAM only. Built by `crates/core/src/rgb.rs`. Not wired into the
app and never sent to hardware yet. SYNC_TO_ROM (`0x22`) is not used: it likely
writes flash.

| Byte(s) | Value | Meaning |
|---|---|---|
| 0 | `0F` | Output report ID |
| 1-2 | `00 00` | Header |
| 3 | `3C` | Header tail |
| 4 | `21` | WRITE_PROFILE_DATA |
| 5 | `01` | Profile |
| 6-7 | `02 4A` new / `01 FA` old | RAM address, big-endian |
| 8 | `20` | Probably write length (Linux sends `24`; see open questions) |
| 9 | `00` | |
| 10 | `01` | Frame count |
| 11 | `09` | Effect/frame byte |
| 12 | `03` | Speed |
| 13 | `00`-`64` | Brightness, clamped 0..=100 |
| 14-40 | `RR GG BB` x9 | Zones 0-8 |
| 41-63 | `00` | Zero |

Layout from bcdDevice: new if major 1 and minor >= `0x66`, major 2 and minor
>= `0x17`, or major >= 3; otherwise old. Our Claw is bcdDevice `0x0230`, so the
new layout applies. Off = brightness 0 and all colors 0. Reply: generic ACK
`10 00 00 3C 06`.

Sources:

- Linux `drivers/hid/hid-msi.c` @4dd10fbb: L274-275, L313-322, L1262-1303, L1796-1823
- hhd `src/hhd/device/claw/base.py` @1f21679f: L65-77, L124-146, L162-173, L224-232
- HandheldCompanion `ClawA1M.cs` @51ede17c: L153-166, L716-755

Open questions:

- Byte 8 is `0x20` in HHD and HC but `0x24` in Linux.
- Whether colors persist (or survive sleep/reboot) without `0x22`.
- Zone map: zones 0-3 = right ring, 4-7 = left ring, 8 = buttons, per HC only.

## MSI button (WMI, listen only)

The MSI and Quick Settings buttons are not read over HID. According to HC
(`ClawA1M.cs` at `51ede17c`), the firmware raises a **WMI event**:

- The class is `MSI_Event` in namespace `root\WMI`, subscribed to with
  `SELECT * FROM MSI_Event`
  ([L856](https://github.com/Valkirie/HandheldCompanion/blob/51ede17ce0a6b2919acf1722c5a5b76da60b4c1d/HandheldCompanion/Devices/MSI/ClawA1M.cs#L856)).
- The code is in property `MSIEvt`, in its low byte
  ([L886-L887](https://github.com/Valkirie/HandheldCompanion/blob/51ede17ce0a6b2919acf1722c5a5b76da60b4c1d/HandheldCompanion/Devices/MSI/ClawA1M.cs#L886-L887)).
- `41` (`0x29`, "LaunchMcxMainUI") is the MSI button, and `88` (`0x58`,
  "LaunchMcxOSD") is Quick Settings
  ([L26-L30](https://github.com/Valkirie/HandheldCompanion/blob/51ede17ce0a6b2919acf1722c5a5b76da60b4c1d/HandheldCompanion/Devices/MSI/ClawA1M.cs#L26-L30),
  [L899-L900](https://github.com/Valkirie/HandheldCompanion/blob/51ede17ce0a6b2919acf1722c5a5b76da60b4c1d/HandheldCompanion/Devices/MSI/ClawA1M.cs#L899-L900)).

Claw Control only **subscribes** to these events; it sends nothing to the EC or
the controller. HC restarts the `ACPI\PNP0C14` device if the class is missing
(L837). Claw Control does **not** do that: it is a system change, and it would
need the user's decision.

**Measured on our Claw, 2026-11-29** (`claw-probe buttons`, CI run
[46310661506](https://github.com/Armengedon/claw-control/actions/runs/46310661506),
commit `36dcf38`, listen only):

| Press | `MSIEvt` | Low byte |
|---|---|---|
| MSI button, short | `0x00220029` | `0x29` (41), as HC says |
| MSI button, long (~2 s) | `0x00220029`, **one** event | the same as short: cannot be told apart |
| Quick Settings | `0x00220058` | `0x58` (88), as HC says |

- One event per press. Each one has `InstanceName` `ACPI\PNP0C14\0_0`,
  `Active` true, and a `TIME_CREATED` timestamp. The high word `0x0022` was the
  same in every event; we ignore it, as HC does.
- The events arrive both with MSI Center M open and with its window closed.
  Its background processes (`MSI_Center_M_Launcher`, `_Server` and others)
  kept running, and **reopened the MSI Center M window when the button was
  pressed**. So while MSI Center M is installed and running, one press is seen
  by both programs.
- Not yet known: whether the event fires with no MSI process running at all.
  That can only be checked in phase 5, after MSI Center M is removed from
  startup and the Claw is rebooted, and only with the user's decision.

Decoding (`crates/core`, `buttons`): the low byte of `MSIEvt`, where `0x29`
means the MSI button and `0x58` means Quick Settings, and anything else is
ignored.

## Sources

Each was read at the commit shown. Studied only, nothing copied.

| Project | Files | Commit (date) | License | What it provided |
|---|---|---|---|---|
| Linux kernel `hid-msi` driver (Zhouwang Huang, Denis Benato, Valve) | `drivers/hid/hid-msi.c`, `drivers/hid/hid-ids.h` | `4dd10fbb` (2026-11-06) | GPL-2.0-or-later | Packet format, read/switch mode flow, ACK handling, PIDs, firmware-version layouts. **Primary source.** |
| Handheld Daemon (hhd) | `src/hhd/device/claw/base.py` | `1f21679f` (2026-10-16) | LGPL-2.1 | Mode bytes, PIDs, vendor usages, SYNC_TO_ROM use |
| Handheld Companion (Valkirie) | `HandheldCompanion/Devices/MSI/ClawA1M.cs` | `51ede17c` (2026-09-24) | CC BY-NC-SA 4.0 (`LICENSE.md`) | Full command list, Windows HID usage page/usage per PID |
| InputPlumber (ShadowBlip) | `src/drivers/msi_claw/*` | `ed1cbcbe` (2026-11-05) | GPL-3.0 | Gamepad input and rumble reports only; no config commands |

### Windows shortcut format (not the controller)

Used for the Claw Control shortcuts (`crates/core/src/shortcut.rs`), so toasts
show "Claw Control" and autostart works. They are not related to the HID
protocol.

| Source | What | License / terms | What it provided |
|---|---|---|---|
| Microsoft [MS-SHLLINK] Shell Link Binary File Format, §2.5 ExtraData, §2.5.7 PropertyStoreDataBlock | Open Specification | Microsoft Open Specifications Promise | Block layout, signature `0xA0000009`, TerminalBlock |
| Microsoft [MS-PROPSTORE] Property Store Binary File Format, §2.2 | Open Specification | Microsoft Open Specifications Promise | Serialized property storage, version `1SPS`, integer-name values |
| Microsoft [MS-OLEPS] Object Linking and Embedding Property Set Data Structures, §2.7 UnicodeString, §2.15 TypedPropertyValue | Open Specification | Microsoft Open Specifications Promise | `VT_LPWSTR` (`0x001F`) and the string layout |
| Windows SDK `propkey.h`, `PKEY_AppUserModel_ID` | Public header | Windows SDK license | Format id {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}, property id 5 |
| [`mslnk`](https://crates.io/crates/mslnk) 0.1.8 | Rust crate (dependency, not copied) | MIT | Writes the shortcut header and strings |

The bytes are written from the specs, not copied from other code. On the desktop
PC, Windows read a generated shortcut back with `System.AppUserModel.ID =
ClawControl.Tray` and the right target (2026-11-30).

### Where each fact is (permalinks at the commits above)

Linux `hid-msi.c` (`L` = line):

- Report IDs, packet size and config endpoints:
  [L39-L45](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L39-L45)
- Command and mode values:
  [L53-L76](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L53-L76)
- Packet layout (`claw_command_report`):
  [L282-L288](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L282-L288)
- Parsing the `0x27` reply:
  [L390-L404](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L390-L404)
- Reply checks and ACK handling:
  [L489-L551](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L489-L551)
- Output header and send, orphan ACK:
  [L565-L645](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L565-L645)
- SWITCH_MODE payload:
  [L656-L678](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L656-L678)
- READ_GAMEPAD_MODE with a 25 ms wait:
  [L722](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L722)
- Firmware-version layouts:
  [L1796-L1823](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c#L1796-L1823)
- Config channel only on endpoints `0x82`/`0x83`:
  [`msi_probe`](https://github.com/torvalds/linux/blob/4dd10fbbeb9c33709edc89916e19c03c780a0751/drivers/hid/hid-msi.c),
  the `ep ==` check

Linux `hid-ids.h`: the PIDs are under `USB_VENDOR_ID_MSI_2`
(`USB_DEVICE_ID_MSI_CLAW_*`), file at the same commit.

hhd `base.py`: [mode packets and PIDs, L38-L46](https://github.com/hhd-dev/hhd/blob/1f21679fda513969c602c8ed90f1bddcd358196c/src/hhd/device/claw/base.py#L38-L46).

HC `ClawA1M.cs`:

- Mode and command enums:
  [L39-L84](https://github.com/Valkirie/HandheldCompanion/blob/51ede17ce0a6b2919acf1722c5a5b76da60b4c1d/HandheldCompanion/Devices/MSI/ClawA1M.cs#L39-L84)
- PIDs and usage filters:
  [L135-L137, L181-L186](https://github.com/Valkirie/HandheldCompanion/blob/51ede17ce0a6b2919acf1722c5a5b76da60b4c1d/HandheldCompanion/Devices/MSI/ClawA1M.cs#L135-L186)
- SwitchMode packet:
  [L482-L502](https://github.com/Valkirie/HandheldCompanion/blob/51ede17ce0a6b2919acf1722c5a5b76da60b4c1d/HandheldCompanion/Devices/MSI/ClawA1M.cs#L482-L502)

InputPlumber:
[`src/drivers/msi_claw`](https://github.com/ShadowBlip/InputPlumber/tree/ed1cbcbe3fdfd20b35cc1687234e1de8dda15cab/src/drivers/msi_claw).

## Rules

- Firmware is **never** written to the controller.
- Every command that is sent is first checked byte by byte against at least one
  source here (skill `verify-hid`).
- Only the commands in "Used by Claw Control" are sent. Adding another one means
  updating this file first.
