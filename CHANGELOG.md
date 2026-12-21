# Orbit releases

## [0.3.0](https://github.com/Peperoni21/orbit-logitech-ghub-rust/releases/tag/v0.3.0) · Device discovery and English UI

- Open **Devices** to see Logitech HID devices, receivers and responding slots. Orbit distinguishes full controls, read-only data and detection only.
- Read names and battery percentages from additional compatible HID++ mice and keyboards. Unknown models remain visible without configuration commands.
- Switch between English and Russian from the main window. The interface, tray menu and status messages follow the saved language.
- Refresh with **F5** or let Windows hardware notifications trigger a scan. Orbit now shares one HID enumeration across both drivers and the device list.
- Copy a diagnostic report without paths, serial numbers, personal profile data or device-supplied names. Use `--devices` for a local listing with names and available battery levels.

**Hardware coverage** · Configuration remains limited to the G PRO X SUPERLIGHT 2 and G PRO X 2 LIGHTSPEED. [Discovery details](docs/DISCOVERY.md) · [Hardware checks](README.md#hardware-checks-and-limitations)

## 0.2.0 · PRO X controls

- Configure X/Y DPI, wireless polling rate, five-band EQ and headset sleep timer.
- Read back the active polling channel and active EQ slot.
- Monitor two batteries from the tray, save local profiles and optionally restore wireless rate and EQ after reconnect.
