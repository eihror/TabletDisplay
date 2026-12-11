use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OwnedResources {
    pub owner_pid: u32,
    pub owner_start_ticks: u64,
    pub serial: String,
    pub port: u16,
    pub output: Option<String>,
    pub wayvnc_pid: Option<u32>,
    pub control_socket: Option<PathBuf>,
    pub reverse: bool,
    #[serde(default)]
    pub close_avnc: bool,
}

#[derive(Debug)]
pub struct Journal {
    pub path: PathBuf,
    pub resources: OwnedResources,
}

fn process_start_ticks(pid: u32) -> io::Result<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
    let after_name = stat
        .rsplit_once(')')
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid process stat"))?
        .1;
    after_name
        .split_whitespace()
        .nth(19)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing process start time"))?
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid process start time"))
}

fn owner_alive(resources: &OwnedResources) -> bool {
    process_start_ticks(resources.owner_pid).is_ok_and(|start| start == resources.owner_start_ticks)
}

fn journal_dir() -> PathBuf {
    crate::config::config_root().join("sessions")
}

impl Journal {
    pub fn create(serial: String, port: u16) -> io::Result<Self> {
        let owner_pid = std::process::id();
        let owner_start_ticks = process_start_ticks(owner_pid)?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let path = journal_dir().join(format!("session-{owner_pid}-{stamp}.json"));
        let journal = Self {
            path,
            resources: OwnedResources {
                owner_pid,
                owner_start_ticks,
                serial,
                port,
                output: None,
                wayvnc_pid: None,
                control_socket: None,
                reverse: false,
                close_avnc: false,
            },
        };
        journal.save()?;
        Ok(journal)
    }

    pub fn save(&self) -> io::Result<()> {
        let dir = self
            .path
            .parent()
            .ok_or_else(|| io::Error::other("journal has no parent directory"))?;
        let created_dir = !dir.exists();
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        if created_dir {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let temp = self.path.with_extension(format!("{stamp}.tmp"));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        serde_json::to_writer(&mut file, &self.resources)?;
        file.flush()?;
        file.sync_all()?;
        fs::rename(temp, &self.path)?;
        Ok(())
    }

    pub fn remove(&self) -> io::Result<()> {
        match fs::remove_file(&self.path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

pub fn stale_journals() -> io::Result<Vec<Journal>> {
    stale_journals_in(&journal_dir())
}

fn stale_journals_in(dir: &Path) -> io::Result<Vec<Journal>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut stale = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let resources: OwnedResources = match fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        {
            Some(resources) => resources,
            None => {
                tracing::warn!("Ignoring unreadable session journal: {}", path.display());
                continue;
            }
        };
        if !owner_alive(&resources) {
            stale.push(Journal { path, resources });
        }
    }
    Ok(stale)
}

pub fn matches_wayvnc_process(pid: u32, socket: &Path) -> bool {
    let Ok(command_line) = fs::read(format!("/proc/{pid}/cmdline")) else {
        return false;
    };
    let args: Vec<_> = command_line
        .split(|byte| *byte == 0)
        .filter(|arg| !arg.is_empty())
        .collect();
    args.first().is_some_and(|program| {
        Path::new(std::str::from_utf8(program).unwrap_or_default())
            .file_name()
            .is_some_and(|name| name == "wayvnc")
    }) && args
        .windows(2)
        .any(|pair| pair[0] == b"-S" && pair[1] == socket.as_os_str().as_encoded_bytes())
}

pub fn find_wayvnc_process(socket: &Path) -> Option<u32> {
    fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .find(|pid| matches_wayvnc_process(*pid, socket))
}

#[derive(Clone, Debug)]
pub struct LegacySession {
    pub wayvnc_pid: u32,
    pub owner_pid: u32,
    pub socket: PathBuf,
    pub output: String,
    pub port: u16,
}

fn parse_legacy_wayvnc(pid: u32, command_line: &[u8]) -> Option<LegacySession> {
    let args: Vec<_> = std::str::from_utf8(command_line)
        .ok()?
        .split('\0')
        .filter(|arg| !arg.is_empty())
        .collect();
    if Path::new(args.first()?).file_name()?.to_str()? != "wayvnc" {
        return None;
    }
    let value_after = |flag| {
        args.windows(2)
            .find(|pair| pair[0] == flag)
            .map(|pair| pair[1])
    };
    let socket = PathBuf::from(value_after("-S")?);
    let file_name = socket.file_name()?.to_str()?;
    let owner_pid: u32 = file_name
        .strip_prefix("tablet-display-")?
        .split_once('-')?
        .0
        .parse()
        .ok()?;
    if socket.parent()? != std::env::temp_dir()
        || !file_name.ends_with(".sock")
        || process_start_ticks(owner_pid).is_ok()
    {
        return None;
    }
    let output = value_after("-o")?.to_owned();
    if !output.starts_with(&format!("TD-{owner_pid}-"))
        || !output
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return None;
    }
    let port: u16 = args.last()?.parse().ok()?;
    if !(1024..=65535).contains(&port) || args.get(args.len().checked_sub(2)?)? != &"127.0.0.1" {
        return None;
    }
    Some(LegacySession {
        wayvnc_pid: pid,
        owner_pid,
        socket,
        output,
        port,
    })
}

pub fn legacy_sessions() -> Vec<LegacySession> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse::<u32>().ok()?;
            let command_line = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
            parse_legacy_wayvnc(pid, &command_line)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_owner_by_pid_and_start_time() {
        let pid = std::process::id();
        let start = process_start_ticks(pid).unwrap();
        let resources = OwnedResources {
            owner_pid: pid,
            owner_start_ticks: start,
            serial: "tablet".into(),
            port: 5900,
            output: None,
            wayvnc_pid: None,
            control_socket: None,
            reverse: false,
            close_avnc: false,
        };
        assert!(owner_alive(&resources));
        assert!(!owner_alive(&OwnedResources {
            owner_start_ticks: start + 1,
            ..resources
        }));
    }

    #[test]
    fn journals_round_trip_without_hardware() {
        let dir = std::env::temp_dir().join(format!(
            "tablet-display-journal-test-{}",
            std::process::id()
        ));
        let path = dir.join("session.json");
        let journal = Journal {
            path,
            resources: OwnedResources {
                owner_pid: 123,
                owner_start_ticks: 456,
                serial: "tablet".into(),
                port: 5900,
                output: Some("TD-123".into()),
                wayvnc_pid: None,
                control_socket: None,
                reverse: true,
                close_avnc: true,
            },
        };
        journal.save().unwrap();
        let stored: OwnedResources =
            serde_json::from_slice(&fs::read(&journal.path).unwrap()).unwrap();
        assert_eq!(stored.output.as_deref(), Some("TD-123"));
        assert!(stored.reverse);
        assert!(stored.close_avnc);
        journal.remove().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn scans_only_journals_from_stopped_owners() {
        let dir = std::env::temp_dir().join(format!(
            "tablet-display-stale-scan-test-{}",
            std::process::id()
        ));
        let owner_pid = std::process::id();
        let start = process_start_ticks(owner_pid).unwrap();
        let active = Journal {
            path: dir.join("active.json"),
            resources: OwnedResources {
                owner_pid,
                owner_start_ticks: start,
                serial: "tablet".into(),
                port: 5900,
                output: None,
                wayvnc_pid: None,
                control_socket: None,
                reverse: false,
                close_avnc: false,
            },
        };
        active.save().unwrap();
        let stale = Journal {
            path: dir.join("stale.json"),
            resources: OwnedResources {
                owner_start_ticks: start + 1,
                ..active.resources.clone()
            },
        };
        stale.save().unwrap();
        let found = stale_journals_in(&dir).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, stale.path);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recognizes_only_app_owned_legacy_wayvnc() {
        let args = b"/usr/bin/wayvnc\0-S\0/tmp/tablet-display-99999999-123.sock\0-o\0TD-99999999-456\x00127.0.0.1\x005901\0";
        let legacy = parse_legacy_wayvnc(42, args).unwrap();
        assert_eq!(legacy.output, "TD-99999999-456");
        assert_eq!(legacy.port, 5901);
        assert!(parse_legacy_wayvnc(
            42,
            b"/usr/bin/other\0-S\0/tmp/tablet-display-99999999-123.sock\0-o\0TD-99999999-456\x00127.0.0.1\x005901\0"
        )
        .is_none());
    }
}
