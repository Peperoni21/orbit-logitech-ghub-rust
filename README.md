<p align="center">
  <img src="docs/orbit.svg" width="210" alt="Orbit">
</p>
<h1 align="center">Orbit · A Logitech G HUB alternative in Rust</h1>
<p align="center">
  Set your mouse DPI, tune your headset EQ and check both batteries from the Windows tray.<br>
  <strong>Windows x64 &nbsp;·&nbsp; Portable &nbsp;·&nbsp; Russian UI &nbsp;·&nbsp; GPL-3.0-or-later</strong>
</p>
<p align="center">
  <a href="https://github.com/Peperoni21/orbit-logitech-ghub-rust/releases"><strong>Download for Windows</strong></a>
  &nbsp; · &nbsp; <a href="README.ru.md">На русском</a>
  &nbsp; · &nbsp; <a href="#build-from-source">Build from source</a>
  &nbsp; · &nbsp; <a href="https://github.com/Peperoni21/orbit-logitech-ghub-rust/issues">Report a bug</a>
</p>

![Orbit showing mouse sensitivity, polling rate and headset controls side by side](docs/overview.png)

Orbit is a small Windows app for two Logitech devices. It talks directly to their LIGHTSPEED receivers. The app runs locally without an account, telemetry, a background service or a separate driver installer.

| Device | Controls |
| --- | --- |
| **G PRO X SUPERLIGHT 2** | Linked or independent X/Y DPI, polling rate from 125 to 8,000 Hz where supported, lift-off distance and return to onboard mode |
| **G PRO X 2 LIGHTSPEED** | Five-band EQ (±12 dB), sidetone, microphone noise reduction, sleep timer, Windows volume and mute |
| **Both** | Battery and charging status, local profiles, recovery of previous settings and optional restore on reconnect |

## Get started

1. Download **Orbit.exe** from [Releases](https://github.com/Peperoni21/orbit-logitech-ghub-rust/releases). Plug in the USB receivers, turn on the headset and wake the mouse.
2. Quit G HUB before changing settings. Its agent can reapply a different profile when it starts.
3. Run Orbit as a regular user. Choose **Обновить** (Refresh) to check devices now. Orbit also checks about once a minute.
4. Edit a setting, then choose **Применить** (Apply) on that device. Headset audio and EQ share one Apply button.

### Two battery icons in the tray

<img src="docs/tray.png" width="360" alt="Mouse and headset icons with battery percentages on dark and light taskbars">

Choose **В трей** (To tray). Orange means low battery. Dashes mean the device has no current reading. Left-click either icon to bring Orbit back, or right-click to quit. If an icon is missing, check the Windows tray overflow.

### Keep your settings after sleep

![Independent X and Y sensitivity and the five-band equalizer](docs/eq.png)

Set the wireless polling rate and EQ, apply them, then open **Профили** (Profiles). Enable either restore option to remember its confirmed value. Orbit checks it at startup and when it detects a reconnect. The wireless rate also restores if the mouse reverts to onboard mode. Selecting **К памяти мыши** (Return to onboard memory) disables rate restoration.

Orbit keeps three files in `%LOCALAPPDATA%\Orbit\`. You can back them up before switching PCs.

| File | What it stores |
| --- | --- |
| `profiles.json` | Named presets. Loading one lets you review it before applying changes. |
| `recovery.json` | Per-device values before the last manual change and the last settings sent. |
| `reconnect.json` | Only the wireless polling rate and EQ you opted to restore. |

## Hardware checks and limitations

Tests used one mouse and one headset over LIGHTSPEED. Orbit reads back the settings reported by the devices. These checks do not measure USB event timing or acoustic response.

| Verified on hardware | Result |
| --- | --- |
| Battery | Both devices reported percentages |
| Mouse | 800 → 810 → 800 DPI, switching between software and onboard modes |
| Wireless rate | 1,000 → 2,000 → 1,000 Hz and 4,000 → 2,000 → 4,000 Hz |
| Headset EQ | All five bands read back. The 80 Hz band went from +6 to +5 dB and back while the other bands stayed unchanged. |
| Sleep timer | 15 → 16 → 15 minutes |

Writes for lift-off distance, sidetone, noise reduction and Windows audio levels or mute still need hardware testing. Wired mouse support is experimental. Headset control requires the LIGHTSPEED receiver. Bluetooth and 3.5 mm connections are unsupported.

<details>
<summary><strong>Can I uninstall G HUB?</strong></summary>

Orbit sends device commands without the G HUB agent. The Logitech updater service was still installed during testing. A full uninstall and its effect on drivers have not been tested. Back up your profiles first. Orbit cannot import them.

Keep G HUB if you need firmware updates, button remapping, macros, game switching, BLUE VO!CE or DTS. Use one configurator at a time.

</details>

<details>
<summary><strong>What if my settings change or a write fails?</strong></summary>

The mouse can switch to software mode when you apply settings, which may change how its buttons behave. Orbit leaves onboard profiles intact. The headset EQ uses the active slot. Orbit does not explicitly save EQ to flash.

If a device rejects an update, some earlier settings may already have taken effect. Refresh and check the values. In Profiles, choose **До изменений** (Before changes) or **Последняя отправка** (Last sent), review the values and apply them to the affected device.

</details>

## Build from source

Use stable Rust on Windows x64. For the default MSVC target, install the Visual Studio C++ Build Tools and Windows SDK.

```powershell
git clone https://github.com/Peperoni21/orbit-logitech-ghub-rust.git
cd orbit-logitech-ghub-rust
cargo build --locked --release
.\target\release\orbit.exe
```

Run `Orbit.exe --tray` to start hidden. For a read-only device report, run `.\Orbit.exe --status | Out-String` in PowerShell from the executable's directory.

### How it works

The [mouse module](src/mouse.rs) uses HID++. The [headset module](src/headset.rs) uses Centurion and the [audio module](src/audio.rs) uses Windows Core Audio. A [worker thread](src/control.rs) handles device I/O. The [egui window](src/desktop.rs) renders on demand and skips drawing when hidden. See the [protocol notes in Russian](docs/PROTOCOLS.md) for packet layouts and references.

### Contributing

For a bug report, include the device model, connection type, Windows and Orbit versions, and steps to reproduce. Remove personal identifiers from diagnostics. For a new device, verify its USB IDs and HID collection and add tests using anonymized replies. The tests run without physical devices.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release
```

## License

[GPL-3.0-or-later](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.txt)

Orbit is an independent project. Logitech and G HUB are trademarks of their respective owners.
