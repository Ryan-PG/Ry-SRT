use crate::srt::{unused_name, write_atomic};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

const CHUNK_SIZE: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrtCue {
    pub index: usize,
    pub timestamp: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuePayload {
    pub id: usize,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct TranslateConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub target_language: String,
}

#[derive(Debug, Clone)]
pub struct TranslateResult {
    pub output_path: PathBuf,
    pub cue_count: usize,
}

#[derive(Debug, Error)]
pub enum TranslateError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid SRT file: no subtitle cues found")]
    EmptySrt,
    #[error("translation API Base URL is empty")]
    MissingBaseUrl,
    #[error("translation model name is empty")]
    MissingModel,
    #[error("HTTP request failed: {0}")]
    Http(String),
    #[error("invalid API response: {0}")]
    InvalidResponse(String),
    #[error("cancelled")]
    Cancelled,
}

/// Parses an `.srt` file preserving exact timestamps and cue ordering.
pub fn parse_srt(input: &str) -> Vec<SrtCue> {
    let normalized = input
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");

    let mut cues = Vec::new();
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(|l| l.trim_end())
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let Some(ts_pos) = lines.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let index = if ts_pos > 0 {
            lines[ts_pos - 1]
                .trim()
                .parse::<usize>()
                .unwrap_or(cues.len() + 1)
        } else {
            cues.len() + 1
        };
        let timestamp = lines[ts_pos].trim().to_string();
        let text = lines[ts_pos + 1..].join("\n");
        cues.push(SrtCue {
            index,
            timestamp,
            text,
        });
    }
    cues
}

/// Renders parsed/translated cues back into standard `.srt` text.
pub fn render_srt_cues(cues: &[SrtCue]) -> String {
    let mut out = String::new();
    for (i, cue) in cues.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&format!("{}\n{}\n{}\n", cue.index, cue.timestamp, cue.text));
    }
    out
}

/// Extracts the JSON array `[...]` from an LLM response, stripping `<think>` blocks and fences.
pub fn extract_json_array(raw: &str) -> Result<Vec<CuePayload>, TranslateError> {
    let mut s = raw.trim().to_string();
    if let Some(end_think) = s.find("</think>") {
        s = s[end_think + "</think>".len()..].trim().to_string();
    }
    if let Some(start) = s.find('[') {
        if let Some(end) = s.rfind(']') {
            if end >= start {
                let slice = &s[start..=end];
                return serde_json::from_str::<Vec<CuePayload>>(slice).map_err(|e| {
                    TranslateError::InvalidResponse(format!("JSON parse error: {e}"))
                });
            }
        }
    }
    Err(TranslateError::InvalidResponse(
        "model did not return a JSON array".to_string(),
    ))
}

fn target_slug(target_language: &str) -> String {
    let slug: String = target_language
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        "translated".to_string()
    } else {
        trimmed.to_string()
    }
}

fn sleep_cancellable(secs: u64, cancel: &AtomicBool) -> bool {
    let steps = secs * 5; // 200ms slices
    for _ in 0..steps {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    cancel.load(Ordering::Relaxed)
}

fn translate_chunk(
    cfg: &TranslateConfig,
    chunk: &[SrtCue],
    cancel: &AtomicBool,
) -> Result<HashMap<usize, String>, TranslateError> {
    let base = cfg.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(TranslateError::MissingBaseUrl);
    }
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err(TranslateError::MissingModel);
    }
    let target = if cfg.target_language.trim().is_empty() {
        "Persian"
    } else {
        cfg.target_language.trim()
    };

    let payload: Vec<CuePayload> = chunk
        .iter()
        .map(|c| CuePayload {
            id: c.index,
            text: c.text.clone(),
        })
        .collect();
    let user_json = serde_json::to_string(&payload)
        .map_err(|e| TranslateError::InvalidResponse(e.to_string()))?;

    let system_prompt = format!(
        "You are a professional subtitle translator. Translate all subtitle cues into {target}. \
         Preserve natural phrasing, tone, and line breaks where appropriate, keeping subtitles concise. \
         Return ONLY a valid JSON array of objects with exact keys \"id\" (integer) and \"text\" (string), \
         matching every input \"id\" 1-to-1. Do not omit, merge, split, or reorder any cue. \
         Do not include markdown fences or extra text."
    );

    let body = serde_json::json!({
        "model": model,
        "temperature": 0.2,
        "stream": false,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_json }
        ]
    });

    let url = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };

    let body_str =
        serde_json::to_string(&body).map_err(|e| TranslateError::InvalidResponse(e.to_string()))?;

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into();

    let delays = [2_u64, 5, 10, 20];
    let mut last_err = String::new();
    for attempt in 0..=delays.len() {
        if cancel.load(Ordering::Relaxed) {
            return Err(TranslateError::Cancelled);
        }
        let mut req = agent
            .post(&url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("User-Agent", "RySRT/1.0.7");
        if !cfg.api_key.trim().is_empty() {
            req = req.header("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
        }

        match req.send(body_str.as_bytes()) {
            Ok(mut resp) => {
                let status = resp.status().as_u16();
                let resp_str = resp
                    .body_mut()
                    .read_to_string()
                    .map_err(|e| TranslateError::InvalidResponse(e.to_string()))?;
                eprintln!(
                    "[translate] attempt={} status={} body_len={} body_head={:?}",
                    attempt,
                    status,
                    resp_str.len(),
                    resp_str.chars().take(200).collect::<String>()
                );

                if (200..300).contains(&status) {
                    if resp_str.trim().is_empty() {
                        last_err = format!("empty response body from API (HTTP {status})");
                        if attempt < delays.len() {
                            if sleep_cancellable(delays[attempt], cancel) {
                                return Err(TranslateError::Cancelled);
                            }
                            continue;
                        }
                        return Err(TranslateError::InvalidResponse(last_err));
                    }
                    let val: serde_json::Value = serde_json::from_str(&resp_str)
                        .map_err(|e| TranslateError::InvalidResponse(e.to_string()))?;
                    let content = val
                        .get("choices")
                        .and_then(|c| c.get(0))
                        .and_then(|c| c.get("message"))
                        .and_then(|m| m.get("content"))
                        .and_then(|c| c.as_str())
                        .ok_or_else(|| {
                            TranslateError::InvalidResponse(format!(
                                "missing choices[0].message.content in response: {val}"
                            ))
                        })?;
                    let parsed = extract_json_array(content)?;
                    let mut map = HashMap::new();
                    for item in parsed {
                        map.insert(item.id, item.text);
                    }
                    return Ok(map);
                }

                last_err = if resp_str.trim().is_empty() {
                    format!("HTTP {status}")
                } else {
                    format!("HTTP {status}: {}", resp_str.trim())
                };
                if (status == 429 || status >= 500) && attempt < delays.len() {
                    if sleep_cancellable(delays[attempt], cancel) {
                        return Err(TranslateError::Cancelled);
                    }
                    continue;
                }
                return Err(TranslateError::Http(last_err));
            }
            Err(e) => {
                last_err = e.to_string();
                if attempt < delays.len() {
                    if sleep_cancellable(delays[attempt], cancel) {
                        return Err(TranslateError::Cancelled);
                    }
                    continue;
                }
                return Err(TranslateError::Http(last_err));
            }
        }
    }

    Err(TranslateError::Http(last_err))
}

/// Translates an `.srt` file in structured chunks and writes `<stem>.<lang>.srt`.
pub fn translate_srt_file<F>(
    srt_path: &Path,
    cfg: &TranslateConfig,
    on_progress: F,
) -> Result<TranslateResult, TranslateError>
where
    F: FnMut(usize, usize),
{
    translate_srt_file_controlled(srt_path, cfg, Arc::new(AtomicBool::new(false)), on_progress)
}

/// Translates an `.srt` file with cancellation support; writes no output if cancelled.
pub fn translate_srt_file_controlled<F>(
    srt_path: &Path,
    cfg: &TranslateConfig,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<TranslateResult, TranslateError>
where
    F: FnMut(usize, usize),
{
    let raw = fs::read_to_string(srt_path)?;
    let mut cues = parse_srt(&raw);
    if cues.is_empty() {
        return Err(TranslateError::EmptySrt);
    }

    let total = cues.len();
    let mut done = 0usize;
    on_progress(0, total);

    for (idx, chunk) in cues.chunks_mut(CHUNK_SIZE).enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(TranslateError::Cancelled);
        }
        if idx > 0 {
            for _ in 0..2 {
                if cancel.load(Ordering::Relaxed) {
                    return Err(TranslateError::Cancelled);
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
        let translated = translate_chunk(cfg, chunk, &cancel)?;
        if cancel.load(Ordering::Relaxed) {
            return Err(TranslateError::Cancelled);
        }
        for cue in chunk.iter_mut() {
            if let Some(t) = translated.get(&cue.index) {
                cue.text = t.trim().to_string();
            }
        }
        done += chunk.len();
        on_progress(done, total);
    }

    if cancel.load(Ordering::Relaxed) {
        return Err(TranslateError::Cancelled);
    }

    let stem = srt_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitles");
    let dir = srt_path.parent().unwrap_or_else(|| Path::new("."));
    let slug = target_slug(&cfg.target_language);
    let out_path = unused_name(&dir.join(format!("{stem}.{slug}.srt")), 1000);
    let rendered = render_srt_cues(&cues);
    write_atomic(&out_path, rendered.as_bytes())?;

    Ok(TranslateResult {
        output_path: out_path,
        cue_count: total,
    })
}

#[cfg(test)]
mod tests {
    use super::{extract_json_array, parse_srt, render_srt_cues};

    #[test]
    fn parse_and_render_srt_roundtrip() {
        let sample = "\u{feff}1\r\n00:00:00,000 --> 00:00:02,100\r\nHello world\r\n\r\n2\r\n00:00:02,500 --> 00:00:04,000\r\nLine one\r\nLine two\r\n";
        let cues = parse_srt(sample);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].index, 1);
        assert_eq!(cues[0].timestamp, "00:00:00,000 --> 00:00:02,100");
        assert_eq!(cues[0].text, "Hello world");
        assert_eq!(cues[1].text, "Line one\nLine two");
        let rendered = render_srt_cues(&cues);
        assert!(rendered.contains("00:00:00,000 --> 00:00:02,100\nHello world\n\n2\n"));
    }

    #[test]
    fn extract_json_array_strips_think_and_fences() {
        let raw = "<think>reasoning...</think>\n```json\n[{\"id\":1,\"text\":\"سلام\"},{\"id\":2,\"text\":\"دنیا\"}]\n```";
        let items = extract_json_array(raw).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, 1);
        assert_eq!(items[0].text, "سلام");
    }
}
