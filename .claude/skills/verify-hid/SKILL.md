---
name: verify-hid
description: Check an MSI Claw controller HID command byte by byte against the sources in docs/hid-protocol.md before sending it or adding it to the code. Use it whenever an HID command is created or changed (mode, RGB or any report to interface MI_01).
---

# Verify an HID command

Project rule: **no source, no send**. And **never** firmware.

1. **Identify the command**: what it does, which interface it targets (usually `MI_01`), report type (output/feature) and the exact bytes, in hex.
2. **Rule out firmware**: if the command or its context in the source mentions firmware, bootloader, flash, DFU or update, **stop and ask the user**. Do not continue.
3. **Find the source** in the table in `docs/hid-protocol.md`. Read the original code or documentation of at least one of them and locate the same command.
4. **Compare byte by byte** in a table:

   | Byte | Ours | Source | Meaning |
   |---|---|---|---|

   Any unexplained difference = not verified.
5. **Record it** in `docs/hid-protocol.md`: the command, the bytes, the source (file, line or commit, link) and its license and credit. Do not copy code: describe the protocol in your own words.
6. **Verdict**: `VERIFIED (source X)` or `NOT VERIFIED (reason)`. If it is not verified, the command is not used in code that runs against the controller.
