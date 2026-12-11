# TabletDisplay

Use an Android tablet as a mirrored or extended display on **Linux with Hyprland** over a USB cable. TabletDisplay manages a virtual output, runs WayVNC on `127.0.0.1`, and creates an `adb reverse` tunnel for [AVNC](https://github.com/gujjwal00/avnc) on the tablet. The normal workflow is controlled through the GUI. It does not require Wi-Fi, internet access, USB tethering, Sunshine, Moonlight, or scrcpy.

> **Status: Linux 0.1.0 prerelease.** Creating and cleaning up mirror and extend sessions have been tested on the development machine. AVNC image and input, automatic AVNC launch and close, package installation, and crash recovery still need full hardware validation. Windows does not have a functional backend yet.

## Requirements

- Linux x86_64 with an active **Hyprland/Wayland** session. Other compositors and X11 are not supported yet.
- `adb`, `wayvnc`, `hyprctl`, and USB rules appropriate for your device.
- An Android tablet with USB debugging enabled and authorized for the computer, plus a USB data cable.
- [AVNC](https://github.com/gujjwal00/avnc) installed on Android. There is no TabletDisplay Android app yet.

On Arch Linux:

```bash
sudo pacman -S wayvnc android-tools android-udev
adb devices -l
```

The tablet must appear with state `device`. If it shows `unauthorized`, accept the USB debugging prompt on Android. If it shows `no permissions`, check your udev rules and reconnect the cable. ADB TCP/IP is not needed.

## Install on Linux

The `0.1.0` packages are `TabletDisplay_0.1.0_amd64.AppImage`, `TabletDisplay_0.1.0_amd64.deb`, and `TabletDisplay-0.1.0-1.x86_64.rpm`. The maintainer prepares them locally in `release-dist/v0.1.0/` and attaches them to a GitHub Release. The release branch alone does not provide downloadable installers. Download the three packages and `SHA256SUMS` into one directory, then verify them:

```bash
sha256sum -c SHA256SUMS
```

### Arch Linux: AppImage

Install the system dependencies above first. In the directory containing the AppImage:

```bash
chmod +x TabletDisplay_0.1.0_amd64.AppImage
./TabletDisplay_0.1.0_amd64.AppImage
```

The AppImage contains the UI but does **not** replace WayVNC, ADB, Hyprland, USB rules, or the host's required Wayland components. There is no PKGBUILD yet.

### Debian/Ubuntu: DEB

Use this only on systems that already have Hyprland and the external dependencies available. This package has not been tested on these distributions.

```bash
sudo apt install ./TabletDisplay_0.1.0_amd64.deb
```

### Fedora: RPM

Hyprland, WayVNC, ADB, and USB rules must also be installed separately. This package has not been tested on Fedora.

```bash
sudo dnf install ./TabletDisplay-0.1.0-1.x86_64.rpm
```

Launch **TabletDisplay** from the application menu in your Hyprland session. The **Dependencies** page reports missing tools.

## First connection

1. Connect the tablet by USB, enable USB debugging, and authorize the computer on Android.
2. On **Devices**, confirm that the tablet is authorized. Select it explicitly if multiple devices are connected.
3. On **Display**, choose **Extend** or **Mirror**, a source monitor, resolution, scale, refresh rate, and position. The initial recommendation is 1920 × 1200, 125%, 60 Hz, to the right.
4. Click **Connect tablet** on Dashboard or Display. TabletDisplay selects a free local port, starts WayVNC, and creates the USB tunnel. Use the **port shown in the GUI**; it may differ from 5900.
5. **Open and close AVNC automatically** is enabled by default. If AVNC does not open, launch it manually and create a VNC connection to host `127.0.0.1` and the port shown in the GUI. Automatic launch has not been confirmed on every device.
6. To finish, click **End session** in the header or **Disconnect tablet** on Dashboard/Display. TabletDisplay stops only the WayVNC process, ADB tunnel, and virtual output owned by that session. If it opened AVNC, it attempts to close AVNC before removing the tunnel. This force-stops the entire AVNC package on the tablet.

**Connected** means that the server and tunnel are ready; it does not prove that AVNC has displayed an image. AVNC touch acts as a VNC pointer where supported. True multitouch, pen pressure, audio, and FPS/latency metrics are not implemented.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Tablet missing or `unauthorized` | Run `adb devices -l`; check the data cable, unlocked screen, and USB authorization. |
| `no permissions` | Check the distribution's USB rules and user permissions, then reconnect the device. |
| Missing dependency | Check **Dependencies**; on Arch, install `wayvnc android-tools android-udev` and log into Hyprland. |
| No image in AVNC | Check host `127.0.0.1`, the **current** port in the GUI, the active session, and **Logs**. |
| AVNC does not open automatically | Open it manually and connect to the host and port in the GUI; check **Logs**. |
| Overlapping monitor warning | End the session in the GUI, refresh the monitor list, and choose another position. |
| AppImage does not start | Check execute permission, x86_64 architecture, and Wayland libraries; run it in a terminal to see the error. |
| App closed but output remains | Restart TabletDisplay to attempt recovery. The GUI can also offer **End session** for a recoverable old session. |

TabletDisplay does not run `adb kill-server`, use global `pkill`, or bind WayVNC to `0.0.0.0`. If the cable is unplugged before disconnection, the AVNC close command cannot reach Android at that time.

## Build from source

Install Node.js 20+, pnpm 10+, Rust, and the [official Tauri 2 Linux prerequisites](https://v2.tauri.app/start/prerequisites/), as well as the runtime dependencies. From the project root:

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

Build the executable and all three Linux packages:

```bash
pnpm tauri build --bundles appimage,deb,rpm
```

Outputs appear under `src-tauri/target/release/` and `src-tauri/target/release/bundle/`. Run checks with:

```bash
pnpm build
pnpm lint
pnpm format:check
pnpm test
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Routine tests do not create real monitors. Rust hardware tests are ignored by default and should run only in a controlled development session. See the [validation record](docs/VALIDATION.md), [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md), and [release notes](releases/v0.1.0/README.md).

## Reference

The visual experience was inspired by [scrcpy-gui](https://github.com/kil0bit-kb/scrcpy-gui), which is MIT licensed. No code or assets were copied from that project. scrcpy is not used to stream the desktop to Android.
