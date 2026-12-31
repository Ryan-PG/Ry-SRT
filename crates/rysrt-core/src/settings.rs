use crate::srt::{SubtitleSettings, validate_settings};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub schema_version: u32,
    pub ui_language: String,
    pub ui_theme: String,
    pub glass_opacity: f32,
    pub reduced_motion: bool,
    pub compact_mode: String,
    pub tray_enabled: bool,
    pub shell_context_menu: bool,
    pub shell_default_language: String,
    pub dictation_enabled: bool,
    pub dictation_hotkey: String,
    pub dictation_mode: String,
    pub model: String,
    pub spoken_language: String,
    pub threads: usize,
    pub beam: usize,
    pub low_cpu: bool,
    pub mic_device: String,
    pub mic_model: String,
    pub output_format: String,
    pub output_folder: String,
    pub save_interval: f64,
    pub translate_base_url: String,
    pub translate_api_key: String,
    pub translate_model: String,
    pub translate_target_lang: String,
    pub subtitle: SubtitleSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_VERSION,
            ui_language: "en".to_string(),
            ui_theme: "dark".to_string(),
            glass_opacity: 0.86,
            reduced_motion: false,
            compact_mode: "auto".to_string(),
            tray_enabled: false,
            shell_context_menu: true,
            shell_default_language: "auto".to_string(),
            dictation_enabled: true,
            dictation_hotkey: "Ctrl+Shift+Space".to_string(),
            dictation_mode: "sticky".to_string(),
            model: "en-fa".to_string(),
            spoken_language: "auto".to_string(),
            threads: 2,
            beam: 4,
            low_cpu: false,
            mic_device: String::new(),
            mic_model: "auto".to_string(),
            output_format: "SRT".to_string(),
            output_folder: String::new(),
            save_interval: 5.0,
            translate_base_url: "https://api.openai.com/v1".to_string(),
            translate_api_key: String::new(),
            translate_model: "gpt-4o-mini".to_string(),
            translate_target_lang: "Persian".to_string(),
            subtitle: SubtitleSettings::default(),
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> Vec<String> {
        let mut errs = validate_settings(&self.subtitle, Some(self.save_interval));
        if self.threads == 0 {
            errs.push("CPU threads must be at least 1.".to_string());
        }
        if self.beam == 0 {
            errs.push("Beam width must be at least 1.".to_string());
        }
        errs
    }

    pub fn load_or_migrate(config_dir: &Path) -> Self {
        let path = config_dir.join("settings.json");
        if path.is_file() {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
                    if parsed.validate().is_empty() {
                        return parsed;
                    }
                }
            }
        }
        let mut settings = Self::default();
        if let Some(legacy) = read_legacy_qsettings() {
            let _ = fs::create_dir_all(config_dir);
            let backup = config_dir.join("legacy-qsettings-backup.json");
            if let Ok(json) = serde_json::to_string_pretty(&legacy) {
                let _ = fs::write(backup, json);
            }
            settings.apply_legacy(&legacy);
        }
        let _ = settings.save(config_dir);
        settings
    }

    pub fn save(&self, config_dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(config_dir)?;
        let path = config_dir.join("settings.json");
        if path.is_file() {
            let _ = fs::copy(&path, config_dir.join("settings.json.bak"));
        }
        let tmp = config_dir.join("settings.json.tmp");
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    fn apply_legacy(&mut self, map: &std::collections::BTreeMap<String, String>) {
        if let Some(v) = map.get("ui/language") {
            if v == "en" || v == "fa" {
                self.ui_language = v.clone();
            }
        }
        if let Some(v) = map.get("ui/theme") {
            if v == "dark" || v == "light" {
                self.ui_theme = v.clone();
            }
        }
        if let Some(v) = map.get("recognition/model") {
            if !v.is_empty() {
                self.model = v.clone();
            }
        }
        if let Some(v) = map.get("recognition/language") {
            self.spoken_language = if v == "Auto (within model)" || v.is_empty() {
                "auto".to_string()
            } else {
                v.clone()
            };
        }
        if let Some(v) = map.get("recognition/threads").and_then(|s| s.parse().ok()) {
            if v >= 1 {
                self.threads = v;
            }
        }
        if let Some(v) = map.get("recognition/beam").and_then(|s| s.parse().ok()) {
            if v >= 1 {
                self.beam = v;
            }
        }
        if let Some(v) = map.get("recognition/low_cpu") {
            self.low_cpu = matches!(v.to_lowercase().as_str(), "true" | "1" | "yes");
        }
        if let Some(v) = map.get("recognition/device") {
            self.mic_device = v.clone();
        }
        if let Some(v) = map.get("srt/min_words").and_then(|s| s.parse().ok()) {
            self.subtitle.min_words = v;
        }
        if let Some(v) = map.get("srt/max_words").and_then(|s| s.parse().ok()) {
            self.subtitle.max_words = v;
        }
        if let Some(v) = map.get("srt/max_duration").and_then(|s| s.parse().ok()) {
            self.subtitle.max_duration = v;
        }
        if let Some(v) = map.get("srt/max_chars").and_then(|s| s.parse().ok()) {
            self.subtitle.max_chars = v;
        }
        if let Some(v) = map.get("srt/max_lines").and_then(|s| s.parse().ok()) {
            self.subtitle.max_lines = v;
        }
        if let Some(v) = map.get("srt/pause_gap").and_then(|s| s.parse().ok()) {
            self.subtitle.pause_gap = v;
        }
        if let Some(v) = map.get("srt/save_interval").and_then(|s| s.parse().ok()) {
            self.save_interval = v;
        }
        if let Some(v) = map.get("srt/folder") {
            self.output_folder = v.clone();
        }
        if !self.validate().is_empty() {
            *self = Self::default();
        }
    }
}

fn read_legacy_qsettings() -> Option<std::collections::BTreeMap<String, String>> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg")
            .args(["query", r"HKCU\Software\RySRT\RySRT", "/s"])
            .creation_flags(0x08000000)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut map = std::collections::BTreeMap::new();
        let mut section = String::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with(r"HKEY_CURRENT_USER\Software\RySRT\RySRT\") {
                section = trimmed.rsplit('\\').next().unwrap_or("").to_string();
            } else if trimmed.contains("REG_") {
                let parts: Vec<&str> = trimmed.splitn(3, "REG_").collect();
                if parts.len() == 3 {
                    let key = parts[0].trim();
                    let val = parts[2]
                        .split_whitespace()
                        .skip(1)
                        .collect::<Vec<_>>()
                        .join(" ");
                    let full_key = if section.is_empty() {
                        key.to_string()
                    } else {
                        format!("{section}/{key}")
                    };
                    map.insert(full_key, val);
                }
            }
        }
        if map.is_empty() { None } else { Some(map) }
    }
    #[cfg(not(windows))]
    {
        let conf = dirs_config_legacy()?;
        let text = fs::read_to_string(conf).ok()?;
        let mut map = std::collections::BTreeMap::new();
        let mut section = String::new();
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                section = t[1..t.len() - 1].to_string();
            } else if let Some((k, v)) = t.split_once('=') {
                let full_key = if section.is_empty() {
                    k.trim().to_string()
                } else {
                    format!("{section}/{}", k.trim())
                };
                map.insert(full_key, v.trim().to_string());
            }
        }
        if map.is_empty() { None } else { Some(map) }
    }
}

#[cfg(not(windows))]
fn dirs_config_legacy() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("RySRT").join("RySRT.conf"))
}

pub fn shared_user_models_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("RySRT").join("models")
}

pub fn resolve_data_dirs() -> (PathBuf, PathBuf, bool) {
    let shared_models = shared_user_models_dir();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("tinyasr_data");
            if portable.is_dir() {
                let local_models = portable.join("models");
                // Reuse shared per-user models across portable updates unless the user
                // explicitly placed .tzf models inside the portable folder.
                let has_local_tzf = fs::read_dir(&local_models)
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|e| e.path().extension().and_then(|s| s.to_str()) == Some("tzf"));
                let models_dir = if has_local_tzf {
                    local_models
                } else {
                    shared_models
                };
                return (portable, models_dir, true);
            }
        }
    }
    let root = shared_models
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    (root, shared_models, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rysrt_cfg_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut s = AppSettings::default();
        s.ui_language = "fa".into();
        s.threads = 4;
        s.save(&dir).unwrap();
        let loaded = AppSettings::load_or_migrate(&dir);
        assert_eq!(loaded, s);
        let _ = fs::remove_dir_all(&dir);
    }
}
