# Architecture

The desktop app uses Tauri 2, React 19 and TypeScript. Rust owns ADB, Hyprland, WayVNC and session resources. Commands are allowlisted in `main.rs`; the frontend cannot execute arbitrary programs. The MVP uses VNC over a localhost listener plus `adb reverse`, without Wi-Fi or Internet.

`SessionManager` serializes connection operations and tracks its own headless output, WayVNC child, control socket and reverse mapping. Connection failures roll these resources back in reverse order. Mirror mode uses an existing selected output; extend mode creates a headless output and verifies its resulting mode. The application does not change physical outputs. Port selection checks both the local listener and existing ADB reverse mappings before reserving a nearby free port.

The provider traits separate device discovery, display enumeration and virtual display, streaming, transport, dependency and input capabilities. Only the Linux Hyprland implementations are active. Windows is reported as unsupported until a signed IddCx driver and a suitable VNC server have been validated on hardware. Mouse and keyboard are supplied by WayVNC/RFB; multitouch and pen pressure are unavailable.

`config.rs` resolves executables from a validated custom path, a bundled `binaries` directory, the application data directory, then `PATH`. Custom paths are saved in the platform configuration directory. The frontend saves non-sensitive device preferences locally. Logs from session actions and WayVNC are held in a bounded in-memory history and exposed through typed IPC commands. `adb track-devices` emits refresh events; periodic snapshots remain as a fallback and monitor the WayVNC child.

`session_journal.rs` writes an atomic, private ownership record as the Linux session acquires each resource. The record contains the owner PID and Linux process start time, selected USB serial and port, unique WayVNC control socket and app-created output name. Normal cleanup removes the record after its resources are released. At startup, the backend scans records whose original process no longer exists, checks the exact WayVNC command line and the virtual output backend, then removes only matching resources. A failed recovery keeps the record for a later retry. This crash recovery path has unit coverage but has not been exercised with a real forced backend termination.

Older sessions without a journal can be detected while their WayVNC process is still running. Detection requires the app-specific control socket and `TD-` output name to share a no-longer-running owner PID, a localhost WayVNC listener, a headless output with the matching name, and a matching ADB reverse mapping on an authorized USB device. The snapshot reports `RecoverableSession`; disconnecting from the GUI performs scoped cleanup. These older sessions are never automatically stopped at startup.

Relative display placement starts at the selected source output and moves past any existing monitor rectangle in the requested direction. Logical dimensions use the rotated physical size divided by scale, rounded up. A custom position that intersects another output is rejected. The effective monitor layout is checked again after Hyprland applies the mode.

AVNC automation is a persisted per-device preference enabled by default. After confirming ADB reverse, the backend starts AVNC with its documented `vnc://` URI. A session records whether TabletDisplay opened AVNC; normal cleanup then uses Android's documented `am force-stop com.gaurav.avnc` before removing the tunnel. The ownership journal records this close action for crash recovery, but the later force-stop runs only while the matching USB tunnel still exists. Force-stop closes the whole AVNC application, so sessions opened outside this flow are not force-stopped. A physically disconnected USB cable prevents immediate Android commands.

The reference [scrcpy-gui](https://github.com/kil0bit-kb/scrcpy-gui) is MIT licensed and uses Tauri, React and Rust. Its source tree separates React components, hooks and i18n; its Tauri tree contains capabilities and Rust source. Its UI manages device discovery and an external scrcpy process. We take inspiration from navigation and status presentation, but no code or assets. Its scrcpy transport direction is unsuitable here.

## Sources

- [Hyprland hyprctl output commands](https://wiki.hypr.land/configuring/core/advanced-configuration/using-hyprctl/)
- [Hyprland monitor rules](https://wiki.hypr.land/0.55.0/configuring/basics/monitors/)
- [WayVNC](https://github.com/any1/wayvnc)
- [Android ADB](https://developer.android.com/tools/adb)
- [AVNC `vnc://` support](https://github.com/gujjwal00/avnc)
- [AVNC maintainer's launch example](https://github.com/gujjwal00/avnc/discussions/191)

## Current limitations

The app can request AVNC to open a `vnc://127.0.0.1:PORT` URI after the USB tunnel exists; this path has not been validated on the tablet. Manual connection remains available. VNC localhost is reachable by local processes and Android apps. A user-supplied WayVNC TLS configuration can enable authentication; the app validates the file before launch but does not create certificates or store its password. Use only on a trusted computer and device until AVNC authentication compatibility is validated. AVNC connection and USB unplug recovery require hardware validation. Windows IddCx provides monitor arrival and departure APIs, but no driver or VNC implementation has been validated for this project.
