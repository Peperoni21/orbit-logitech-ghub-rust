# Logitech device identification on Windows

These are identification references for USB vendor `046D`. They do not establish R HUB support for controls. The ID catalog below comes from public driver code and device reports. Orbit 0.3.0, R HUB 1.0.0 and R HUB 1.0.1 were checked on Windows with a C54D receiver and a 0AF7 adapter. The machine also exposed [C232, a virtual keyboard](https://devicehunt.com/view/type/usb/vendor/046D/device/C232), reported by Windows as a G HUB virtual device. Other models in the table have not been tested with R HUB on physical hardware.

## Design references

| Project | Approach relevant to R HUB |
| --- | --- |
| [G-Lite](https://github.com/csmarvz/g-lite) | List hardware that only has diagnostic support. R HUB provides a local, opt-in clipboard report. |
| [OpenGHub](https://github.com/Slyvan25/OpenGHub) and [GFlick](https://github.com/R4ULtv/gflick) | Check device features before exposing controls. R HUB keeps a separate, stricter model check for writes. |
| [gHub-GUI](https://github.com/ysph/gHub-GUI) | Shared receiver IDs can be ambiguous. R HUB shows the receiver and its responding slots separately. |
| [G502 Hub](https://github.com/Ahmedxsaad/g502-hub) | Distinguish wired models and wireless transports and verify writes. R HUB records local settings for recovery and leaves flash profiles alone. |
| [gpx-battery](https://github.com/AngeloCore/gpx-battery) | Try several battery features across mouse generations. R HUB checks percentage capability before displaying a generic reading. |
| [windows-taskbar-battery](https://github.com/renanleonel/windows-taskbar-battery) and [TaskbarLogiBattery](https://github.com/batuhanbecel/TaskbarLogiBattery) | Present connected devices and charge together. R HUB does not depend on installed G HUB voltage curves. |
| [Open GHub](https://github.com/abidr/open-ghub) | Close to the tray and offer startup and quit controls. R HUB lets users disable close-to-tray independently. |
| [LogiBattery](https://github.com/Bin-2/LogiBattery) | Per-device battery alerts. R HUB has a configurable threshold and suppresses repeated alerts between charges. |
| [Solaar-Windows](https://github.com/jazzvier1/Solaar-Windows) | Start hidden, keep CLI diagnostics and restore the window on a second launch. |

These projects informed the design. R HUB uses its own Rust implementation and does not bundle these projects or their assets.

## What the scanner does

The [scanner](../src/discovery.rs) groups Logitech HID entries by Windows container, bus and product ID. When Windows provides no container ID, identical products can be grouped together. Bluetooth descriptors can appear if Windows exposes the Logitech vendor ID. USB labels apply to the USB bus. The two virtual input IDs C231 and C232 are filtered from navigation on all buses. The diagnostic report retains these interfaces.

[Optional reads](../src/discovery/probe.rs) use a long HID++ collection on recognized direct USB mice and keyboards or LIGHTSPEED, Unifying and Bolt receivers. The main view reuses readings from the device drivers. Startup, hotplug and periodic scans check the remaining slots on a known receiver even when a SUPERLIGHT 2 is already active. The confirmed mouse address is skipped. F5, tray refresh and `--devices` use a longer scan budget. Opening a page reuses the latest results. The scan limits waiting time and can miss slow or sleeping devices. Other headsets, unknown products and virtual keyboards are recorded without sending generic commands. Reported counts refer to groups of interfaces. The copyable report omits all user and device names.

### G403 HERO on Windows

A reported Windows configuration exposes a USB `046D:C08F` mouse with standard and `FF00:0001` / `FF00:0002` collections, an additional `HID 046D:C08F` collection with only `0059:0001`, and the virtual keyboard `C232`. R HUB keeps all three groups in the report. It hides the extra collection when the matching USB product is present and excludes virtual keyboards from the device list. Separate physical USB containers remain separate. Only a single G403 HERO with one matching long HID++ endpoint can receive settings.

The [G403 HERO driver](../src/hero.rs) uses `2201` for DPI, `8100` for mode and optionally `8060` for report intervals. A `g403=dpi+rate` or `g403=dpi` report confirms successful reads. Other codes identify the failing stage, such as `open-hid`, `feature-2201` or `mode-8100`. The report includes no DPI, polling or battery values. Control tests use simulated responses. A physical mouse is still needed for verification.

## Offline product names

[USB ID Repository](https://usb-ids.gowdy.us/read/UD/046d) provides the fallback names in [data/logitech-usb.tsv](../data/logitech-usb.tsv). The snapshot contains 451 USB PIDs under VID 046D from [usb.ids](https://github.com/usbids/usbids/blob/master/usb.ids) version 2026.11.25, blob `1dc8e13f8c5f7279ba0566a4a257b91a08820360`. It includes non-HID products too. Only devices enumerated by Windows HID can appear. Product strings and known models have priority over generic names. Unknown devices remain visible. A catalog match never enables writes by itself. No Logitech service files, assets or network access are required at runtime.

To regenerate the table, run `./tools/Import-UsbIds.ps1 -Path <local-usb.ids>` from the repository root. Check the [upstream license](https://github.com/usbids/usbids/blob/master/LICENSE), inspect the diff and update the snapshot attribution when changing versions. The build checks ordering and rejects duplicate IDs and invalid labels.

[OpenLogi's model table](https://openlogi.org/hidpp/model-ids) helped cross-check recent wired models and their wireless IDs, including C09F, C0A4, C0A7, C0A8, C347, C348, C351, C357, C35A, C35B and C360. Keep USB, Bluetooth, wireless product and receiver IDs distinct. The handwritten [model table](../src/discovery/catalog.rs) and [keyboard driver](../src/lighting.rs) are the authoritative lists in this build.

## Keyboard lighting

These are candidates for the experimental fixed-colour driver. None has been physically tested with this build. A compatible response to the identity and effects queries is mandatory. Some firmware will only offer an information page.

| Protocol | Candidate USB models | Checks and behavior |
| --- | --- | --- |
| 8070 | G213 C336, G413 C33A, G410 C330, G810 C331/C337, G910 C32B/C335, PRO C339, G512/G513 C33C and C342 | Read primary location, fixed effect index and function 12 colour. Restrict G213 to zone 0. Scale all channels together on G413. Use RAM byte 00 and compare actual RGB after sending. |
| 8071 | G815 C33F, G915 C33E and G915 TKL C343 | Read control flags. Select primary keys by location, leaving the logo alone. Request volatile control, use RAM byte 01 and verify the host mode. No 8100 profile switch. |
| 8071 plus 8101 | G515 LIGHTSPEED TKL C355, G515 TKL C358, G915 X C356/C357/C359 | Check the profile mode, track each transition and restore only transitions initiated by R HUB. A pre-existing host claim blocks a new write. |

For a supported LIGHTSPEED receiver, wireless IDs 407C/[407E](https://packagehub.suse.com/packages/solaar/1_1_5-bp155_1_15/), 408E, 40B4, 40B5 and 40B6 can identify G915, G915 TKL, G515 and G915 X variants. The device must report a usable unit ID. The corresponding USB ID must agree when present. A queued command must match the original connection, target, zone and effect on reopen.

The five buttons save local presets. Brightness scales each component of the selected RGB value. No onboard directory, key map or brightness register is written. On 8071 the displayed colour is a preview or the last successful send. The hardware does not return current RGB. Software ownership may suppress firmware idle dimming. On an idle Windows session R HUB tries to release ownership after five minutes, checked on background scans. R HUB also releases on request and normal exit. An interrupted or unverified handoff can require a physical reconnect. Identical control flags cannot distinguish another process that took over between reads. Use one configurator at a time.

See [the protocol references and model-specific observations](DEVICE-RESEARCH.md) and [Windows idle detection](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getlastinputinfo).

## Passive identification

Read bus type, VID, PID, product string and usage from [hidapi enumeration](https://docs.rs/hidapi/latest/hidapi/struct.DeviceInfo.html). Filter by USB before applying these IDs. One physical device can expose [several HID collections](https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/top-level-collections). Where available, group those by [Windows container ID](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-containerid). Grouping solely by VID and PID can collapse two identical receivers. Keep unknown products visible under their descriptor or VID/PID.

[Solaar's receiver registry](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/base_usb.py#L134-L190) distinguishes these USB PIDs. A receiver entry alone does not establish a paired model, charge or live radio connection.

| Family | USB PIDs in hexadecimal |
| --- | --- |
| LIGHTSPEED | C539, C53A, C53D, C53F, C541, C545, C547, C54D |
| Unifying | C52B, C532 |
| Logi Bolt | C548 |
| Nano | C518, C51A, C51B, C521, C525, C526, C52E, C52F, C531, C534, C535, C537 |
| EX100 | C517 |

Both the [PRO X SUPERLIGHT 2](https://github.com/pwr-Solaar/Solaar/issues/2785) and [PRO X SUPERLIGHT 2 DEX](https://github.com/pwr-Solaar/Solaar/issues/2904) used `C54D`. Their reported model IDs were `40A9C09B0000` and `40B8C0A00000`. Keep the full model check before configuring a mouse. A wireless product ID (WPID) describes the child. For example, [libratbag lists 4079 and C088](https://github.com/libratbag/libratbag/blob/master/data/devices/logitech-g-pro-wireless.device) under the same transport prefix for the PRO Wireless, while Solaar's USB entry uses C088.

### Selected model labels

Mouse and keyboard rows refer to direct USB. A headset PID may identify its dedicated adapter while the headset is asleep.

| Type | USB PID and suggested name | Source |
| --- | --- | --- |
| Mouse | C07D G502, C07E G402, C081 G900, C082 G403, C086 G903, C087 G703, C088 PRO Wireless, C08A MX Vertical | [Solaar](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/descriptors.py#L387-L399) |
| Mouse | C08B G502 HERO, C08D G502 LIGHTSPEED, C08E MX518, C090 G703 HERO, C091 G903 HERO, C093 M500S, C332 G502 Proteus Spectrum. C092 is shared. | [Solaar](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/descriptors.py#L400-L410) |
| Mouse | C095 G502 X PLUS, C098 G502 X Wireless, C099 G502 X | libratbag [PLUS](https://github.com/libratbag/libratbag/blob/master/data/devices/logitech-g502-x-plus.device), [Wireless](https://github.com/libratbag/libratbag/blob/master/data/devices/logitech-g502-x-wireless.device), [X](https://github.com/libratbag/libratbag/blob/master/data/devices/logitech-g502-x.device) |
| Mouse | C08F G403 HERO | [libratbag USB match](https://github.com/libratbag/libratbag/blob/master/data/devices/logitech-g403-hero.device) |
| Mouse | C094 PRO X SUPERLIGHT, C09B SUPERLIGHT 2, C0A0 SUPERLIGHT 2 DEX | Solaar reports [3005](https://github.com/pwr-Solaar/Solaar/issues/3005), [2785](https://github.com/pwr-Solaar/Solaar/issues/2785), [2836](https://github.com/pwr-Solaar/Solaar/issues/2836) |
| Keyboard | C336 G213, C339 PRO Gaming Keyboard, C33C G512, C33F G815, C341 K845, C343 G915 TKL | Solaar [keyboards](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/descriptors.py#L212-L224) and [PRO](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/descriptors.py#L411) |
| Keyboard | C33E G915, C352 PRO X TKL | [libratbag](https://github.com/libratbag/libratbag/blob/master/data/devices/logitech-g915.device), [Solaar report 3155](https://github.com/pwr-Solaar/Solaar/issues/3155) |
| Headset | 0A1F G930, 0A4D G430, 0A5B G933 | [Solaar USB list](https://github.com/pwr-Solaar/Solaar/blob/master/docs/usb.ids.txt) |
| Headset | 0A66 G533, 0A87 G935, 0AB5 and 0AFE G733, 0AC4 G535, 0ABA PRO X Wireless, 0B18 G522 LIGHTSPEED adapter, 0B19 G522 wired | [Solaar](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/descriptors.py#L427-L448) |
| Headset | 0AA7 G PRO, 0AAA G PRO X, 0AFB and 0AFC G PRO X 2 HID++ variants, 0AF7 G PRO X 2 LIGHTSPEED Centurion | HeadsetControl [HID++](https://github.com/Sapd/HeadsetControl/blob/master/lib/devices/logitech_gpro.hpp) and [Centurion](https://github.com/Sapd/HeadsetControl/blob/master/lib/devices/logitech_gpro_x2_lightspeed.hpp) |
| Headset | 0B21 G325 LIGHTSPEED | [HeadsetControl report 581](https://github.com/Sapd/HeadsetControl/issues/581) records timeouts using related models' queries. |

## Optional HID++ 2.0 queries

These queries send HID output reports to read state. Passive enumeration sends none. Limit queries to compatible vendor collections, use bounded timeouts and leave pairing, profiles and notification settings untouched.

1. For [R HUB's HID++ transport](../src/hidpp.rs), select `FF00:0002` or `FF43` usage `0202`, `0302`, `0602` or `0702`. Send a 20-byte report with header `11 address index command`, then up to 16 payload bytes and zero padding. Use address `FF` for direct USB or the child's receiver slot, commonly `01`. The command's high nibble is the function and its low nibble a nonzero software ID. Match report length, address, index and complete command. Discard unrelated events and handle matching errors separately. [Windows transport](https://github.com/batuhanbecel/TaskbarLogiBattery/blob/main/src/Hidpp.cs)
2. Resolve each feature through root index 0, function 0, passing its two-byte big-endian ID. Reject a missing index. Treat a timeout as unknown. Resolve indices per device. [Solaar feature lookup](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/hidpp20.py#L340-L372)
3. For `0005`, function 0 gives the byte count in payload byte 0. Call function 1 with the current byte offset, append at most 16 bytes per reply starting at payload byte 0 and stop at the advertised length. Decode the complete UTF-8 string and drop control characters. Function 2 returns the kind in byte 0, including `00` keyboard, `03` mouse, `05` trackball or `07` receiver. [Solaar name reader](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/hidpp20.py#L1703-L1734) · [kind values](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/hidpp20_constants.py#L246-L255)
4. For `1004`, function 0 payload byte 1 bit 1 indicates percentage support. Function 1 returns charge in byte 0, level flags in byte 1 and status in byte 2. Accept percentages within 0–100 when supported. Otherwise show a level if available, with flags 1 critical, 2 low, 4 good or 8 full. Status 0 means discharging, 1 or 2 charging, 3 complete and 4 error. [Linux HID++ driver](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-logitech-hidpp.c#L1451-L1575)
5. If `1004` is absent, `1000` function 0 returns current level, next threshold and status. Zero can mean unknown while charging. Here status 4 means slow charging. Linux treats results as coarse if function 1 reports fewer than ten levels or byte 1 bit 1 is clear. [Linux legacy battery logic](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-logitech-hidpp.c#L1100-L1218) · [Solaar decoder](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/hidpp20.py#L2023-L2036)

[LogitechBatteryMonitor's hardware tests](https://github.com/Recopec/LogitechBatteryMonitor) found voltage on a G903 HERO (`1001`) and G933 (`1F20`). Leave percentages unavailable without suitable calibration. A long-report-only probe can miss receiver registers carried on a separate short collection. [TaskbarLogiBattery](https://github.com/batuhanbecel/TaskbarLogiBattery/blob/main/src/Hidpp.cs#L99-L120) handles both lengths. The [PRO X 2 headset](PROTOCOLS.md) uses a separate Centurion transport.

## Source licenses

This note includes no upstream implementation code. [Solaar receiver files](https://github.com/pwr-Solaar/Solaar/blob/master/lib/logitech_receiver/base_usb.py#L1-L14) use GPL-2.0-or-later. [HeadsetControl](https://github.com/Sapd/HeadsetControl#license) lists GPL v3. [libratbag](https://github.com/libratbag/libratbag/blob/master/COPYING) and [TaskbarLogiBattery](https://github.com/batuhanbecel/TaskbarLogiBattery#license) list MIT. [LogitechBatteryMonitor](https://github.com/Recopec/LogitechBatteryMonitor#license) lists GPL v2. The [Linux HID++ driver](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-logitech-hidpp.c#L1) specifies GPL-2.0-only.
