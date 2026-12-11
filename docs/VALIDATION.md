# Validation record — 2026-12-01

## Environment

- Arch Linux, Hyprland 0.57.2, WayVNC 0.10.2, Android tools 37.0.0.p1.
- Authorized Xiaomi Redmi Pad Pro detected by `adb devices -l` over USB.
- Two outputs existed before testing: physical `eDP-1` and user-owned `HEADLESS-1`. Neither name is fixed in the app.

## Executed

- `pnpm build`, `pnpm lint`, `pnpm format:check`, `pnpm test`: passed.
- `cargo test`, `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`: passed.
- `pnpm tauri build --no-bundle`: passed, producing a Linux release binary.
- Ignored hardware integration test `hardware_mirror`: passed on port 5901.
- Ignored hardware integration test `hardware_extend`: passed on port 5902, including creation, mode verification and cleanup of an app-owned headless output.
- After the tests, Hyprland still listed only the original two outputs. ADB reverse listed only the pre-existing port 5900 mapping; 5901 and 5902 were absent.
- A mirror test starting with preferred port 5900 passed while an existing 5900 tunnel remained in place; the backend selected another available port.

The first mirror test found that another WayVNC process owned the default control socket. The provider now assigns a unique control socket per session, allowing coexistence without stopping the other process.

## Remaining validation

- Open AVNC manually and confirm the image in both modes.
- Move windows into the extended output, test touch as pointer and keyboard input.
- Turn off tablet Wi-Fi and confirm the session continues over USB.
- Disconnect USB during a GUI session and verify cleanup, then reconnect.
- Measure real FPS and latency before claiming performance targets.

The ignored hardware tests change compositor and ADB state. Run them only on a controlled development session, one at a time.

## Changes prepared on 2026-12-07

Added device properties, a bounded Rust log history, log export, optional reconnection, device presets, native resolution discovery, custom placement, custom binary paths, ADB device events, an external WayVNC TLS configuration path and AVNC URI launch. These additions were checked with local build, lint and unit tests. No new AVNC or USB hardware test was performed; the live validation record above remains unchanged.

The AVNC launch command now reports Android activity resolution errors even when `am start` returns a successful process status. Final local checks: `pnpm build`, `pnpm lint`, `pnpm test`, `pnpm format:check`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (9 passed, 2 ignored) and `pnpm tauri build --no-bundle` all passed. This confirms compilation and simulated checks only; it does not establish AVNC image, input, authentication or unplug behavior.

Linux packaging also completed locally: `pnpm tauri build --bundles deb,rpm` and `pnpm tauri build --bundles appimage` produced all three artifacts under `src-tauri/target/release/bundle/`. Package installation and startup from each package were not tested.

## Interface correction — 2026-12-11

The Display page now offers connect/disconnect controls and an active-session port indicator; an active session also shows a disconnect button in the header on every page. Dark and light native select controls have explicit appearance, background and text colors to prevent unreadable selections in WebKit. `pnpm build`, `pnpm lint`, `pnpm format:check` and two frontend tests passed, including disconnect from Display. `pnpm tauri build --no-bundle` passed and the AppImage, DEB and RPM were regenerated. The visual change has not yet been rechecked in the user's live Tauri window.

## Session state recovery — 2026-12-11

During a live GUI reload, the Dashboard temporarily displayed no device or session while the existing desktop process still owned a WayVNC child, an ADB reverse tunnel and a `TD-` headless output. The exact owned session was identified by the WayVNC child command line, local port and monitor name. Its ADB reverse mapping was removed, its WayVNC child was stopped, and the backend removed the virtual output after detecting the child exit. Verification showed only the physical `eDP-1` output and no ADB reverse mapping remained. The GUI now exposes **End session** while its snapshot is loading, so the backend cleanup command remains reachable if this state recurs. Three frontend tests pass, including the loading-state control. The later backend restart recovery implementation is described below.

## Crash recovery implementation — 2026-12-11

The Linux backend now persists resource ownership after each connection step and scans stale records before opening the application window. Recovery checks the original PID plus process start time, an exact WayVNC control socket argument, the selected device and ADB mapping, and the virtual output backend before cleanup. Incomplete cleanup retains the journal for retry. The automated tests use temporary journal files and do not start WayVNC, create outputs or touch USB. A forced-crash recovery test on hardware is still pending.

## Multi-monitor overlap — 2026-12-11

A new extended session used the same right-edge coordinate as an older app-created virtual monitor, producing a Hyprland overlap warning. The observed layout had `eDP-1` at `440×1440` with logical width 2048, an older `TD-` output starting at `2488×1440` with logical width 1536, and a new `TD-` output also starting at `2488×1440`. The corrected candidate is `4024×1440`. The backend now shifts relative placement past occupied logical rectangles, rejects overlapping custom coordinates and verifies the effective layout. The preview includes existing virtual outputs. The old session remained active during code changes; the newer journaled session was cleaned when the development backend restarted. A fresh extension session has not yet been run to validate the new coordinate on hardware.

The backend also detects a running pre-journal WayVNC session only when its process owner is gone, its control socket and `TD-` output names match the app pattern, and a matching headless output and USB reverse mapping exist. Such a session is labeled recoverable and can be disconnected from the GUI. Automatic startup cleanup remains limited to sessions with ownership journals.

After the implementation and checks, a read-only inspection found only the physical `eDP-1` output, no ADB reverse mappings and no WayVNC session. `cargo test` passed with 14 tests and 2 ignored hardware tests; frontend tests passed 4/4; Clippy, lint, formatting and `pnpm tauri build --no-bundle` passed. This confirms the session is currently cleared, but the collision-free layout still needs a new real connection to be verified.

## Automatic AVNC lifecycle — 2026-12-11

Added one per-device checkbox, enabled by default. The backend launches AVNC only after verifying the USB tunnel and records ownership. Normal disconnect and app exit call Android `am force-stop com.gaurav.avnc` before removing the tunnel. The journal records AVNC ownership for unexpected backend exits; a later force-stop is attempted only when the recorded USB tunnel still exists. Force-stop closes the entire AVNC package, so the command is restricted to sessions for which automatic launch succeeded. If USB is unplugged first, the command cannot reach Android at that moment. The frontend preference test and Rust tests pass; a real AVNC launch and close cycle has not yet been performed.

Final code checks: 15 Rust unit tests passed, 2 hardware tests ignored, 5 frontend tests passed, Clippy, ESLint, Prettier and `pnpm tauri build --no-bundle` passed. AppImage, DEB and RPM were regenerated with this setting.

## English release preparation — 2026-12-11

The public README, release notes, HTML document language, interface copy and frontend assertions were changed to English on `release/0.1.0`. `pnpm build`, `pnpm test` (5 passed), `pnpm lint`, `pnpm format:check` and `git diff --check` passed. `pnpm tauri build --bundles appimage,deb,rpm` completed, and the three newly generated packages passed `sha256sum -c SHA256SUMS`. Package installation and the AVNC image/input path were not tested in this pass.
