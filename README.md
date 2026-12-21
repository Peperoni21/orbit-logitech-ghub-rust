<p align="center">
  <img src="docs/rhub.svg" width="210" alt="R HUB">
</p>
<h1 align="center">R HUB · A Logitech G HUB alternative in Rust</h1>
<p align="center">
  Switch mouse profiles, set keyboard lighting and tune headset EQ.<br>
  <strong>Windows x64 &nbsp;·&nbsp; Portable &nbsp;·&nbsp; English / Русский &nbsp;·&nbsp; GPL-3.0-or-later</strong>
</p>
<p align="center">
  <a href="https://github.com/Peperoni21/orbit-logitech-ghub-rust/releases/download/v1.0.0/R-HUB-1.0.0.exe"><strong>Previous release · 1.0.0 (.exe)</strong></a>
  &nbsp; · &nbsp; <a href="https://github.com/Peperoni21/orbit-logitech-ghub-rust/releases/tag/v1.0.0">Release notes</a>
  &nbsp; · &nbsp; <a href="README.ru.md">На русском</a>
  &nbsp; · &nbsp; <a href="CHANGELOG.md">Changelog</a>
  &nbsp; · &nbsp; <a href="https://github.com/Peperoni21/orbit-logitech-ghub-rust/issues">Report a bug</a>
</p>

**[Build R HUB 1.1.0 from source](#build-from-source)** for per-device profiles, automatic discovery and experimental keyboard lighting. The previous Windows download above is version 1.0.0.

![R HUB mouse settings with sample battery and DPI readings](docs/overview-en.png)

R HUB, formerly Orbit, talks directly to Logitech USB devices and LIGHTSPEED receivers. It runs locally on Windows without a separate service, account or telemetry. The app renders on demand and skips drawing while hidden.

| Device | Controls |
| --- | --- |
| **G PRO X SUPERLIGHT 2** | Linked or independent X/Y DPI, polling rates from 125 to 8,000 Hz where available, lift-off distance and return to onboard mode |
| **G PRO X 2 LIGHTSPEED** | Five-band EQ (±12 dB), sidetone, microphone noise reduction, sleep timer, Windows volume and mute |
| **Both PRO X models** | Battery and charging status, local profiles, change history, optional restore on reconnect and low-battery notifications |
| **G403 HERO · USB** | Detection by USB ID. Experimental single-axis DPI and 125–1,000 Hz polling options depend on the HID++ replies. |
| **Compatible keyboards** | Experimental fixed colour and brightness for the primary keys. Monochrome models expose brightness only. |
| **Other Logitech devices** | Detection and read-only information, including battery percentages on compatible HID++ models |

## First run

1. Keep the unsigned portable `R-HUB-1.1.0.exe` in a permanent folder or [build it from source](#build-from-source).
2. Quit Orbit or an older R HUB from its tray menu. Quit G HUB, too. Its agent can reapply different settings.
3. Connect your Logitech devices over USB or LIGHTSPEED and run R HUB. Press **F5** to refresh. Choose **Settings → Language** to switch between English and Russian.
4. Select a device, edit its settings and click **Apply**. An orange dot marks a device with unsaved edits. Switching pages keeps the edits. **Discard** affects only the selected device.

### Switch profiles in one click

Each supported device has five numbered buttons. Click an empty number to save the settings shown, including edits. Click a saved number to apply just that device's settings. Right-click a number or choose **•••** to name, replace or clear a slot. The same menu lets you recover edits from before a quick switch.

These are local presets. Onboard memory stays intact. A headset preset applies the hardware settings and leaves Windows volume and mute alone. The mouse and headset use separate banks per model. The keyboard bank also uses a local device key.

![Five slots on a device page and the profile editor](docs/profiles-en.png)

### Keyboard lighting

Select a colour and brightness, then choose **Apply** or save a slot. R HUB checks the keyboard model, HID++ features, key zone and fixed effect before enabling controls. Experimental candidates include G213, G413, G512/G513, G815, G915 and selected G515 and G915 X variants. Firmware and connection type matter. [Protocol checks and exact IDs](docs/DISCOVERY.md#keyboard-lighting)

![G815 colour and brightness preview with sample profiles](docs/keyboard-en.png)

Brightness scales the RGB values within the keyboard's physical brightness limit. On HID++ 8071 devices the preview shows the requested colour or last send. The device does not report the displayed colour. **Release control** hands the lighting back to the keyboard. R HUB also attempts this on a normal exit and at the first background scan after five minutes of Windows inactivity. A forced exit or unplug can interrupt cleanup. Reconnect the keyboard if needed. Keyboard controls were tested with simulated replies.

### G403 HERO

A wired [G403 HERO](https://github.com/libratbag/libratbag/blob/master/data/devices/logitech-g403-hero.device) appears even if the device does not reply to settings requests. If the controls are unavailable, close G HUB, connect a single mouse of this model and press **F5**. Check **All devices → Copy report** for the `g403=` result.

**Apply** switches to software mode. To return to the stored profile, choose **Use onboard mode**. This model has no battery indicator or automatic restore. The controls have been tested with simulated replies only.

![G403 HERO showing sample DPI and polling rate](docs/g403-en.png)

### PRO X mouse and headset

Click the DPI value to type a number. The slider gives more space to lower sensitivities. Select **Split X / Y** for independent axes. The interval shown next to the polling rate is calculated from the selected rate.

On **PRO X 2 → Equalizer**, choose a preset or drag the five handles. Double-click a handle to reset that band to 0 dB. The headset's **Apply** button covers audio and EQ together.

![R HUB five-band equalizer with sample gains](docs/eq-en.png)

<details>
<summary><strong>Audio and microphone controls</strong></summary>

![Audio and microphone with example values](docs/sound-en.png)

Windows must expose the PRO X 2 endpoints for their controls to appear. R HUB never selects another sound card as a fallback.

</details>

## Resizing the window

The sidebar and controls share a single outlined frame, centred in wide windows. In a short window, scroll the settings while **Apply** and **Discard** remain in the footer.

![Bounded R HUB layout in a wide window](docs/wide-en.png)

## Windows and the tray

**Closing the window keeps R HUB in the tray by default.** Each available PRO X battery gets its own icon. With no battery readings, a single R HUB icon opens the app. Right-click for **Refresh devices** or **Quit**. If Windows rejects all icons, closing exits the app.

<img src="docs/tray.png" width="360" alt="Mouse and headset battery icons on light and dark taskbars">

Under **Settings**, enable **Start with Windows** to launch in the tray when you sign in. It starts off. R HUB registers the current executable with `--tray` for your Windows account. After moving the executable, open the new copy and select **Update path**. Disable startup before removing the file.

Choose a **Low battery** threshold of 5%, 10%, 15% or 20%. Alerts are off by default. Each device alerts once until it charges, recovers by at least five percentage points above the threshold, or you change the threshold or restart. Windows notification settings can suppress the alert.

![R HUB settings showing the default startup and tray options](docs/settings-en.png)

## Profiles and recovery

Under **•••** on a PRO X device, choose **Before changes**, **Last sent** or **Legacy profiles** to review values before applying them. R HUB initially splits the first five compatible legacy profiles for each device. Saving a slot creates `slots.json` and keeps the original `profiles.json` available for manual review.

To restore wireless rate or EQ when a device reconnects, first apply it, then use the checkbox in **•••**. **Settings** lets you disable either restore even when the device is offline. Returning the SUPERLIGHT 2 to onboard mode disables wireless rate restoration. **F5** and the tray refresh perform a read-only scan.

<details>
<summary><strong>Profiles, local files and upgrading from Orbit</strong></summary>

R HUB writes to `%LOCALAPPDATA%\R HUB\`. Until you save each file there, it reads that file from `%LOCALAPPDATA%\Orbit\` if available. This includes previously enabled automatic restoration. Keep the old folder until you have backed up both locations.

| File | Contents |
| --- | --- |
| `slots.json` | Five independent quick slots per bank, with a local identifier for each keyboard |
| `profiles.json` | Legacy joint profiles, read only |
| `recovery.json` | Settings before the last manual change and the last request for each device |
| `reconnect.json` | Optional wireless rate and EQ restoration |
| `language.json`, `app.json` | Language, close behavior and battery alerts |

</details>

## Discovery and troubleshooting

R HUB includes 451 [USB ID Repository](https://usb-ids.gowdy.us/read/UD/046d) labels, supplemented by model-specific checks. Unknown devices can appear by name or product ID. The number of labels does not imply support for that many controls.

**All devices** lists Logitech HID interfaces grouped by Windows container, bus and product ID. R HUB hides virtual input devices and the extra G403 HID collection from the list but keeps them in the report. A detected receiver can have no awake peers. **Controls** indicates a supported device, **Read only** indicates a responding peer and **Detected** means Windows can see the interface. Check [device identification and sources](docs/DISCOVERY.md) for the model list.

![All devices with example receiver slots](docs/devices-en.png)

The app refreshes about once a minute and on hardware changes. **Copy report** copies model IDs and interface details locally without serial numbers, paths, battery levels, device-supplied names or profile values. The `--devices` command includes readable names and available percentages.

If the window disappears, try either tray icon first. **Settings → Open log** opens `%LOCALAPPDATA%\R HUB\rhub.log`. The app records session boundaries, tray events, connection state changes, failed operations and Rust panic locations. It keeps one previous log at around 128 KiB per file. A missing exit record can also mean Windows stopped the process. Review logs before sharing.

## Hardware checks and limitations

Tests used one mouse and one headset over LIGHTSPEED. The write checks below were performed with Orbit 0.2.0. R HUB 1.0.0 was checked for discovery and readback without changing settings. R HUB reads back the settings reported by the devices. These checks do not measure USB event timing or acoustic response.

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

R HUB sends device commands without the G HUB agent. The Logitech updater service was still installed during testing. A full uninstall and its effect on drivers have not been tested. Back up your profiles first. R HUB cannot import G HUB profiles.

Keep G HUB if you need firmware updates, button remapping, macros, game switching, BLUE VO!CE or DTS. Use one configurator at a time.

</details>

<details>
<summary><strong>What if my settings change or a write fails?</strong></summary>

The mouse can switch to software mode when you apply settings, which may change how its buttons behave. R HUB leaves onboard profiles intact. The headset EQ uses the active slot. R HUB does not explicitly save EQ to flash.

If a device rejects an update, some earlier settings may already have taken effect. Refresh and check the values. Under **•••** on the PRO X page, choose **Before changes** or **Last sent**, review the values and apply them to the affected device.

</details>

## Build from source

Use stable Rust on Windows x64. For the default MSVC target, install the Visual Studio C++ Build Tools and Windows SDK. Use a developer shell with `rc.exe` on PATH for an Explorer icon, or `windres` on the GNU target. Run these commands in the directory containing `Cargo.toml`.

```powershell
cargo build --locked --release
.\target\release\rhub.exe
```

Run `.\R-HUB-1.1.0.exe --tray` to start hidden. For a read-only device report, run `.\R-HUB-1.1.0.exe --status | Out-String` in PowerShell from the executable's directory.

### How it works

The [SUPERLIGHT 2](src/mouse.rs) and [G403 HERO](src/hero.rs) drivers use HID++. The [headset module](src/headset.rs) uses Centurion and the [audio module](src/audio.rs) uses Windows Core Audio. A [worker thread](src/control.rs) handles device I/O. The [egui window](src/desktop.rs) renders on demand and skips drawing when hidden. See the [1.1 review](docs/REVIEW-1.1.md), [device research](docs/DEVICE-RESEARCH.md), [discovery notes](docs/DISCOVERY.md) and [protocol notes in Russian](docs/PROTOCOLS.md) for packet layouts and references.

The [UI gallery test](src/ui/preview.rs) renders these screenshots with sample readings, including battery values and profile names. It uses the same software renderer as the Windows app.

### Contributing

For a bug report, include the device model, connection type, Windows and R HUB versions, and steps to reproduce. Remove personal identifiers from diagnostics. For a new device, verify its USB IDs and HID collection and add tests using anonymized replies. The tests run without physical devices.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release
```

## License

[GPL-3.0-or-later](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.txt)

R HUB is an independent project. Logitech and G HUB are trademarks of their respective owners.
