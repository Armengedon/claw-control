# Claw Control — instructions for Claude

Windows tray app, in Rust, that replaces MSI Center M on an
MSI Claw 8 AI+ A2VM: switch the controller mode (gamepad/XInput ↔ desktop;
DInput is out of scope) with an on-screen notice, RGB lights per mode, and update notices.

## Rules that are never broken

- **Never write firmware to the controller.** Firmware updates are done with
  MSI Center M. If an HID command could be firmware-related, stop and ask.
- **Every HID command that is sent is first checked, byte by byte, against at
  least one source** documented in `docs/hid-protocol.md`. No source, no send.
- Do not copy code from other projects: study and reimplement. Record the
  license and credit of each source in `docs/hid-protocol.md`.
- Do not interfere with Moonlight: the on-screen notice never steals focus.
- Switching mode may cause a USB disconnect and re-enumeration (not always seen
  on our Claw): all code in `platform` must tolerate the device disappearing and
  coming back, and also staying connected.

## Language

- **Everything is in English**: code, comments, docs, skills,
  commit messages, branch names, PR titles and descriptions, and chat replies.

## Where each thing happens

- Development on the **desktop PC** (this machine). The Claw only downloads and
  runs the `.exe` built by GitHub Actions.
- Anything that touches the controller (read mode, change mode, lights) is
  tested by the user on the Claw, step by step. Give clear instructions on what
  to test and what to watch (skill `test-on-claw`).

## Architecture

- `crates/core`: pure logic, no Windows and no I/O. The protocol is functions
  bytes → bytes. Hardware is abstracted behind traits so it can be simulated in tests.
- `crates/platform`: Windows adapters (HID, Raw Input for the MSI button,
  USB reconnection, start with Windows).
- `crates/app`: executable, tray, on-screen notice and settings with Slint.

All new logic goes in `core` with tests, unless that is impossible.

## Before calling anything done

Skill `check`:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

CI (`.github/workflows/ci.yml`) runs the first three on Windows (job `build`)
and `cargo deny` on Linux (job `deny`).

Releases (`.github/workflows/release.yml`): a `vX.Y.Z` tag on `main` that
matches the root `Cargo.toml` version runs the full CI, then publishes a zip
(both `.exe` files), `SHA256SUMS.txt` and a build attestation. The user pushes
release tags, not Claude.

## Workflow: always through a PR

- `main` is protected: no direct pushes. Every change goes on its own branch
  (`feat/…`, `fix/…`, `chore/…`, `docs/…`) from an up-to-date `main`.
- Before opening the PR: skill `check` green.
- Right after opening the PR: skill `review-pr`, **once per PR** (independent
  review by a fresh subagent, posted on the PR). Fix blockers and important
  findings; anything left over stays visible in the PR for the user. Do not
  re-run the review after the fixes unless the user asks.
- Guardrails, never work around them (no other spellings, scripts or tools to
  get the same effect); if one gets in the way, ask the user:
  - The hook `.claude/hooks/guard.mjs` (tests: `node .claude/hooks/guard.test.mjs`)
    blocks `git push` to `main` and force pushes, and makes Claude ask the user
    before merging PRs, destructive commands (`git reset --hard`, `git clean`,
    recursive deletes in any spelling), deleting branches, tags, repos or
    GitHub API resources, and shell writes to the guardrail files.
  - `.claude/settings.json` makes Claude ask before editing the guardrail files
    (`CLAUDE.md`, `.claude/`, workflows, `deny.toml`) with the Edit/Write tools.
  - These are best-effort checks on the command text, not a sandbox.
- CI job `deny` (`deny.toml`) rejects dependencies with known vulnerabilities,
  non-crates.io sources or licenses outside the allowlist. Do not widen the
  allowlist without the user's OK.
- One PR per change, small. Title and description: what and why.
- Merge only with CI green, and **the user merges**, not Claude.
- After merging: back to `main`, `git pull` and delete the local branch.

## About the user

- Experienced programmer, but **new to Rust**. Explain Rust-specific concepts
  (ownership, borrowing, lifetimes, traits, `Result`/`?`, macros…) the first
  time they appear in the code, briefly and with the concrete example.
  No theory dumps.
- Priorities: efficient, fast, testable and good-looking.

## Project status

| Phase | What | Where | Status |
|---|---|---|---|
| 1 | Tooling, repo, HID protocol study | Desktop PC | Done (`docs/hid-protocol.md`) |
| 2 | Read the current controller mode, without changing anything | Claw | Done (`claw-probe`, 9/9 reads over 3 runs, both modes; `docs/hid-protocol.md` "Hardware results") |
| 3 | Change the mode (MSI button, tray, toast notice), then the RGB lights | Claw | Mode switch done (`claw-probe switch`, both directions); tray app in test; RGB pending (user: important) |
| 4 | Update notices (MSI support API) | Desktop PC | Pending |
| 5 | Replace MSI Center M: battery charge limit (EC, needs study and user OK), then disable its autostart (reversible) | Claw | Pending |

Update this table when each step is closed, and the "Status" table in
`README.md` with it.

## Reference data

- USB controller `VID_0DB0 PID_1901`: MI_00 = Xbox 360; MI_01 = vendor HID
  (mode and RGB); MI_02 = keyboard/mouse/consumer (MSI button).
- MSI support API (JSON):
  `https://www.msi.com/api/v1/product/support/panel?product=Claw-8-AI-plus-A2VMX&type=bios`
  (also `type=driver` and `type=utility`). Requires browser headers.
- Versions as of 2026-11-29: BIOS `E1T52IMS.114`, ME `20.0.11.1815`,
  Bluetooth `24.50.0.4`, MSI Center M `3.0.2610.0701`.
