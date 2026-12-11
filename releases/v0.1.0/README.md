# TabletDisplay 0.1.0 — Linux prerelease

This version prepares the desktop MVP for **Linux x86_64 with Hyprland**. It is a prerelease because the AVNC image and input path and package installation still need end-user hardware validation.

## Implemented

- ADB discovery of authorized devices and Hyprland monitor discovery.
- Mirror and extend modes, with a session-owned headless output for extension.
- Resolution, scale, refresh rate, and position configuration, including avoidance of existing outputs.
- WayVNC bound to localhost, an ADB reverse USB tunnel, and dynamic port selection when the preferred port is busy.
- Connect and disconnect controls, logs, per-device preferences, and optional automatic AVNC launch and close.
- A session resource journal for cleanup and attempted recovery after a backend restart.

## Files to attach to the GitHub Release

| Local file in `release-dist/v0.1.0/` | Intended distribution |
| --- | --- |
| `TabletDisplay_0.1.0_amd64.AppImage` | Arch Linux and other x86_64 distributions with Hyprland |
| `TabletDisplay_0.1.0_amd64.deb` | Debian/Ubuntu x86_64 with Hyprland |
| `TabletDisplay-0.1.0-1.x86_64.rpm` | Fedora/RHEL x86_64 with Hyprland |
| `SHA256SUMS` | Verification of all three packages |

The packages are **not** committed to Git. The AppImage exceeds GitHub's 100 MB per-file limit; publish all three installers as GitHub Release assets. `SHA256SUMS` is tracked in this directory and copied to `release-dist/v0.1.0/`. The local distribution directory is ignored by Git.

## Install and use

Follow the [main README](../../README.md). Before launching TabletDisplay, install `wayvnc`, `adb`, and your distribution's USB rules, and start a Hyprland session. On Arch:

```bash
sudo pacman -S wayvnc android-tools android-udev
```

Keep the three packages and `SHA256SUMS` in the same directory, then run `sha256sum -c SHA256SUMS` to verify the release files.

## Validation and limitations

The test record is in [docs/VALIDATION.md](../../docs/VALIDATION.md). Session creation and cleanup were tested on the development computer. Image display, AVNC input, Wi-Fi-off operation, automatic AVNC lifecycle, crash recovery, and package installation still lack full validation. Windows, true multitouch, pen input, audio, and custom video encoding are not implemented.

## Maintainer publication steps

1. With the `eihror` SSH key loaded in an agent, push `release/0.1.0` to `origin`.
2. Open a pull request from `release/0.1.0` into `main` and merge it.
3. Create a **prerelease** with tag `v0.1.0`, targeting the merged `main` commit.
4. Attach the four files from `release-dist/v0.1.0/` and use this file as the release notes.
5. Download the published assets and verify them with `sha256sum -c SHA256SUMS`.

The configured `origin` is `eihror:eihror/TabletDisplay.git`. Publication is performed by the maintainer.
