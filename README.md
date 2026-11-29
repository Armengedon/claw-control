# Claw Control

[![CI](https://github.com/Armengedon/claw-control/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Armengedon/claw-control/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/Armengedon/claw-control)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-0078D6)
![Rust 2024](https://img.shields.io/badge/rust-2024_edition-orange?logo=rust)
![Status: early development](https://img.shields.io/badge/status-early_development-yellow)

Lightweight Windows tray app that replaces the MSI Center M features that
actually get used on the **MSI Claw 8 AI+ A2VM**:

- **Controller mode switching** (gamepad ↔ desktop) from the MSI button,
  with an on-screen notice that never steals focus from games or Moonlight.
- **RGB lights** per mode.
- **Update notices** for BIOS, ME firmware, drivers and MSI Center M.

The controller firmware is **never** touched: that stays with MSI Center M.

## Status

Early development: there is no usable release yet.

| Phase | What | Status |
|---|---|---|
| 1 | Tooling, repo, HID protocol study | Done |
| 2 | Read the current controller mode | Done |
| 3 | Change the mode (MSI button, tray), then the RGB lights | In progress (mode switch works; tray app in test) |
| 4 | Update notices (MSI support API) | Planned |
| 5 | Replace MSI Center M (battery limit, then remove from startup) | Planned |

## Layout

```
crates/core      Pure, testable logic (protocol, modes, MSI API)
crates/platform  Windows adapters (HID, MSI button, USB reconnection)
crates/app       Executable: tray, on-screen notice and settings (Slint)
docs/            HID protocol and notes
```

## Building

Requires Windows and a stable [Rust toolchain](https://rustup.rs).

```powershell
cargo test --workspace     # tests
cargo run -p claw-control  # run in debug mode
```

CI builds `claw-control.exe` on every push to `main`: download it as the
`claw-control` artifact of the
[latest CI run on `main`](https://github.com/Armengedon/claw-control/actions/workflows/ci.yml?query=branch%3Amain)
(GitHub deletes artifacts after 90 days).

## Releases

Versioned builds are on the [Releases](https://github.com/Armengedon/claw-control/releases)
page: `claw-control-vX.Y.Z-windows-x64.zip` (contains `claw-control.exe` and the
`claw-probe.exe` hardware test tool) and `SHA256SUMS.txt`. Versions `0.x` are
pre-releases. The `.exe` files are not code-signed yet, so Windows SmartScreen
may warn on first run. Each build carries a GitHub build attestation:

```powershell
gh attestation verify claw-control-v0.1.0-windows-x64.zip --repo Armengedon/claw-control
```

To cut a release: bump `version` in the root `Cargo.toml` through a PR, then
after it is merged tag `main` and push the tag:

```powershell
git tag -a v0.1.0 -m "Claw Control v0.1.0"; git push origin v0.1.0
```

`release.yml` runs the full CI, checks that the tag is on `main` and matches
`Cargo.toml`, and publishes.

## Contributing

This is a personal project and does not accept outside contributions for now.

## Credits

The controller protocol is studied from open-source projects and reimplemented,
never copied; sources are tracked in
[docs/hid-protocol.md](docs/hid-protocol.md), with their licenses: the Linux
kernel `hid-msi` driver, Handheld Daemon, Handheld Companion and InputPlumber.

## Disclaimer

Claw Control is an unofficial project, not affiliated with or endorsed by MSI.
"MSI", "Claw" and "MSI Center" are trademarks of their respective owners.
It talks to the controller over USB HID; use it at your own risk.

## License

[MIT](LICENSE).
