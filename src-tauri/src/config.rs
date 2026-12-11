use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

static PATHS: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();
const TOOLS: &[&str] = &["adb", "hyprctl", "wayvnc"];

fn paths() -> &'static RwLock<HashMap<String, String>> {
    PATHS.get_or_init(|| RwLock::new(read_config()))
}

pub(crate) fn config_root() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("TabletDisplay")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_else(std::env::temp_dir)
            .join("tablet-display")
    }
}

fn data_root() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("TabletDisplay")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
            .unwrap_or_else(std::env::temp_dir)
            .join("tablet-display")
    }
}

fn read_config() -> HashMap<String, String> {
    let path = config_root().join("binaries.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub fn resolve(name: &str) -> Option<String> {
    if !TOOLS.contains(&name) {
        return None;
    }
    if let Some(custom) = paths().read().ok()?.get(name) {
        if executable_file(Path::new(custom)) {
            return Some(custom.clone());
        }
    }
    let sidecar = std::env::current_exe().ok().and_then(|exe| {
        exe.parent()
            .map(|parent| parent.join("binaries").join(name))
    });
    if let Some(path) = sidecar.filter(|path| executable_file(path)) {
        return Some(path.to_string_lossy().into_owned());
    }
    let stored = data_root().join("binaries").join(name);
    if executable_file(&stored) {
        return Some(stored.to_string_lossy().into_owned());
    }
    let search_path = std::env::var_os("PATH")?;
    std::env::split_paths(&search_path)
        .map(|dir| dir.join(name))
        .find(|path| executable_file(path))
        .map(|path| path.to_string_lossy().into_owned())
}

pub fn get_custom_paths() -> HashMap<String, String> {
    paths().read().map(|map| map.clone()).unwrap_or_default()
}

pub fn set_custom_path(name: String, value: String) -> Result<HashMap<String, String>, String> {
    if !TOOLS.contains(&name.as_str()) {
        return Err("Unsupported dependency name".into());
    }
    let canonical = if value.trim().is_empty() {
        None
    } else {
        let path = std::fs::canonicalize(value.trim())
            .map_err(|e| format!("Cannot resolve binary: {e}"))?;
        if !executable_file(&path) {
            return Err("Selected path is not an executable file".into());
        }
        Some(path.to_string_lossy().into_owned())
    };
    let mut next = get_custom_paths();
    if let Some(value) = canonical {
        next.insert(name, value);
    } else {
        next.remove(&name);
    }
    let root = config_root();
    std::fs::create_dir_all(&root)
        .map_err(|e| format!("Cannot create configuration directory: {e}"))?;
    let target = root.join("binaries.json");
    let temporary = root.join(format!("binaries-{}.tmp", std::process::id()));
    let json = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
    std::fs::write(&temporary, json).map_err(|e| format!("Cannot save configuration: {e}"))?;
    std::fs::rename(&temporary, target)
        .map_err(|e| format!("Cannot finalize configuration: {e}"))?;
    *paths().write().map_err(|e| e.to_string())? = next.clone();
    Ok(next)
}
