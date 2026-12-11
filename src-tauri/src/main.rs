mod config;
mod core;
mod device_monitor;
mod session_journal;

use core::{AppState, ConnectRequest, DeviceDetails, LogEntry, Snapshot};
use tauri::{Manager, RunEvent, State};

#[tauri::command]
async fn snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    state.snapshot().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn connect(request: ConnectRequest, state: State<'_, AppState>) -> Result<Snapshot, String> {
    state.connect(request).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn disconnect(state: State<'_, AppState>) -> Result<Snapshot, String> {
    state.disconnect().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn device_details(serial: String) -> Result<DeviceDetails, String> {
    core::device_details(serial)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_avnc(serial: String, port: u16, state: State<'_, AppState>) -> Result<(), String> {
    state
        .open_avnc(serial, port)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_logs(state: State<'_, AppState>) -> Result<Vec<LogEntry>, String> {
    Ok(state.logs().await)
}

#[tauri::command]
async fn clear_logs(state: State<'_, AppState>) -> Result<(), String> {
    state.clear_logs().await;
    Ok(())
}

#[tauri::command]
fn get_binary_paths() -> std::collections::HashMap<String, String> {
    config::get_custom_paths()
}

#[tauri::command]
fn set_binary_path(
    name: String,
    path: String,
) -> Result<std::collections::HashMap<String, String>, String> {
    config::set_custom_path(name, path)
}

fn main() {
    tracing_subscriber::fmt::init();
    let app = tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            tauri::async_runtime::block_on(core::recover_stale_sessions());
            device_monitor::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            connect,
            disconnect,
            device_details,
            open_avnc,
            get_logs,
            clear_logs,
            get_binary_paths,
            set_binary_path
        ])
        .build(tauri::generate_context!())
        .expect("failed to build TabletDisplay");
    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            let handle = handle.clone();
            let _ = std::thread::spawn(move || {
                tauri::async_runtime::block_on(async {
                    let _ = handle.state::<AppState>().disconnect().await;
                });
            })
            .join();
        }
    });
}
