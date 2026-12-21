# R HUB releases

## 1.1.0 · Device profiles and keyboard lighting

- Keep the interface in one outlined frame. Centre it on wide displays and pin the action bar when the settings need to scroll.
- Show five quick profiles on each supported device page. Save edits to an empty number and click a filled number to apply only that device's settings. Keep original Orbit and R HUB profiles available for review.
- Discover more Logitech HID devices at startup and after hotplug. Include 451 public USB names, recent models, modern HID++ long report collections and other active peers behind a shared receiver. Open device pages from the inventory.
- Offer experimental static colour and brightness on compatible keyboards. Validate the primary zone, effect and model. Keep writes in RAM and release software lighting control on request, idle or exit.
- Recheck identity before sending settings. Preserve pending edits through missed scans, verify profile results against fresh readings and avoid rescanning unrelated devices after every successful click.
- Make F5 and tray refresh read-only. Allow users to disable automatic EQ or polling rate restoration while offline. Avoid listing the same PRO X 2 twice in Windows audio mode.
- See [review notes](docs/REVIEW-1.1.md) and [hardware limits](docs/DISCOVERY.md).

## 1.0.1 · Local build

- Show device pages only when Windows and the relevant driver detect the hardware. An empty PC starts on **All devices**. Unplugging a device removes its page.
- Show a single R HUB tray icon when no PRO X battery data is available. The tray menu lists only known battery levels.
- Identify the wired Logitech G403 HERO (`046D:C08F`) and keep its extra Windows HID collection and virtual keyboards in diagnostics only.
- Add experimental G403 HERO DPI and polling rate controls with readback. A failed settings probe leaves a detected mouse visible with a retry action. The report includes a `g403=` capability or failure code.
- Test the Windows interface layout from a G403 HERO report and simulated HID++ replies. Physical G403 HERO testing is still pending.

## [1.0.0](https://github.com/Peperoni21/orbit-logitech-ghub-rust/releases/tag/v1.0.0) · R HUB for Windows

Orbit is now R HUB. Exit Orbit from its tray menu before opening the new executable.

- Switch between dedicated mouse, headset, device list, profile and settings pages. Both battery levels remain visible.
- Drag five EQ handles, double-click to reset individual bands and edit DPI on a logarithmic scale. Discard edits independently for each device.
- Close the window to the tray by default. From either icon you can see both battery levels, request a refresh or quit.
- Choose whether to start in the tray at Windows sign-in and whether to receive low-battery warnings at 5%, 10%, 15% or 20%.
- Use **Settings → Open log** to see local session events and failures. Device work is isolated from the window and failed commands are never resubmitted by the panic handler.
- Keep existing Orbit profiles, language, recovery snapshots and restore preferences. New saves go to `%LOCALAPPDATA%\R HUB` and leave the old files intact.

See the [English guide](README.md) or [русское руководство](README.ru.md) for limitations and hardware checks.

## Orbit 0.3.0 · Device discovery and English UI

- Open **Devices** to see Logitech HID devices, receivers and responding slots. Orbit distinguishes full controls, read-only data and detection only.
- Read names and battery percentages from additional compatible HID++ mice and keyboards. Unknown models remain visible without configuration commands.
- Switch between English and Russian from the main window. The interface, tray menu and status messages follow the saved language.
- Refresh with **F5** or let Windows hardware notifications trigger a scan. Orbit now shares one HID enumeration across both drivers and the device list.
- Copy a diagnostic report without paths, serial numbers, personal profile data or device-supplied names. Use `--devices` for a local listing with names and available battery levels.

**Hardware coverage** · Configuration remains limited to the G PRO X SUPERLIGHT 2 and G PRO X 2 LIGHTSPEED. [Discovery details](docs/DISCOVERY.md) · [Hardware checks](README.md#hardware-checks-and-limitations)

## Orbit 0.2.0 · PRO X controls

- Configure X/Y DPI, wireless polling rate, five-band EQ and headset sleep timer.
- Read back the active polling channel and active EQ slot.
- Monitor two batteries from the tray, save local profiles and optionally restore wireless rate and EQ after reconnect.
