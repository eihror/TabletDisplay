# Roadmap

- [x] Foundation: Tauri, React, typed IPC, discovery and initial configuration UI.
- [x] Linux core: ADB listing, Hyprland output discovery, headless creation, configuration verification, WayVNC process and ADB reverse with rollback.
- [x] Hardware smoke tests: authorized Redmi Pad Pro; mirror and extend session setup and cleanup.
- [ ] AVNC visual connection, window movement, Wi-Fi-off test, USB unplug and touch input validation.
- [x] GUI additions: backend logs with filters and export, Android properties, presets, native resolution option, draggable logical layout, custom binary paths and documented AVNC URI launch.
- [x] Linux builds: release binary, AppImage, DEB and RPM generated locally; package installation remains unverified.
- [ ] Linux polish: tested reconnect behavior, dependency installer and verified AVNC authentication. ADB track-devices, basic per-device preferences, optional reconnection and an external WayVNC TLS config path are implemented but unvalidated on hardware.
- [ ] Validate crash recovery on hardware. Session ownership is now persisted and stale resources are recovered at startup; unit tests cover journal persistence and owner detection. A GUI reload with the backend still alive retains access to the cleanup command.
- [ ] Validate multi-monitor placement and legacy-session cleanup on hardware. Collision avoidance, effective-layout checks and GUI detection of an older unjournaled session are implemented with unit and interface tests.
- [ ] Validate automatic AVNC launch and close on the Redmi Pad Pro. The preference and backend lifecycle are implemented; a live AVNC URI connection, normal force-stop and unplugged-device behavior still need confirmation.
- [ ] Full UI: complete i18n, profiles management and remaining settings.
- [ ] Windows: validate VNC selection and signed IddCx driver before implementing providers. CI builds Windows installers but the Windows backend remains unavailable.
- [ ] Android client and advanced streaming.
