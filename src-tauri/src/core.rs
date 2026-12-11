use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fmt,
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    process::{Child, Command},
    sync::{mpsc, Mutex},
    time::{sleep, timeout},
};

#[derive(Debug)]
pub struct Error(pub String);
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
type Result<T> = std::result::Result<T, Error>;
fn err(s: impl Into<String>) -> Error {
    Error(s.into())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
    pub product: Option<String>,
    pub transport: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: f64,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub transform: i32,
    pub virtual_output: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub name: String,
    pub available: bool,
    pub path: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDetails {
    pub serial: String,
    pub manufacturer: String,
    pub model: String,
    pub android_version: String,
    pub physical_width: Option<u32>,
    pub physical_height: Option<u32>,
    pub density_dpi: Option<u32>,
    pub avnc_installed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub timestamp_ms: u128,
    pub level: String,
    pub message: String,
}

impl LogEntry {
    fn new(level: &str, message: impl Into<String>) -> Self {
        Self {
            timestamp_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis())
                .unwrap_or_default(),
            level: level.to_owned(),
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub supports_mirroring: bool,
    pub supports_extended_display: bool,
    pub supports_touch: bool,
    pub supports_audio: bool,
    pub supports_hardware_encoding: bool,
    pub supports_custom_resolution: bool,
    pub supports_refresh_rate_configuration: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub platform: String,
    pub devices: Vec<Device>,
    pub monitors: Vec<Monitor>,
    pub dependencies: Vec<Dependency>,
    pub capabilities: Capabilities,
    pub phase: String,
    pub error: Option<String>,
    pub active_output: Option<String>,
    pub port: Option<u16>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub serial: String,
    pub mode: String,
    pub source_output: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub scale: f64,
    pub placement: String,
    #[serde(default)]
    pub custom_x: Option<i32>,
    #[serde(default)]
    pub custom_y: Option<i32>,
    #[serde(default)]
    pub auth_config_path: Option<String>,
    #[serde(default)]
    pub auto_manage_avnc: bool,
    pub port: u16,
}

pub trait DeviceProvider {
    fn parse(&self, output: &str) -> Vec<Device>;
}
pub trait DisplayProvider {
    fn parse(&self, output: &str) -> Result<Vec<Monitor>>;
}
pub trait VirtualDisplayProvider {
    fn placement(
        &self,
        source: &Monitor,
        width: u32,
        height: u32,
        scale: f64,
        side: &str,
    ) -> Result<(i32, i32)>;
}
pub trait CaptureProvider {
    fn supported(&self) -> bool;
}
pub trait StreamingProvider {
    fn executable(&self) -> &'static str;
}
pub trait TransportProvider {
    fn name(&self) -> &'static str;
}
pub trait DependencyProvider {
    fn required(&self) -> &'static [&'static str];
}
pub trait InputProvider {
    fn pointer(&self) -> bool;
}

struct Adb;
impl DeviceProvider for Adb {
    fn parse(&self, output: &str) -> Vec<Device> {
        output
            .lines()
            .filter_map(|line| {
                let mut columns = line.split_whitespace();
                let serial = columns.next()?;
                if serial == "List" || serial.starts_with('*') || serial.starts_with("adb:") {
                    return None;
                }
                let state = columns.next()?;
                if !matches!(state, "device" | "unauthorized" | "offline" | "no") {
                    return None;
                }
                let props: Vec<_> = columns.collect();
                let get = |key: &str| {
                    props
                        .iter()
                        .find_map(|p| p.strip_prefix(key).map(str::to_owned))
                };
                Some(Device {
                    serial: serial.to_owned(),
                    state: if state == "no" {
                        "no permissions".into()
                    } else {
                        state.into()
                    },
                    model: get("model:"),
                    product: get("product:"),
                    transport: if serial.contains(':') {
                        "tcp".into()
                    } else {
                        "usb".into()
                    },
                })
            })
            .collect()
    }
}
impl TransportProvider for Adb {
    fn name(&self) -> &'static str {
        "adb reverse"
    }
}

struct Hyprland;
impl DisplayProvider for Hyprland {
    fn parse(&self, output: &str) -> Result<Vec<Monitor>> {
        let value: serde_json::Value =
            serde_json::from_str(output).map_err(|e| err(format!("Invalid hyprctl JSON: {e}")))?;
        let array = value
            .as_array()
            .ok_or_else(|| err("Expected monitor array"))?;
        array
            .iter()
            .map(|v| {
                let string = |k: &str| {
                    v.get(k)
                        .and_then(|x| x.as_str())
                        .unwrap_or_default()
                        .to_owned()
                };
                let int = |k: &str| v.get(k).and_then(|x| x.as_i64()).unwrap_or_default();
                let float = |k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or_default();
                let name = string("name");
                if name.is_empty() {
                    return Err(err("Monitor missing name"));
                }
                let backend = v
                    .pointer("/hardwareDetails/backend")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default();
                Ok(Monitor {
                    id: int("id"),
                    name: name.clone(),
                    description: string("description"),
                    width: int("width") as u32,
                    height: int("height") as u32,
                    refresh_rate: float("refreshRate"),
                    x: int("x") as i32,
                    y: int("y") as i32,
                    scale: float("scale"),
                    transform: int("transform") as i32,
                    virtual_output: backend.eq_ignore_ascii_case("headless")
                        || name.starts_with("HEADLESS-"),
                })
            })
            .collect()
    }
}
impl VirtualDisplayProvider for Hyprland {
    fn placement(
        &self,
        source: &Monitor,
        width: u32,
        height: u32,
        scale: f64,
        side: &str,
    ) -> Result<(i32, i32)> {
        if source.scale <= 0.0 || scale <= 0.0 {
            return Err(err("Invalid scale"));
        }
        let rotated = matches!(source.transform, 1 | 3 | 5 | 7);
        let (sw, sh) = if rotated {
            (source.height, source.width)
        } else {
            (source.width, source.height)
        };
        let (sw, sh) = (
            (sw as f64 / source.scale).ceil() as i32,
            (sh as f64 / source.scale).ceil() as i32,
        );
        let (tw, th) = (
            (width as f64 / scale).ceil() as i32,
            (height as f64 / scale).ceil() as i32,
        );
        match side {
            "right" => Ok((source.x + sw, source.y)),
            "left" => Ok((source.x - tw, source.y)),
            "above" => Ok((source.x, source.y - th)),
            "below" => Ok((source.x, source.y + sh)),
            _ => Err(err("Invalid placement")),
        }
    }
}

#[derive(Clone, Copy)]
struct LogicalRect {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

impl LogicalRect {
    fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }
}

fn logical_size(width: u32, height: u32, scale: f64, transform: i32) -> Result<(i64, i64)> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(err("Invalid monitor scale"));
    }
    let (width, height) = if matches!(transform, 1 | 3 | 5 | 7) {
        (height, width)
    } else {
        (width, height)
    };
    Ok((
        (width as f64 / scale).ceil() as i64,
        (height as f64 / scale).ceil() as i64,
    ))
}

fn monitor_rect(monitor: &Monitor) -> Result<LogicalRect> {
    let (width, height) = logical_size(
        monitor.width,
        monitor.height,
        monitor.scale,
        monitor.transform,
    )?;
    Ok(LogicalRect {
        x: monitor.x as i64,
        y: monitor.y as i64,
        width,
        height,
    })
}

fn tablet_rect(x: i64, y: i64, width: u32, height: u32, scale: f64) -> Result<LogicalRect> {
    let (width, height) = logical_size(width, height, scale, 0)?;
    Ok(LogicalRect {
        x,
        y,
        width,
        height,
    })
}

fn free_position(
    monitors: &[Monitor],
    width: u32,
    height: u32,
    scale: f64,
    side: &str,
    initial: (i32, i32),
) -> Result<(i32, i32)> {
    let occupied: Vec<_> = monitors.iter().map(monitor_rect).collect::<Result<_>>()?;
    let mut candidate = tablet_rect(initial.0 as i64, initial.1 as i64, width, height, scale)?;
    for _ in 0..=occupied.len() {
        let Some(conflict) = occupied.iter().find(|rect| candidate.overlaps(**rect)) else {
            return Ok((
                i32::try_from(candidate.x).map_err(|_| err("Display position is out of range"))?,
                i32::try_from(candidate.y).map_err(|_| err("Display position is out of range"))?,
            ));
        };
        match side {
            "right" => candidate.x = conflict.x + conflict.width,
            "left" => candidate.x = conflict.x - candidate.width,
            "above" => candidate.y = conflict.y - candidate.height,
            "below" => candidate.y = conflict.y + conflict.height,
            _ => return Err(err("Custom display position overlaps an existing monitor")),
        }
    }
    Err(err("No free display position found"))
}
impl CaptureProvider for Hyprland {
    fn supported(&self) -> bool {
        true
    }
}
struct WayVnc;
impl StreamingProvider for WayVnc {
    fn executable(&self) -> &'static str {
        "wayvnc"
    }
}
impl InputProvider for WayVnc {
    fn pointer(&self) -> bool {
        true
    }
}
struct LinuxDependencies;
impl DependencyProvider for LinuxDependencies {
    fn required(&self) -> &'static [&'static str] {
        &["adb", "hyprctl", "wayvnc"]
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c))
}
fn validate(req: &ConnectRequest) -> Result<()> {
    if !valid_name(&req.serial) || !valid_name(&req.source_output) {
        return Err(err("Invalid device serial or output name"));
    }
    if !matches!(req.mode.as_str(), "mirror" | "extend")
        || !matches!(
            req.placement.as_str(),
            "left" | "right" | "above" | "below" | "custom"
        )
    {
        return Err(err("Invalid display mode or placement"));
    }
    if !(320..=7680).contains(&req.width)
        || !(240..=4320).contains(&req.height)
        || !matches!(req.refresh_rate, 30 | 60 | 90 | 120)
        || ![1.0, 1.25, 1.5, 1.75, 2.0].contains(&req.scale)
        || req.port < 1024
    {
        return Err(err("Invalid resolution, scale, refresh rate or port"));
    }
    if req.placement == "custom"
        && (!matches!(req.custom_x, Some(-32768..=32767))
            || !matches!(req.custom_y, Some(-32768..=32767)))
    {
        return Err(err("Invalid custom position"));
    }
    Ok(())
}

fn uses_lua_config(version: &str) -> Result<bool> {
    let release = version
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| err("Cannot identify Hyprland version"))?;
    let mut parts = release.split('.');
    let major: u32 = parts
        .next()
        .unwrap_or_default()
        .parse()
        .map_err(|_| err("Invalid Hyprland version"))?;
    let minor: u32 = parts
        .next()
        .unwrap_or_default()
        .parse()
        .map_err(|_| err("Invalid Hyprland version"))?;
    Ok(major > 0 || minor >= 55)
}

fn validate_auth_config(path: &str) -> Result<String> {
    let file =
        std::fs::canonicalize(path).map_err(|e| err(format!("VNC authentication config: {e}")))?;
    if !file.is_file() {
        return Err(err("VNC authentication config is not a file"));
    }
    let content = std::fs::read_to_string(&file)
        .map_err(|e| err(format!("Cannot read VNC authentication config: {e}")))?;
    validate_auth_content(&content)?;
    Ok(file.to_string_lossy().into_owned())
}

fn validate_auth_content(content: &str) -> Result<()> {
    let settings: std::collections::HashMap<_, _> = content
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') {
                return None;
            }
            line.split_once('=')
                .map(|(key, value)| (key.trim(), value.trim()))
        })
        .collect();
    if settings.get("enable_auth") != Some(&"true")
        || settings
            .get("password")
            .is_none_or(|value| value.is_empty())
    {
        return Err(err(
            "WayVNC config must enable authentication and provide a password",
        ));
    }
    if settings
        .get("private_key_file")
        .is_none_or(|value| value.is_empty())
        || settings
            .get("certificate_file")
            .is_none_or(|value| value.is_empty())
    {
        return Err(err(
            "WayVNC TLS key and certificate are required for AVNC authentication",
        ));
    }
    if settings
        .get("address")
        .is_some_and(|value| !matches!(*value, "127.0.0.1" | "localhost"))
    {
        return Err(err("VNC config address must be localhost"));
    }
    Ok(())
}

async fn run(program: &str, args: &[&str]) -> Result<String> {
    let command_path = crate::config::resolve(program).unwrap_or_else(|| program.to_owned());
    let output = timeout(
        Duration::from_secs(8),
        Command::new(command_path)
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| err(format!("{program} timed out")))?
    .map_err(|e| err(format!("{program}: {e}")))?;
    if !output.status.success() {
        return Err(err(format!(
            "{program}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
async fn monitors() -> Result<Vec<Monitor>> {
    Hyprland.parse(&run("hyprctl", &["-j", "monitors", "all"]).await?)
}
async fn devices() -> Result<Vec<Device>> {
    Ok(Adb.parse(&run("adb", &["devices", "-l"]).await?))
}

fn parse_android_dimension(output: &str, label: &str) -> Option<u32> {
    output
        .lines()
        .find_map(|line| line.trim().strip_prefix(label))?
        .trim()
        .parse()
        .ok()
}

fn parse_android_size(output: &str) -> (Option<u32>, Option<u32>) {
    let physical = output
        .lines()
        .find_map(|line| line.trim().strip_prefix("Physical size:"));
    let Some((width, height)) = physical.and_then(|size| size.trim().split_once('x')) else {
        return (None, None);
    };
    (width.trim().parse().ok(), height.trim().parse().ok())
}

fn parse_wayvnc_client_count(output: &str) -> Option<usize> {
    let value: serde_json::Value = serde_json::from_str(output).ok()?;
    value
        .as_array()
        .or_else(|| {
            value
                .pointer("/data/clients")
                .and_then(|clients| clients.as_array())
        })
        .or_else(|| value.get("data").and_then(|data| data.as_array()))
        .or_else(|| value.get("clients").and_then(|clients| clients.as_array()))
        .map(Vec::len)
}

pub async fn device_details(serial: String) -> Result<DeviceDetails> {
    if !valid_name(&serial) {
        return Err(err("Invalid device serial"));
    }
    if !devices().await?.iter().any(|device| {
        device.serial == serial && device.state == "device" && device.transport == "usb"
    }) {
        return Err(err("Selected USB device is missing or unauthorized"));
    }
    let manufacturer = run(
        "adb",
        &["-s", &serial, "shell", "getprop", "ro.product.manufacturer"],
    )
    .await?;
    let model = run(
        "adb",
        &["-s", &serial, "shell", "getprop", "ro.product.model"],
    )
    .await?;
    let android_version = run(
        "adb",
        &[
            "-s",
            &serial,
            "shell",
            "getprop",
            "ro.build.version.release",
        ],
    )
    .await?;
    let size = run("adb", &["-s", &serial, "shell", "wm", "size"]).await?;
    let density = run("adb", &["-s", &serial, "shell", "wm", "density"]).await?;
    let avnc_installed = run(
        "adb",
        &["-s", &serial, "shell", "pm", "path", "com.gaurav.avnc"],
    )
    .await
    .map(|output| output.contains("package:"))
    .unwrap_or(false);
    let (physical_width, physical_height) = parse_android_size(&size);
    Ok(DeviceDetails {
        serial,
        manufacturer: manufacturer.trim().to_owned(),
        model: model.trim().to_owned(),
        android_version: android_version.trim().to_owned(),
        physical_width,
        physical_height,
        density_dpi: parse_android_dimension(&density, "Physical density:"),
        avnc_installed,
    })
}
fn executable(name: &str) -> Option<String> {
    crate::config::resolve(name)
}

struct Session {
    serial: String,
    port: u16,
    output: Option<String>,
    child: Option<Child>,
    control_socket: Option<PathBuf>,
    reverse: bool,
    close_avnc: bool,
    journal: Option<crate::session_journal::Journal>,
}
impl Session {
    fn save_journal(&mut self) -> Result<()> {
        if let Some(journal) = self.journal.as_mut() {
            journal.resources.port = self.port;
            journal.resources.output.clone_from(&self.output);
            journal.resources.wayvnc_pid = self.child.as_ref().and_then(Child::id);
            journal
                .resources
                .control_socket
                .clone_from(&self.control_socket);
            journal.resources.reverse = self.reverse;
            journal.resources.close_avnc = self.close_avnc;
            journal
                .save()
                .map_err(|error| err(format!("Cannot record session resources: {error}")))?;
        }
        Ok(())
    }

    async fn cleanup(&mut self) {
        let mut cleaned = true;
        if self.close_avnc {
            if let Err(error) = close_avnc(&self.serial).await {
                tracing::warn!("AVNC cleanup: {error}");
                cleaned = false;
            }
            self.close_avnc = false;
        }
        if self.reverse {
            let target = format!("tcp:{}", self.port);
            if let Err(e) = run("adb", &["-s", &self.serial, "reverse", "--remove", &target]).await
            {
                tracing::warn!("reverse cleanup: {e}");
                cleaned = false;
            }
            self.reverse = false;
        }
        if let Some(mut child) = self.child.take() {
            match child.try_wait() {
                Ok(None) => {
                    if let Err(error) = child.kill().await {
                        tracing::warn!("WayVNC cleanup: {error}");
                        cleaned = false;
                    }
                }
                Ok(Some(_)) => {}
                Err(error) => {
                    tracing::warn!("WayVNC status during cleanup: {error}");
                    cleaned = false;
                }
            }
            if timeout(Duration::from_secs(3), child.wait()).await.is_err() {
                tracing::warn!("WayVNC did not exit during cleanup");
                cleaned = false;
            }
        }
        if let Some(socket) = self.control_socket.take() {
            if let Err(error) = std::fs::remove_file(socket) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!("WayVNC socket cleanup: {error}");
                    cleaned = false;
                }
            }
        }
        if let Some(output) = self.output.take() {
            if let Err(e) = run("hyprctl", &["output", "remove", &output]).await {
                tracing::warn!("monitor cleanup: {e}");
                cleaned = false;
            }
        }
        if cleaned {
            if let Some(journal) = self.journal.take() {
                if let Err(error) = journal.remove() {
                    tracing::warn!("session journal cleanup: {error}");
                }
            }
        }
    }
}

pub async fn recover_stale_sessions() {
    if std::env::consts::OS != "linux" {
        return;
    }
    let journals = match crate::session_journal::stale_journals() {
        Ok(journals) => journals,
        Err(error) => {
            tracing::warn!("Cannot inspect session journals: {error}");
            return;
        }
    };
    for journal in journals {
        let owned = &journal.resources;
        if !valid_name(&owned.serial)
            || owned.port < 1024
            || owned
                .output
                .as_ref()
                .is_some_and(|name| !name.starts_with("TD-") || !valid_name(name))
        {
            tracing::warn!(
                "Ignoring invalid session journal: {}",
                journal.path.display()
            );
            continue;
        }
        let mut clean = true;
        if owned.close_avnc {
            let target = format!("tcp:{}", owned.port);
            match devices().await {
                Ok(connected)
                    if connected.iter().any(|device| {
                        device.serial == owned.serial
                            && device.state == "device"
                            && device.transport == "usb"
                    }) =>
                {
                    match run("adb", &["-s", &owned.serial, "reverse", "--list"]).await {
                        Ok(list)
                            if list.lines().any(|line| {
                                let parts: Vec<_> = line.split_whitespace().collect();
                                parts.len() >= 3 && parts[1] == target && parts[2] == target
                            }) =>
                        {
                            if let Err(error) = close_avnc(&owned.serial).await {
                                tracing::warn!("Cannot close AVNC from stale session: {error}");
                                clean = false;
                            }
                        }
                        Ok(_) => tracing::warn!("Skipping AVNC close: owned USB tunnel is gone"),
                        Err(error) => {
                            tracing::warn!(
                                "Cannot inspect USB tunnel before AVNC cleanup: {error}"
                            );
                            clean = false;
                        }
                    }
                }
                Ok(_) => {
                    tracing::warn!(
                        "Skipping AVNC close: USB device {} is unavailable",
                        owned.serial
                    );
                }
                Err(error) => {
                    tracing::warn!("Cannot inspect device before AVNC cleanup: {error}");
                    clean = false;
                }
            }
        }
        if let Some(socket) = owned.control_socket.as_ref() {
            let valid_socket = socket.parent() == Some(std::env::temp_dir().as_path())
                && socket
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.starts_with("tablet-display-") && name.ends_with(".sock")
                    });
            if !valid_socket {
                tracing::warn!(
                    "Ignoring unsafe control socket in {}",
                    journal.path.display()
                );
                continue;
            }
            if let Some(pid) = crate::session_journal::find_wayvnc_process(socket) {
                if let Err(error) = run("kill", &["-TERM", &pid.to_string()]).await {
                    tracing::warn!("Cannot stop stale WayVNC process {pid}: {error}");
                    clean = false;
                } else {
                    for _ in 0..20 {
                        if !crate::session_journal::matches_wayvnc_process(pid, socket) {
                            break;
                        }
                        sleep(Duration::from_millis(100)).await;
                    }
                    if crate::session_journal::matches_wayvnc_process(pid, socket) {
                        tracing::warn!("Stale WayVNC process {pid} did not exit");
                        clean = false;
                    }
                }
            }
            if clean {
                if let Err(error) = std::fs::remove_file(socket) {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        tracing::warn!("Cannot remove stale WayVNC socket: {error}");
                        clean = false;
                    }
                }
            }
        }
        if owned.reverse {
            match devices().await {
                Ok(connected)
                    if connected.iter().any(|device| {
                        device.serial == owned.serial && device.state == "device"
                    }) =>
                {
                    let target = format!("tcp:{}", owned.port);
                    match run("adb", &["-s", &owned.serial, "reverse", "--list"]).await {
                        Ok(list)
                            if list.lines().any(|line| {
                                let parts: Vec<_> = line.split_whitespace().collect();
                                parts.len() >= 3 && parts[1] == target && parts[2] == target
                            }) =>
                        {
                            if let Err(error) = run(
                                "adb",
                                &["-s", &owned.serial, "reverse", "--remove", &target],
                            )
                            .await
                            {
                                tracing::warn!("Cannot remove stale USB tunnel: {error}");
                                clean = false;
                            }
                        }
                        Ok(_) => {}
                        Err(error) => {
                            tracing::warn!("Cannot inspect stale USB tunnel: {error}");
                            clean = false;
                        }
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!("Cannot inspect stale USB device: {error}");
                    clean = false;
                }
            }
        }
        if let Some(output) = owned.output.as_deref() {
            match monitors().await {
                Ok(available) => {
                    if let Some(monitor) = available.iter().find(|monitor| monitor.name == output) {
                        if monitor.virtual_output {
                            if let Err(error) = run("hyprctl", &["output", "remove", output]).await
                            {
                                tracing::warn!("Cannot remove stale virtual output: {error}");
                                clean = false;
                            }
                        } else {
                            tracing::warn!("Refusing to remove nonvirtual output {output}");
                            clean = false;
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!("Cannot inspect stale outputs: {error}");
                    clean = false;
                }
            }
        }
        if clean {
            if let Err(error) = journal.remove() {
                tracing::warn!("Cannot remove recovered journal: {error}");
            } else {
                tracing::info!(
                    "Recovered stale TabletDisplay session on port {}",
                    owned.port
                );
            }
        }
    }
}

async fn find_legacy_session(
    connected: &[Device],
    available: &[Monitor],
) -> Option<(crate::session_journal::LegacySession, String)> {
    for legacy in crate::session_journal::legacy_sessions() {
        if !available
            .iter()
            .any(|monitor| monitor.name == legacy.output && monitor.virtual_output)
        {
            continue;
        }
        let target = format!("tcp:{}", legacy.port);
        for device in connected
            .iter()
            .filter(|device| device.state == "device" && device.transport == "usb")
        {
            let Ok(list) = run("adb", &["-s", &device.serial, "reverse", "--list"]).await else {
                continue;
            };
            if list.lines().any(|line| {
                let parts: Vec<_> = line.split_whitespace().collect();
                parts.len() >= 3 && parts[1] == target && parts[2] == target
            }) {
                return Some((legacy, device.serial.clone()));
            }
        }
    }
    None
}

async fn cleanup_legacy_session(
    legacy: &crate::session_journal::LegacySession,
    serial: &str,
) -> Result<()> {
    tracing::info!(
        "Cleaning legacy session from exited process {}",
        legacy.owner_pid
    );
    let mut journal = crate::session_journal::Journal::create(serial.to_owned(), legacy.port)
        .map_err(|error| err(format!("Cannot record legacy session: {error}")))?;
    journal.resources.output = Some(legacy.output.clone());
    journal.resources.wayvnc_pid = Some(legacy.wayvnc_pid);
    journal.resources.control_socket = Some(legacy.socket.clone());
    journal.resources.reverse = true;
    journal
        .save()
        .map_err(|error| err(format!("Cannot record legacy session resources: {error}")))?;

    let mut errors = Vec::new();
    let target = format!("tcp:{}", legacy.port);
    match run("adb", &["-s", serial, "reverse", "--list"]).await {
        Ok(list)
            if list.lines().any(|line| {
                let parts: Vec<_> = line.split_whitespace().collect();
                parts.len() >= 3 && parts[1] == target && parts[2] == target
            }) =>
        {
            if let Err(error) = run("adb", &["-s", serial, "reverse", "--remove", &target]).await {
                errors.push(error.to_string());
            }
        }
        Ok(_) => {}
        Err(error) => errors.push(error.to_string()),
    }
    if crate::session_journal::matches_wayvnc_process(legacy.wayvnc_pid, &legacy.socket) {
        if let Err(error) = run("kill", &["-TERM", &legacy.wayvnc_pid.to_string()]).await {
            errors.push(error.to_string());
        }
        for _ in 0..20 {
            if !crate::session_journal::matches_wayvnc_process(legacy.wayvnc_pid, &legacy.socket) {
                break;
            }
            sleep(Duration::from_millis(100)).await;
        }
        if crate::session_journal::matches_wayvnc_process(legacy.wayvnc_pid, &legacy.socket) {
            errors.push("Legacy WayVNC did not exit".into());
        }
    }
    if let Err(error) = std::fs::remove_file(&legacy.socket) {
        if error.kind() != std::io::ErrorKind::NotFound {
            errors.push(error.to_string());
        }
    }
    match monitors().await {
        Ok(available) => {
            if let Some(monitor) = available
                .iter()
                .find(|monitor| monitor.name == legacy.output)
            {
                if monitor.virtual_output {
                    if let Err(error) = run("hyprctl", &["output", "remove", &legacy.output]).await
                    {
                        errors.push(error.to_string());
                    }
                } else {
                    errors.push("Refusing to remove a physical output".into());
                }
            }
        }
        Err(error) => errors.push(error.to_string()),
    }
    if errors.is_empty() {
        journal.remove().map_err(|error| err(error.to_string()))?;
        Ok(())
    } else {
        Err(err(errors.join("; ")))
    }
}
struct Inner {
    phase: String,
    error: Option<String>,
    session: Option<Session>,
    logs: VecDeque<LogEntry>,
    log_rx: mpsc::UnboundedReceiver<LogEntry>,
}
pub struct SessionManager {
    inner: Mutex<Inner>,
    log_tx: mpsc::UnboundedSender<LogEntry>,
}
pub type AppState = SessionManager;
impl Default for SessionManager {
    fn default() -> Self {
        let (log_tx, log_rx) = mpsc::unbounded_channel();
        Self {
            inner: Mutex::new(Inner {
                phase: "Idle".into(),
                error: None,
                session: None,
                logs: VecDeque::new(),
                log_rx,
            }),
            log_tx,
        }
    }
}

impl Inner {
    fn drain_logs(&mut self) {
        while let Ok(entry) = self.log_rx.try_recv() {
            self.logs.push_back(entry);
            while self.logs.len() > 500 {
                self.logs.pop_front();
            }
        }
    }
}

impl SessionManager {
    pub async fn open_avnc(&self, serial: String, port: u16) -> Result<()> {
        let inner = self.inner.lock().await;
        if !valid_name(&serial)
            || !inner
                .session
                .as_ref()
                .is_some_and(|session| session.serial == serial && session.port == port)
        {
            return Err(err("No matching active USB session"));
        }
        drop(inner);
        launch_avnc(&serial, port).await?;
        let _ = self.log_tx.send(LogEntry::new(
            "INFO",
            "Requested AVNC to open the USB session",
        ));
        Ok(())
    }

    pub async fn logs(&self) -> Vec<LogEntry> {
        let mut inner = self.inner.lock().await;
        inner.drain_logs();
        inner.logs.iter().cloned().collect()
    }
    pub async fn clear_logs(&self) {
        let mut inner = self.inner.lock().await;
        inner.drain_logs();
        inner.logs.clear();
    }

    pub async fn snapshot(&self) -> Result<Snapshot> {
        let mut inner = self.inner.lock().await;
        if let Some(s) = inner.session.as_mut() {
            if s.child
                .as_mut()
                .and_then(|c| c.try_wait().ok())
                .flatten()
                .is_some()
            {
                inner.phase = "Error".into();
                inner.error = Some("WayVNC exited unexpectedly".into());
                let _ = self
                    .log_tx
                    .send(LogEntry::new("ERROR", "WayVNC exited unexpectedly"));
                if let Some(mut owned) = inner.session.take() {
                    owned.cleanup().await;
                }
            }
        }
        if let Some(socket) = inner
            .session
            .as_ref()
            .and_then(|session| session.control_socket.as_ref())
        {
            let path = socket.to_string_lossy().to_string();
            if let Ok(output) = run("wayvncctl", &["-S", &path, "-j", "client-list"]).await {
                if let Some(count) = parse_wayvnc_client_count(&output) {
                    let next = if count > 0 {
                        "Connected"
                    } else {
                        "WaitingForClient"
                    };
                    if inner.phase != next {
                        inner.phase = next.into();
                        let _ = self.log_tx.send(LogEntry::new(
                            "INFO",
                            if count > 0 {
                                "VNC client connected"
                            } else {
                                "VNC client disconnected"
                            },
                        ));
                    }
                }
            }
        }
        let dep = LinuxDependencies
            .required()
            .iter()
            .map(|name| Dependency {
                name: (*name).into(),
                path: executable(name),
                available: executable(name).is_some(),
            })
            .collect();
        let platform = std::env::consts::OS.to_owned();
        let capabilities = Capabilities {
            supports_mirroring: platform == "linux" && Hyprland.supported(),
            supports_extended_display: platform == "linux" && Hyprland.supported(),
            supports_touch: false,
            supports_audio: false,
            supports_hardware_encoding: false,
            supports_custom_resolution: platform == "linux",
            supports_refresh_rate_configuration: platform == "linux",
        };
        let d = if platform == "linux" && executable("adb").is_some() {
            devices().await.unwrap_or_default()
        } else {
            vec![]
        };
        if let Some(s) = inner.session.as_ref() {
            if !d
                .iter()
                .any(|device| device.serial == s.serial && device.state == "device")
            {
                inner.phase = "Error".into();
                inner.error = Some("USB device disconnected".into());
                let _ = self.log_tx.send(LogEntry::new(
                    "WARN",
                    "USB device disconnected; cleaning session resources",
                ));
                if let Some(mut owned) = inner.session.take() {
                    owned.cleanup().await;
                }
            }
        }
        let m = if platform == "linux" && executable("hyprctl").is_some() {
            monitors().await.unwrap_or_default()
        } else {
            vec![]
        };
        let legacy = if inner.session.is_none() {
            find_legacy_session(&d, &m).await
        } else {
            None
        };
        let active = inner
            .session
            .as_ref()
            .and_then(|s| s.output.clone())
            .or_else(|| legacy.as_ref().map(|(session, _)| session.output.clone()));
        let port = inner
            .session
            .as_ref()
            .map(|s| s.port)
            .or_else(|| legacy.as_ref().map(|(session, _)| session.port));
        Ok(Snapshot {
            platform,
            devices: d,
            monitors: m,
            dependencies: dep,
            capabilities,
            phase: if legacy.is_some() {
                "RecoverableSession".into()
            } else {
                inner.phase.clone()
            },
            error: inner.error.clone(),
            active_output: active,
            port,
        })
    }
    pub async fn connect(&self, req: ConnectRequest) -> Result<Snapshot> {
        validate(&req)?;
        let auth_config = req
            .auth_config_path
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(validate_auth_config)
            .transpose()?;
        if std::env::consts::OS != "linux" {
            return Err(err("Windows backend is not implemented"));
        }
        let mut inner = self.inner.lock().await;
        if inner.session.is_some() {
            return Err(err("A session is already active"));
        }
        inner.phase = "CheckingDependencies".into();
        inner.error = None;
        let _ = self.log_tx.send(LogEntry::new(
            "INFO",
            format!("Preparing {} session", req.mode),
        ));
        let mut session = Session {
            serial: req.serial.clone(),
            port: req.port,
            output: None,
            child: None,
            control_socket: None,
            reverse: false,
            close_avnc: false,
            journal: None,
        };
        let outcome = async {
            for name in LinuxDependencies.required() { if executable(name).is_none() { return Err(err(format!("Missing dependency: {name}"))); } }
            let found = devices().await?;
            if !found.iter().any(|d| d.serial == req.serial && d.state == "device" && d.transport == "usb") { return Err(err("Selected USB device is missing or unauthorized")); }
            let before = monitors().await?;
            let source = before.iter().find(|m| m.name == req.source_output).ok_or_else(|| err("Source output not found"))?;
            let listing = run("adb", &["-s", &req.serial, "reverse", "--list"]).await?;
            let selected_port = (req.port..=req.port.saturating_add(20)).find(|candidate| {
                let remote = format!("tcp:{candidate}");
                !listing.lines().any(|l| l.split_whitespace().any(|field| field == remote))
                    && TcpListener::bind(("127.0.0.1", *candidate)).is_ok()
            }).ok_or_else(|| err("No free VNC/ADB port near the preferred port"))?;
            session.port = selected_port;
            session.journal = Some(
                crate::session_journal::Journal::create(req.serial.clone(), selected_port)
                    .map_err(|error| err(format!("Cannot create session journal: {error}")))?,
            );
            let port = selected_port.to_string();
            let remote = format!("tcp:{selected_port}");
            let selected = if req.mode == "extend" {
                inner.phase = "CreatingVirtualDisplay".into();
                let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| err(e.to_string()))?.as_millis();
                let owned_name = format!("TD-{}-{stamp}", std::process::id());
                session.output = Some(owned_name.clone());
                session.save_journal()?;
                run("hyprctl", &["output", "create", "headless", &owned_name]).await?;
                let mut created = None;
                for _ in 0..12 {
                    let after = monitors().await?;
                    created = after.into_iter().find(|m| m.name == owned_name && m.virtual_output && !before.iter().any(|old| old.name == m.name));
                    if created.is_some() { break; }
                    sleep(Duration::from_millis(150)).await;
                }
                let created = created.ok_or_else(|| err("Headless output was not discovered"))?;
                let _ = self.log_tx.send(LogEntry::new("INFO", format!("Created virtual output {}", created.name)));
                inner.phase = "ConfiguringDisplay".into();
                let initial = if req.placement == "custom" {
                    (req.custom_x.unwrap(), req.custom_y.unwrap())
                } else {
                    Hyprland.placement(source, req.width, req.height, req.scale, &req.placement)?
                };
                let (x, y) = free_position(&before, req.width, req.height, req.scale, &req.placement, initial)?;
                let mode = format!("{}x{}@{}", req.width, req.height, req.refresh_rate);
                let position = format!("{x}x{y}");
                let version = run("hyprctl", &["version"]).await?;
                let lua = uses_lua_config(&version)?;
                if lua {
                    let expr = format!("hl.monitor({{output = \"{}\", mode = \"{}\", position = \"{}\", scale = {}}})", created.name, mode, position, req.scale);
                    run("hyprctl", &["eval", &expr]).await?;
                } else {
                    let rule = format!("{},{},{},{}", created.name, mode, position, req.scale);
                    run("hyprctl", &["keyword", "monitor", &rule]).await?;
                }
                let mut verified = false;
                for _ in 0..12 {
                    let current = monitors().await?;
                    if let Some(m) = current.iter().find(|m| m.name == created.name) {
                        let placed = monitor_rect(m)?;
                        let other = current.iter().filter(|monitor| monitor.name != created.name).map(monitor_rect).collect::<Result<Vec<_>>>()?;
                        verified = m.width == req.width && m.height == req.height && (m.scale - req.scale).abs() < 0.01 && m.x == x && m.y == y && (m.refresh_rate - req.refresh_rate as f64).abs() < 1.0 && other.iter().all(|rect| !placed.overlaps(*rect));
                    }
                    if verified { break; }
                    sleep(Duration::from_millis(150)).await;
                }
                if !verified { return Err(err("Requested monitor mode was not applied or overlaps another output")); }
                created.name
            } else { source.name.clone() };
            inner.phase = "StartingStreamingServer".into();
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| err(e.to_string()))?.as_nanos();
            let socket = std::env::temp_dir().join(format!("tablet-display-{}-{stamp}.sock", std::process::id()));
            let socket_arg = socket.to_string_lossy().to_string();
            session.control_socket = Some(socket);
            session.save_journal()?;
            let wayvnc = executable(WayVnc.executable()).ok_or_else(|| err("WayVNC executable not found"))?;
            let mut command = Command::new(wayvnc);
            if let Some(config) = auth_config.as_ref() { command.args(["-C", config]); }
            let child = command.args(["-S", &socket_arg, "-o", &selected, "127.0.0.1", &port]).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().map_err(|e| err(format!("Cannot start WayVNC: {e}")))?;
            session.child = Some(child);
            session.save_journal()?;
            tracing::info!("{} initialized; pointer input: {}", Adb.name(), WayVnc.pointer());
            let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), selected_port);
            let mut listening = false;
            for _ in 0..30 {
                if let Some(status) = session.child.as_mut().unwrap().try_wait().map_err(|e| err(e.to_string()))? {
                    let mut details = String::new();
                    if let Some(mut stderr) = session.child.as_mut().unwrap().stderr.take() { let _ = stderr.read_to_string(&mut details).await; }
                    return Err(err(format!("WayVNC exited with {status}: {}", details.trim())));
                }
                if TcpStream::connect_timeout(&address, Duration::from_millis(70)).is_ok() { listening = true; break; }
                sleep(Duration::from_millis(100)).await;
            }
            if !listening { return Err(err("WayVNC did not start listening on localhost")); }
            if let Some(stdout) = session.child.as_mut().unwrap().stdout.take() {
                let tx = self.log_tx.clone();
                tokio::spawn(async move { let mut lines = BufReader::new(stdout).lines(); while let Ok(Some(line)) = lines.next_line().await { tracing::info!("wayvnc: {line}"); let _ = tx.send(LogEntry::new("INFO", format!("WayVNC: {line}"))); } });
            }
            if let Some(stderr) = session.child.as_mut().unwrap().stderr.take() {
                let tx = self.log_tx.clone();
                tokio::spawn(async move { let mut lines = BufReader::new(stderr).lines(); while let Ok(Some(line)) = lines.next_line().await { tracing::info!("wayvnc: {line}"); let level = if line.contains("ERROR") { "ERROR" } else if line.contains("WARN") { "WARN" } else { "INFO" }; let _ = tx.send(LogEntry::new(level, format!("WayVNC: {line}"))); } });
            }
            inner.phase = "CreatingUsbTunnel".into();
            session.reverse = true;
            session.save_journal()?;
            run("adb", &["-s", &req.serial, "reverse", &remote, &remote]).await?;
            let tunnels = run("adb", &["-s", &req.serial, "reverse", "--list"]).await?;
            if !tunnels.contains(&remote) { return Err(err("ADB reverse was not confirmed")); }
            if req.auto_manage_avnc {
                launch_avnc(&req.serial, selected_port).await?;
                session.close_avnc = true;
                session.save_journal()?;
                let _ = self.log_tx.send(LogEntry::new("INFO", "Opened AVNC automatically over USB"));
            }
            Ok(())
        }.await;
        match outcome {
            Ok(()) => {
                inner.phase = "WaitingForClient".into();
                let _ = self.log_tx.send(LogEntry::new(
                    "INFO",
                    format!("USB tunnel ready on port {}", session.port),
                ));
                inner.session = Some(session);
            }
            Err(e) => {
                inner.phase = "Error".into();
                inner.error = Some(e.to_string());
                let _ = self.log_tx.send(LogEntry::new("ERROR", e.to_string()));
                session.cleanup().await;
                return Err(e);
            }
        }
        drop(inner);
        self.snapshot().await
    }
    pub async fn disconnect(&self) -> Result<Snapshot> {
        let mut inner = self.inner.lock().await;
        inner.phase = "Disconnecting".into();
        if let Some(mut session) = inner.session.take() {
            session.cleanup().await;
        } else {
            drop(inner);
            if let (Ok(connected), Ok(available)) = (devices().await, monitors().await) {
                if let Some((legacy, serial)) = find_legacy_session(&connected, &available).await {
                    cleanup_legacy_session(&legacy, &serial).await?;
                }
            }
            inner = self.inner.lock().await;
        }
        inner.phase = "Disconnected".into();
        inner.error = None;
        let _ = self
            .log_tx
            .send(LogEntry::new("INFO", "Session disconnected"));
        drop(inner);
        self.snapshot().await
    }
}

async fn launch_avnc(serial: &str, port: u16) -> Result<()> {
    if !valid_name(serial) || port < 1024 {
        return Err(err("Invalid AVNC device or port"));
    }
    let installed = run(
        "adb",
        &["-s", serial, "shell", "pm", "path", "com.gaurav.avnc"],
    )
    .await
    .map(|output| output.contains("package:"))
    .unwrap_or(false);
    if !installed {
        return Err(err("AVNC is not installed on this device"));
    }
    let uri = format!("vnc://127.0.0.1:{port}");
    let output = run(
        "adb",
        &[
            "-s",
            serial,
            "shell",
            "am",
            "start",
            "-a",
            "android.intent.action.VIEW",
            "-d",
            &uri,
            "com.gaurav.avnc",
        ],
    )
    .await?;
    validate_android_launch_output(&output)
}

async fn close_avnc(serial: &str) -> Result<()> {
    if !valid_name(serial) {
        return Err(err("Invalid AVNC device serial"));
    }
    run("adb", &avnc_stop_args(serial)).await?;
    Ok(())
}

fn avnc_stop_args(serial: &str) -> [&str; 6] {
    ["-s", serial, "shell", "am", "force-stop", "com.gaurav.avnc"]
}

fn validate_android_launch_output(output: &str) -> Result<()> {
    if output.lines().any(|line| {
        let line = line.trim();
        line.starts_with("Error:")
            || line.starts_with("Exception occurred")
            || line.contains("unable to resolve Intent")
    }) {
        return Err(err(format!(
            "Android could not open AVNC: {}",
            output.trim()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_adb() {
        let d = Adb.parse("List of devices attached\naa59b6ea device product:dizi model:Redmi_Pad_Pro transport_id:2\nbad offline\n");
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].model.as_deref(), Some("Redmi_Pad_Pro"));
    }
    #[test]
    fn parse_monitor_and_place() {
        let json = r#"[{"id":0,"name":"eDP-1","description":"Panel","width":2560,"height":1600,"refreshRate":120.0,"x":-200,"y":20,"scale":1.25,"transform":0}]"#;
        let m = Hyprland.parse(json).unwrap();
        assert_eq!(
            Hyprland
                .placement(&m[0], 1920, 1200, 1.25, "right")
                .unwrap(),
            (1848, 20)
        );
    }
    #[test]
    fn avoids_existing_virtual_output_on_the_right() {
        let json = r#"[{"id":0,"name":"eDP-1","width":2560,"height":1600,"refreshRate":120.0,"x":440,"y":1440,"scale":1.25,"transform":0},{"id":1,"name":"TD-old","width":1920,"height":1080,"refreshRate":60.0,"x":2488,"y":1440,"scale":1.25,"transform":0,"hardwareDetails":{"backend":"headless"}}]"#;
        let monitors = Hyprland.parse(json).unwrap();
        let initial = Hyprland
            .placement(&monitors[0], 1280, 800, 1.0, "right")
            .unwrap();
        assert_eq!(initial, (2488, 1440));
        assert_eq!(
            free_position(&monitors, 1280, 800, 1.0, "right", initial).unwrap(),
            (4024, 1440)
        );
        assert!(free_position(&monitors, 1280, 800, 1.0, "custom", initial).is_err());
    }
    #[test]
    fn reject_bad_request() {
        let r = ConnectRequest {
            serial: "bad;cmd".into(),
            mode: "extend".into(),
            source_output: "eDP-1".into(),
            width: 1920,
            height: 1200,
            refresh_rate: 60,
            scale: 1.25,
            placement: "right".into(),
            custom_x: None,
            custom_y: None,
            auth_config_path: None,
            auto_manage_avnc: false,
            port: 5900,
        };
        assert!(validate(&r).is_err());
    }
    #[test]
    fn select_hyprland_config_api() {
        assert!(uses_lua_config("Hyprland 0.57.2 built from branch").unwrap());
        assert!(!uses_lua_config("Hyprland 0.54.1 built from branch").unwrap());
        assert!(uses_lua_config("unknown").is_err());
    }
    #[test]
    fn parse_android_screen_properties() {
        assert_eq!(
            parse_android_size("Physical size: 2560x1600\nOverride size: 1920x1200"),
            (Some(2560), Some(1600))
        );
        assert_eq!(
            parse_android_dimension(
                "Physical density: 320\nOverride density: 240",
                "Physical density:"
            ),
            Some(320)
        );
        assert_eq!(parse_android_size("unavailable"), (None, None));
    }
    #[test]
    fn parse_wayvnc_client_list() {
        assert_eq!(
            parse_wayvnc_client_count(r#"{"code":0,"data":{"clients":[{"id":1}]}}"#),
            Some(1)
        );
        assert_eq!(parse_wayvnc_client_count("[]"), Some(0));
        assert_eq!(parse_wayvnc_client_count("not json"), None);
    }
    #[test]
    fn detect_android_activity_launch_failure() {
        assert!(validate_android_launch_output(
            "Starting: Intent { act=android.intent.action.VIEW }"
        )
        .is_ok());
        assert!(validate_android_launch_output(
            "Error: Activity not started, unable to resolve Intent"
        )
        .is_err());
    }
    #[test]
    fn avnc_stop_is_scoped_to_selected_device_and_package() {
        assert_eq!(
            avnc_stop_args("tablet123"),
            [
                "-s",
                "tablet123",
                "shell",
                "am",
                "force-stop",
                "com.gaurav.avnc"
            ]
        );
    }
    #[test]
    fn reject_unsafe_vnc_auth_config() {
        let safe = "enable_auth=true\npassword=secret\nprivate_key_file=key.pem\ncertificate_file=cert.pem\naddress=127.0.0.1";
        assert!(validate_auth_content(safe).is_ok());
        assert!(validate_auth_content(&safe.replace("127.0.0.1", "0.0.0.0")).is_err());
        assert!(
            validate_auth_content(&safe.replace("enable_auth=true", "enable_auth=false")).is_err()
        );
    }
    #[test]
    fn log_history_is_bounded_and_clearable() {
        tauri::async_runtime::block_on(async {
            let app = SessionManager::default();
            for index in 0..510 {
                app.log_tx
                    .send(LogEntry::new("INFO", format!("entry {index}")))
                    .unwrap();
            }
            let logs = app.logs().await;
            assert_eq!(logs.len(), 500);
            assert_eq!(logs[0].message, "entry 10");
            app.clear_logs().await;
            assert!(app.logs().await.is_empty());
        });
    }
    #[test]
    #[ignore = "requires a real Hyprland session, authorized USB device and free port"]
    fn hardware_mirror() {
        let _ = tracing_subscriber::fmt::try_init();
        tauri::async_runtime::block_on(async {
            let device = devices()
                .await
                .unwrap()
                .into_iter()
                .find(|d| d.state == "device" && d.transport == "usb")
                .expect("authorized USB device");
            let output = monitors()
                .await
                .unwrap()
                .into_iter()
                .find(|m| !m.virtual_output)
                .expect("physical output");
            let app = AppState::default();
            let port = std::env::var("TD_TEST_PORT")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(5901);
            let result = app
                .connect(ConnectRequest {
                    serial: device.serial,
                    mode: "mirror".into(),
                    source_output: output.name,
                    width: 1920,
                    height: 1200,
                    refresh_rate: 60,
                    scale: 1.25,
                    placement: "right".into(),
                    custom_x: None,
                    custom_y: None,
                    auth_config_path: None,
                    auto_manage_avnc: false,
                    port,
                })
                .await;
            let cleanup = app.disconnect().await;
            assert!(cleanup.is_ok(), "cleanup failed: {cleanup:?}");
            assert!(result.is_ok(), "mirror setup failed: {result:?}");
        });
    }
    #[test]
    #[ignore = "creates and removes one headless output on a real Hyprland session"]
    fn hardware_extend() {
        let _ = tracing_subscriber::fmt::try_init();
        tauri::async_runtime::block_on(async {
            let device = devices()
                .await
                .unwrap()
                .into_iter()
                .find(|d| d.state == "device" && d.transport == "usb")
                .expect("authorized USB device");
            let output = monitors()
                .await
                .unwrap()
                .into_iter()
                .find(|m| !m.virtual_output)
                .expect("physical output");
            let app = AppState::default();
            let result = app
                .connect(ConnectRequest {
                    serial: device.serial,
                    mode: "extend".into(),
                    source_output: output.name,
                    width: 1920,
                    height: 1200,
                    refresh_rate: 60,
                    scale: 1.25,
                    placement: "above".into(),
                    custom_x: None,
                    custom_y: None,
                    auth_config_path: None,
                    auto_manage_avnc: false,
                    port: 5902,
                })
                .await;
            let cleanup = app.disconnect().await;
            assert!(cleanup.is_ok(), "cleanup failed: {cleanup:?}");
            assert!(result.is_ok(), "extend setup failed: {result:?}");
        });
    }
}
