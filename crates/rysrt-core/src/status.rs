use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const STATUS_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatusSnapshot {
    pub schema_version: u32,
    pub sequence: u64,
    pub updated_at: String,
    pub available: bool,
    pub active: bool,
    pub job_id: Option<String>,
    pub status: String,
    pub stage: Option<String>,
    pub filename: Option<String>,
    pub progress: Option<u8>,
    pub remaining_seconds: Option<u64>,
    pub queue_size: usize,
    pub source_language: Option<String>,
    pub target_language: Option<String>,
    pub model: Option<String>,
    pub can_pause: bool,
    pub can_resume: bool,
    pub can_cancel: bool,
    pub error_code: Option<String>,
}

impl StatusSnapshot {
    pub fn idle(model: Option<String>, model_ready: bool) -> Self {
        Self {
            schema_version: STATUS_SCHEMA_VERSION,
            sequence: 0,
            updated_at: now_iso8601(),
            available: true,
            active: false,
            job_id: None,
            status: if model_ready { "idle" } else { "missing_model" }.to_string(),
            stage: None,
            filename: None,
            progress: None,
            remaining_seconds: None,
            queue_size: 0,
            source_language: None,
            target_language: None,
            model,
            can_pause: false,
            can_resume: false,
            can_cancel: false,
            error_code: if model_ready {
                None
            } else {
                Some("missing_model".to_string())
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerLock {
    pub pid: u32,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlCommand {
    pub action: String, // "pause" | "resume" | "cancel"
    pub job_id: String,
}

pub fn now_iso8601() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Simple UTC ISO-8601 formatter without external chrono dependency
    let days = secs / 86400;
    let rem = secs % 86400;
    let h = rem / 3600;
    let m = (rem % 3600) / 60;
    let s = rem % 60;
    let (y, mo, d) = days_to_ymd(days);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn days_to_ymd(days: u64) -> (u64, u64, u64) {
    let z = days as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as u64, m, d)
}

pub fn write_status_atomic(state_dir: &Path, snap: &StatusSnapshot) -> std::io::Result<()> {
    fs::create_dir_all(state_dir)?;
    let tmp = state_dir.join("status.json.tmp");
    let path = state_dir.join("status.json");
    let data = serde_json::to_string_pretty(snap)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, data)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn write_worker_lock(state_dir: &Path, job_id: &str) -> std::io::Result<()> {
    fs::create_dir_all(state_dir)?;
    let lock = WorkerLock {
        pid: std::process::id(),
        job_id: job_id.to_string(),
    };
    fs::write(
        state_dir.join("worker.lock"),
        serde_json::to_string(&lock).unwrap_or_default(),
    )
}

pub fn clear_worker_lock(state_dir: &Path) {
    let _ = fs::remove_file(state_dir.join("worker.lock"));
}

pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .creation_flags(0x08000000)
            .output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()),
            Err(_) => false,
        }
    }
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = pid;
        false
    }
}

pub fn read_status_safe(
    state_dir: &Path,
    model: Option<String>,
    model_ready: bool,
) -> StatusSnapshot {
    let path = state_dir.join("status.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return StatusSnapshot::idle(model, model_ready);
    };
    let Ok(mut snap) = serde_json::from_str::<StatusSnapshot>(&raw) else {
        return StatusSnapshot::idle(model, model_ready);
    };
    if snap.active {
        let lock_path = state_dir.join("worker.lock");
        let alive = fs::read_to_string(&lock_path)
            .ok()
            .and_then(|s| serde_json::from_str::<WorkerLock>(&s).ok())
            .is_some_and(|l| is_pid_alive(l.pid));
        if !alive {
            snap.active = false;
            snap.status = "interrupted".to_string();
            snap.can_pause = false;
            snap.can_resume = false;
            snap.can_cancel = false;
            snap.error_code = Some("worker_exited".to_string());
            let _ = write_status_atomic(state_dir, &snap);
            clear_worker_lock(state_dir);
        }
    }
    snap
}

pub fn send_control_command(state_dir: &Path, cmd: &ControlCommand) -> std::io::Result<()> {
    let dir = state_dir.join("commands");
    fs::create_dir_all(&dir)?;
    let name = format!(
        "{}_{}.json",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let tmp = dir.join(format!("{name}.tmp"));
    let dst = dir.join(name);
    fs::write(&tmp, serde_json::to_string(cmd).unwrap_or_default())?;
    fs::rename(&tmp, &dst)?;
    Ok(())
}

pub fn poll_control_commands(state_dir: &Path) -> Vec<ControlCommand> {
    let dir = state_dir.join("commands");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut cmds = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) == Some("json") {
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(c) = serde_json::from_str::<ControlCommand>(&raw) {
                    cmds.push(c);
                }
            }
            let _ = fs::remove_file(&p);
        }
    }
    cmds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stale_active_recovers_to_interrupted() {
        let dir = std::env::temp_dir().join(format!("rysrt_st_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut snap = StatusSnapshot::idle(Some("TinyASR".into()), true);
        snap.active = true;
        snap.status = "processing".into();
        snap.job_id = Some("job-99".into());
        write_status_atomic(&dir, &snap).unwrap();
        // No live worker.lock -> must recover to interrupted
        let recovered = read_status_safe(&dir, Some("TinyASR".into()), true);
        assert!(!recovered.active);
        assert_eq!(recovered.status, "interrupted");
        assert_eq!(recovered.error_code.as_deref(), Some("worker_exited"));
        let _ = fs::remove_dir_all(&dir);
    }
}
