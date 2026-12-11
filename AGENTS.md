# Development rules

- Keep OS integration in Rust providers; the frontend only invokes typed Tauri commands.
- Never run a shell with user input. Pass validated arguments to child processes.
- Own and clean only resources created by this application. Do not kill global ADB or WayVNC processes.
- Verify the effective compositor state after monitor changes.
- Mark unsupported and untested capabilities explicitly. Windows support is planned, not implemented.
- Never change a real display or create a virtual one in automated tests.
- Keep AVNC instructions manual until a documented launch API is verified.
