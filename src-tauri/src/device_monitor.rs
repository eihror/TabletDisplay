use tauri::{AppHandle, Emitter};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    time::{sleep, Duration},
};

pub fn start(handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let executable = crate::config::resolve("adb").unwrap_or_else(|| "adb".into());
            let child = Command::new(executable)
                .arg("track-devices")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true)
                .spawn();
            match child {
                Ok(mut child) => {
                    if let Some(stdout) = child.stdout.take() {
                        let mut lines = BufReader::new(stdout).lines();
                        while let Ok(Some(_)) = lines.next_line().await {
                            let _ = handle.emit("devices-changed", ());
                        }
                    }
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                }
                Err(error) => tracing::warn!("ADB device monitor unavailable: {error}"),
            }
            sleep(Duration::from_secs(3)).await;
        }
    });
}
