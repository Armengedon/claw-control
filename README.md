# Claw Control

Lightweight Windows app that replaces the MSI Center M features that actually
get used on the MSI Claw 8 AI+ A2VM:

1. Switch the controller mode instantly (XInput / DInput / desktop) with an on-screen notice.
2. RGB lights per mode.
3. Update notices for BIOS, ME firmware, drivers and MSI Center M.

The controller firmware is **never** touched: that stays with MSI Center M.

## Layout

```
crates/core      Pure, testable logic (protocol, modes, MSI API)
crates/platform  Windows adapters (HID, MSI button, USB reconnection)
crates/app       Executable: tray, on-screen notice and settings (Slint)
docs/            HID protocol and notes
```

## Development

```powershell
cargo test --workspace     # tests
cargo run -p claw-control  # run in debug mode
```

GitHub Actions builds `claw-control.exe` on every push to `main`.

## Credits

The controller protocol has been studied from open-source projects; see
[docs/hid-protocol.md](docs/hid-protocol.md).

## License

[MIT](LICENSE).
