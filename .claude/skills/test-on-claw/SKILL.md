---
name: test-on-claw
description: Prepare step-by-step instructions for the user to test, on the MSI Claw, an .exe built by GitHub Actions - what to download, what to do, what to watch and what to report back. Use it when a change touches the controller (read or change mode, lights, MSI button) and must be tested on the hardware.
---

# Test on the Claw

The Claw only downloads and runs the `.exe` from CI; development happens on the desktop PC.

Before writing the steps:
- Check that the commit is on `main` (or on the PR branch being tested) and that CI passed (`gh run list --limit 1`). If not, say so and do not prepare the test.
- If the test sends HID commands, confirm they are verified (skill `verify-hid`).

Write the test like this, short and numbered. The repo is in English, but **write these instructions to the user in Spanish**:

1. **Download**: the `claw-control` artifact from the latest CI run (link to the run).
2. **Before starting**: expected initial state (current mode, lights) and how to roll back if something goes wrong (e.g. close the app; MSI Center M is still installed).
3. **Steps**: one action per step.
4. **What to watch** at each step: what should happen and what would count as a failure. Remember that changing mode disconnects and reconnects USB for a few seconds; that is expected.
5. **What to report back**: the exact text of the log or window, photos if lights are involved, and whether Moonlight lost focus.

One test at a time; do not chain changes without the result of the previous one.
