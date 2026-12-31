use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use thiserror::Error;

const SENTENCE_END: &str = ".!?…۔؟";
const CLOSERS: &str = "\"'»»”’）》)]";

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub join: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SubtitleSettings {
    pub min_words: usize,
    pub max_words: usize,
    pub max_duration: f64,
    pub max_chars: usize,
    pub max_lines: usize,
    pub pause_gap: f64,
}

impl Default for SubtitleSettings {
    fn default() -> Self {
        Self {
            min_words: 4,
            max_words: 8,
            max_duration: 5.0,
            max_chars: 42,
            max_lines: 2,
            pause_gap: 0.6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Subtitle {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub lines: Vec<String>,
}

impl Subtitle {
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }
}

#[derive(Debug, Error)]
pub enum SrtError {
    #[error("invalid subtitle settings: {0}")]
    InvalidSettings(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn validate_settings(s: &SubtitleSettings, save_interval: Option<f64>) -> Vec<String> {
    let mut errors = Vec::new();
    if s.min_words < 1 {
        errors.push("Minimum words must be at least 1.".to_string());
    }
    if s.max_words < 1 {
        errors.push("Maximum words must be at least 1.".to_string());
    }
    if !s.max_duration.is_finite() || s.max_duration < 1e-6 {
        errors.push("Maximum duration must be at least 1e-06.".to_string());
    }
    if s.max_chars < 1 {
        errors.push("Maximum characters per line must be at least 1.".to_string());
    }
    if s.max_lines < 1 {
        errors.push("Maximum lines must be at least 1.".to_string());
    }
    if !s.pause_gap.is_finite() || s.pause_gap < 0.0 {
        errors.push("Pause gap must be at least 0.".to_string());
    }
    if let Some(iv) = save_interval {
        if !iv.is_finite() || iv < 1e-6 {
            errors.push("Save interval must be at least 1e-06.".to_string());
        }
    }
    if s.min_words >= 1 && s.max_words >= 1 && s.max_words < s.min_words {
        errors.push("Maximum words must be greater than or equal to minimum words.".to_string());
    }
    errors
}

pub fn format_timestamp(seconds: f64) -> String {
    let clamped = if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    };
    let total_ms = (clamped * 1000.0).round().max(0.0) as u64;
    let hours = total_ms / 3_600_000;
    let rem = total_ms % 3_600_000;
    let minutes = rem / 60_000;
    let rem = rem % 60_000;
    let secs = rem / 1_000;
    let ms = rem % 1_000;
    format!("{hours:02}:{minutes:02}:{secs:02},{ms:03}")
}

pub fn words_text<'a, I>(words: I) -> String
where
    I: IntoIterator<Item = (&'a str, bool)>,
{
    let mut result = String::new();
    for (t, join) in words {
        if !result.is_empty() && !join && !t.starts_with('\n') && !result.ends_with('\n') {
            result.push(' ');
        }
        result.push_str(t);
    }
    result
}

#[derive(Clone)]
struct Token {
    text: String,
    join: bool,
}

#[derive(Clone)]
struct Unit {
    tokens: Vec<Token>,
    start: f64,
    end: f64,
    boundary: bool,
}

fn ends_sentence(text: &str) -> bool {
    let trimmed = text.trim_end();
    if trimmed.is_empty() {
        return false;
    }
    let without_closers = trimmed.trim_end_matches(|c| CLOSERS.contains(c));
    without_closers
        .chars()
        .last()
        .is_some_and(|c| SENTENCE_END.contains(c))
}

fn build_units(words: &[Word]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut cursor = 0.0_f64;
    let mut boundary = false;
    for w in words {
        let text = w.text.trim_matches('\n');
        if text.trim().is_empty() {
            boundary = true;
            continue;
        }
        let start = if w.start.is_finite() { w.start } else { cursor }.max(0.0);
        let mut end = if w.end.is_finite() { w.end } else { start }.max(0.0);
        if end < start {
            end = start;
        }
        cursor = end;
        let token = Token {
            text: text.to_string(),
            join: w.join,
        };
        if let Some(last) = units.last_mut() {
            if token.join && !boundary {
                last.tokens.push(token);
                if end > last.end {
                    last.end = end;
                }
                last.boundary = false;
                boundary = false;
                continue;
            }
        }
        units.push(Unit {
            tokens: vec![token],
            start,
            end,
            boundary,
        });
        boundary = false;
    }
    units
}

fn join_units_text(units: &[Unit]) -> String {
    let iter = units
        .iter()
        .flat_map(|u| u.tokens.iter().map(|t| (t.text.as_str(), t.join)));
    words_text(iter).trim().to_string()
}

fn wrap_units(units: &[Unit], settings: &SubtitleSettings) -> Vec<String> {
    let mut lines: Vec<Vec<Unit>> = Vec::new();
    let mut line: Vec<Unit> = Vec::new();
    for unit in units {
        if !line.is_empty() {
            let mut candidate = line.clone();
            candidate.push(unit.clone());
            if join_units_text(&candidate).chars().count() > settings.max_chars {
                lines.push(line);
                line = Vec::new();
            }
        }
        line.push(unit.clone());
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.len() == 2 && lines[1].len() == 1 {
        let mut best: Option<(usize, usize)> = None;
        for head in 1..lines[0].len() {
            let mut second = lines[0][head..].to_vec();
            second.extend(lines[1].iter().cloned());
            let second_text = join_units_text(&second);
            if second_text.chars().count() <= settings.max_chars {
                let first_text = join_units_text(&lines[0][..head]);
                let diff = first_text
                    .chars()
                    .count()
                    .abs_diff(second_text.chars().count());
                if best.is_none_or(|(bdiff, bhead)| (diff, head) < (bdiff, bhead)) {
                    best = Some((diff, head));
                }
            }
        }
        if let Some((_, head)) = best {
            let mut second = lines[0][head..].to_vec();
            second.extend(lines[1].iter().cloned());
            lines = vec![lines[0][..head].to_vec(), second];
        }
    }
    lines.iter().map(|l| join_units_text(l)).collect()
}

pub fn build_subtitles(
    words: &[Word],
    settings: &SubtitleSettings,
) -> Result<Vec<Subtitle>, SrtError> {
    let errors = validate_settings(settings, None);
    if !errors.is_empty() {
        return Err(SrtError::InvalidSettings(errors.join(" ")));
    }
    let mut groups: Vec<Vec<Unit>> = Vec::new();
    let mut current: Vec<Unit> = Vec::new();
    for unit in build_units(words) {
        if !current.is_empty() {
            let mut with_unit = current.clone();
            with_unit.push(unit.clone());
            let closes = current.len() >= settings.max_words
                || (unit.end - current[0].start) > settings.max_duration
                || wrap_units(&with_unit, settings).len() > settings.max_lines
                || (current.len() >= settings.min_words
                    && (unit.boundary
                        || (unit.start - current.last().unwrap().end) >= settings.pause_gap));
            if closes {
                groups.push(current);
                current = Vec::new();
            }
        }
        let end_of_sent = unit.tokens.last().is_some_and(|t| ends_sentence(&t.text));
        current.push(unit);
        if current.len() >= settings.min_words && end_of_sent {
            groups.push(current);
            current = Vec::new();
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }
    let mut subtitles = Vec::with_capacity(groups.len());
    let mut previous = 0.0_f64;
    for (idx, group) in groups.into_iter().enumerate() {
        let start = group[0].start.max(previous);
        let end = group.last().unwrap().end.max(start);
        let lines = wrap_units(&group, settings);
        subtitles.push(Subtitle {
            index: idx + 1,
            start,
            end,
            lines,
        });
        previous = start;
    }
    Ok(subtitles)
}

pub fn render_srt(subtitles: &[Subtitle]) -> String {
    let mut out = String::new();
    for s in subtitles {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            s.index,
            format_timestamp(s.start),
            format_timestamp(s.end),
            s.text()
        ));
    }
    out
}

pub fn unused_name(path: &Path, maximum: usize) -> PathBuf {
    let mut candidate = path.to_path_buf();
    let mut number = 1;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitles");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("srt");
    while candidate.exists() && number < maximum {
        candidate = path.with_file_name(format!("{stem}_{number}.{ext}"));
        number += 1;
    }
    candidate
}

pub fn write_atomic(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("srt.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(contents)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_timestamp() {
        assert_eq!(format_timestamp(0.0), "00:00:00,000");
        assert_eq!(format_timestamp(3661.25), "01:01:01,250");
        assert_eq!(format_timestamp(-1.0), "00:00:00,000");
    }

    #[test]
    fn test_persian_and_join() {
        let words = vec![
            Word {
                text: "سلام".into(),
                start: 0.0,
                end: 0.4,
                join: false,
            },
            Word {
                text: "،".into(),
                start: 0.4,
                end: 0.45,
                join: true,
            },
            Word {
                text: "دنیا".into(),
                start: 0.5,
                end: 0.9,
                join: false,
            },
            Word {
                text: "!".into(),
                start: 0.9,
                end: 0.95,
                join: true,
            },
            Word {
                text: "خوبی".into(),
                start: 1.0,
                end: 1.4,
                join: false,
            },
        ];
        let subs = build_subtitles(&words, &SubtitleSettings::default()).unwrap();
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].text(), "سلام، دنیا! خوبی");
    }

    #[test]
    fn test_sentence_end_after_min_words() {
        let words: Vec<Word> = ["One", "two", "three", "four.", "Five", "six"]
            .iter()
            .enumerate()
            .map(|(i, t)| Word {
                text: (*t).into(),
                start: i as f64 * 0.4,
                end: i as f64 * 0.4 + 0.3,
                join: false,
            })
            .collect();
        let subs = build_subtitles(&words, &SubtitleSettings::default()).unwrap();
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].text(), "One two three four.");
        assert_eq!(subs[1].text(), "Five six");
    }
}
