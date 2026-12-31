use crate::srt::{SubtitleSettings, Word, build_subtitles, render_srt, unused_name, write_atomic};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

pub const SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, Clone)]
pub struct ProgressEvent {
    pub stage: String,
    pub fraction: f32,
    pub seconds_done: f64,
    pub seconds_total: f64,
}

#[derive(Debug, Clone)]
pub struct TranscribeResult {
    pub srt_path: PathBuf,
    pub txt_path: Option<PathBuf>,
    pub cue_count: usize,
    pub seconds_total: f64,
    pub complete: bool,
}

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("ffmpeg not found")]
    FfmpegMissing,
    #[error("decode failed: {0}")]
    Decode(String),
    #[error("engine error: {0}")]
    Engine(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join(if cfg!(windows) {
                "ffmpeg.exe"
            } else {
                "ffmpeg"
            });
            if bundled.is_file() {
                return Some(bundled);
            }
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        });
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn probe_duration(path: &Path, ffmpeg: &Path) -> Option<f64> {
    let ffprobe = ffmpeg.with_file_name(if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    });
    if !ffprobe.is_file() {
        return None;
    }
    let mut cmd = Command::new(ffprobe);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration",
        "-of",
        "default=noprint_wrappers=1:nokey=1",
    ])
    .arg(path)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
}

pub fn decode_audio_f32(path: &Path, ffmpeg: &Path) -> Result<Vec<f32>, MediaError> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args([
            "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn()?;
    let mut stdout = child.stdout.take().unwrap();
    let mut raw = Vec::new();
    stdout.read_to_end(&mut raw)?;
    let status = child.wait()?;
    if !status.success() {
        let mut err = String::new();
        if let Some(mut se) = child.stderr.take() {
            let _ = se.read_to_string(&mut err);
        }
        return Err(MediaError::Decode(
            err.lines()
                .last()
                .unwrap_or("ffmpeg decode error")
                .to_string(),
        ));
    }
    let mut samples = Vec::with_capacity(raw.len() / 4);
    for chunk in raw.chunks_exact(4) {
        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(samples)
}

pub fn extract_thumbnail(path: &Path, ffmpeg: &Path, out_png: &Path) -> bool {
    let run_ff = |args: &[&str]| -> bool {
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-nostdin", "-v", "error", "-y"]);
        for a in args {
            cmd.arg(a);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.status().is_ok_and(|s| s.success() && out_png.is_file())
    };
    let p_str = path.to_string_lossy();
    let o_str = out_png.to_string_lossy();
    // Try frame 0 / embedded album art first (works for MP3/M4A/FLAC cover art and short clips),
    // then fall back to seeking 1s for video files.
    run_ff(&[
        "-i",
        &p_str,
        "-an",
        "-vframes",
        "1",
        "-vf",
        "scale=640:-1",
        &o_str,
    ]) || run_ff(&[
        "-ss",
        "1",
        "-i",
        &p_str,
        "-an",
        "-frames:v",
        "1",
        "-vf",
        "scale=640:-1",
        &o_str,
    ])
}

#[derive(Debug, Clone)]
pub struct TimedCue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

pub fn transcribe_preview_cues<F>(
    media_path: &Path,
    model_path: &Path,
    vad_path: &Path,
    lang: &str,
    threads: usize,
    cancel: Arc<AtomicBool>,
    mut on_cue: F,
) -> Result<(), MediaError>
where
    F: FnMut(TimedCue),
{
    let ffmpeg = find_ffmpeg().ok_or(MediaError::FfmpegMissing)?;
    let samples = decode_audio_f32(media_path, &ffmpeg)?;
    let asr_bytes = std::fs::read(model_path)?;
    let vad_bytes = std::fs::read(vad_path)?;
    let mut models = tinyasr::Models::load(tinyasr::Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .map_err(|e| MediaError::Engine(e.to_string()))?;
    models.set_threads(threads.max(1));

    let chosen_lang = if lang.trim().is_empty() || lang.trim().eq_ignore_ascii_case("auto") {
        models
            .langs()
            .first()
            .map(|s| (*s).to_string())
            .ok_or_else(|| MediaError::Engine("model has no languages".into()))?
    } else {
        lang.to_string()
    };

    let mut tx =
        tinyasr::Transcription::new(&models, &chosen_lang, 1).map_err(MediaError::Engine)?;

    for chunk in samples.chunks(SAMPLE_RATE as usize * 4) {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        tx.push(chunk);
        while let Some(piece) = tx.next() {
            emit_piece_cues(piece, &mut on_cue);
        }
    }
    tx.finish();
    for piece in tx {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        emit_piece_cues(piece, &mut on_cue);
    }
    Ok(())
}

fn emit_piece_cues<F: FnMut(TimedCue)>(piece: Vec<tinyasr::Word>, on_cue: &mut F) {
    let words: Vec<Word> = piece
        .into_iter()
        .map(|w| Word {
            text: w.text,
            start: w.start as f64,
            end: w.end as f64,
            join: w.join,
        })
        .collect();
    if let Ok(subs) = build_subtitles(&words, &SubtitleSettings::default()) {
        for s in subs {
            on_cue(TimedCue {
                start: s.start,
                end: s.end,
                text: s.text(),
            });
        }
    }
}

pub struct AudioPlayer {
    paused: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    cursor: Arc<std::sync::atomic::AtomicUsize>,
    total_samples: usize,
    device_rate: u32,
}

impl AudioPlayer {
    pub fn start(samples_16k: Vec<f32>) -> Result<Self, MediaError> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use std::sync::atomic::AtomicUsize;

        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| MediaError::Engine("No audio output device found.".into()))?;
        let config = device
            .default_output_config()
            .map_err(|e| MediaError::Engine(e.to_string()))?;
        let dst_rate = config.sample_rate().0;
        let channels = config.channels() as usize;

        let resampled = crate::recorder::linear_resample(&samples_16k, SAMPLE_RATE, dst_rate);
        let total_samples = resampled.len();
        let data = Arc::new(resampled);
        let cursor = Arc::new(AtomicUsize::new(0));
        let paused = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(AtomicBool::new(false));

        let cur_c = cursor.clone();
        let pause_c = paused.clone();
        let stop_c = stopped.clone();
        let cur_loop = cursor.clone();
        let stop_loop = stopped.clone();

        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<(), MediaError>>(1);
        std::thread::spawn(move || {
            let stream_res = device.build_output_stream(
                &config.into(),
                move |out: &mut [f32], _| {
                    if stop_c.load(Ordering::Relaxed) || pause_c.load(Ordering::Relaxed) {
                        out.fill(0.0);
                        return;
                    }
                    let mut idx = cur_c.load(Ordering::Relaxed);
                    for frame in out.chunks_mut(channels.max(1)) {
                        let s = if idx < data.len() {
                            let v = data[idx];
                            idx += 1;
                            v
                        } else {
                            0.0
                        };
                        for ch in frame.iter_mut() {
                            *ch = s;
                        }
                    }
                    cur_c.store(idx, Ordering::Relaxed);
                },
                |_| {},
                None,
            );
            match stream_res {
                Ok(stream) => {
                    if let Err(e) = stream.play() {
                        let _ = tx.send(Err(MediaError::Engine(e.to_string())));
                        return;
                    }
                    let _ = tx.send(Ok(()));
                    while !stop_loop.load(Ordering::Relaxed)
                        && cur_loop.load(Ordering::Relaxed) < total_samples
                    {
                        std::thread::sleep(std::time::Duration::from_millis(80));
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(MediaError::Engine(e.to_string())));
                }
            }
        });

        rx.recv()
            .map_err(|_| MediaError::Engine("audio thread aborted".into()))??;

        Ok(Self {
            paused,
            stopped,
            cursor,
            total_samples,
            device_rate: dst_rate,
        })
    }

    pub fn toggle_pause(&self) -> bool {
        let next = !self.paused.load(Ordering::Relaxed);
        self.paused.store(next, Ordering::Relaxed);
        !next // returns is_playing
    }

    pub fn is_playing(&self) -> bool {
        !self.paused.load(Ordering::Relaxed)
            && !self.stopped.load(Ordering::Relaxed)
            && !self.is_finished()
    }

    pub fn is_finished(&self) -> bool {
        self.cursor.load(Ordering::Relaxed) >= self.total_samples
    }

    pub fn position_secs(&self) -> f64 {
        self.cursor.load(Ordering::Relaxed) as f64 / self.device_rate.max(1) as f64
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

pub fn extract_waveform(path: &Path, ffmpeg: &Path, bars: usize) -> Vec<f32> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args([
            "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "4000", "-f", "f32le", "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let Ok(out) = cmd.output() else {
        return vec![0.35; bars];
    };
    if !out.status.success() || out.stdout.len() < 4 {
        return vec![0.35; bars];
    }
    let total_samples = out.stdout.len() / 4;
    let step = (total_samples / bars.max(1)).max(1);
    let mut peaks = Vec::with_capacity(bars);
    let mut max_peak = 0.01_f32;
    for b in 0..bars {
        let start = b * step * 4;
        let end = ((b + 1) * step * 4).min(out.stdout.len());
        let mut p = 0.0_f32;
        for c in out.stdout[start..end].chunks_exact(4) {
            let v = f32::from_le_bytes([c[0], c[1], c[2], c[3]]).abs();
            if v > p {
                p = v;
            }
        }
        if p > max_peak {
            max_peak = p;
        }
        peaks.push(p);
    }
    peaks
        .into_iter()
        .map(|p| (p / max_peak).clamp(0.12, 0.96))
        .collect()
}

pub fn transcribe_file<F>(
    media_path: &Path,
    model_path: &Path,
    vad_path: &Path,
    lang: &str,
    beam: usize,
    threads: usize,
    subtitle_settings: &SubtitleSettings,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<TranscribeResult, MediaError>
where
    F: FnMut(ProgressEvent),
{
    transcribe_file_controlled(
        media_path,
        model_path,
        vad_path,
        lang,
        beam,
        threads,
        &settings_or_default(subtitle_settings),
        "SRT + TXT",
        cancel,
        Arc::new(AtomicBool::new(false)),
        &mut on_progress,
    )
}

fn settings_or_default(s: &SubtitleSettings) -> SubtitleSettings {
    s.clone()
}

/// Returns `(write_srt, write_txt)` for a user-facing output format string.
pub fn parse_output_format(format: &str) -> (bool, bool) {
    match format.trim().to_ascii_uppercase().as_str() {
        "TXT" => (false, true),
        "SRT + TXT" | "SRT+TXT" | "BOTH" => (true, true),
        _ => (true, false),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn transcribe_file_controlled<F>(
    media_path: &Path,
    model_path: &Path,
    vad_path: &Path,
    lang: &str,
    beam: usize,
    threads: usize,
    subtitle_settings: &SubtitleSettings,
    output_format: &str,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    on_progress: &mut F,
) -> Result<TranscribeResult, MediaError>
where
    F: FnMut(ProgressEvent),
{
    let ffmpeg = find_ffmpeg().ok_or(MediaError::FfmpegMissing)?;
    let probed_total = probe_duration(media_path, &ffmpeg).unwrap_or(0.0);

    on_progress(ProgressEvent {
        stage: "Loading model".to_string(),
        fraction: 0.02,
        seconds_done: 0.0,
        seconds_total: probed_total,
    });

    let asr_bytes = std::fs::read(model_path)?;
    let vad_bytes = std::fs::read(vad_path)?;
    let mut models = tinyasr::Models::load(tinyasr::Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .map_err(|e| MediaError::Engine(e.to_string()))?;
    models.set_threads(threads.max(1));

    let chosen_lang = if lang.trim().is_empty() || lang.trim().eq_ignore_ascii_case("auto") {
        models
            .langs()
            .first()
            .map(|s| (*s).to_string())
            .ok_or_else(|| MediaError::Engine("model has no languages".into()))?
    } else {
        lang.to_string()
    };

    let mut tx = tinyasr::Transcription::new(&models, &chosen_lang, beam.max(1))
        .map_err(MediaError::Engine)?;

    let mut cmd = Command::new(&ffmpeg);
    cmd.args(["-nostdin", "-v", "error", "-i"])
        .arg(media_path)
        .args([
            "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn()?;
    let mut stdout = child.stdout.take().unwrap();

    let mut buf = vec![0u8; SAMPLE_RATE as usize * 4 * 4]; // 4-second streaming chunks
    let mut total_samples: usize = 0;
    let mut committed: Vec<Word> = Vec::new();
    let mut complete = true;

    loop {
        while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
            on_progress(ProgressEvent {
                stage: "Paused".to_string(),
                fraction: if probed_total > 0.0 {
                    ((total_samples as f64 / SAMPLE_RATE as f64) / probed_total).clamp(0.02, 0.99)
                        as f32
                } else {
                    0.5
                },
                seconds_done: total_samples as f64 / SAMPLE_RATE as f64,
                seconds_total: probed_total,
            });
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        if cancel.load(Ordering::Relaxed) {
            complete = false;
            let _ = child.kill();
            break;
        }
        let n = stdout.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let valid_bytes = n - (n % 4);
        let mut samples = Vec::with_capacity(valid_bytes / 4);
        for c in buf[..valid_bytes].chunks_exact(4) {
            samples.push(f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        }
        total_samples += samples.len();
        tx.push(&samples);
        while let Some(piece) = tx.next() {
            for w in piece {
                committed.push(Word {
                    text: w.text,
                    start: w.start as f64,
                    end: w.end as f64,
                    join: w.join,
                });
            }
        }
        let done_secs = total_samples as f64 / SAMPLE_RATE as f64;
        let denom = probed_total.max(done_secs).max(0.1);
        on_progress(ProgressEvent {
            stage: "Transcribing".to_string(),
            fraction: (done_secs / denom).clamp(0.05, 0.95) as f32,
            seconds_done: done_secs,
            seconds_total: denom,
        });
    }

    let status = child.wait()?;
    if complete && !status.success() {
        let mut err = String::new();
        if let Some(mut se) = child.stderr.take() {
            let _ = se.read_to_string(&mut err);
        }
        return Err(MediaError::Decode(
            err.lines()
                .last()
                .unwrap_or("ffmpeg decode error")
                .to_string(),
        ));
    }

    let total_secs = (total_samples as f64 / SAMPLE_RATE as f64).max(probed_total);
    let stem = media_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitles");
    let dir = media_path.parent().unwrap_or_else(|| Path::new("."));
    let srt_path = unused_name(&dir.join(format!("{stem}.srt")), 1000);

    if !complete || cancel.load(Ordering::Relaxed) {
        on_progress(ProgressEvent {
            stage: "Cancelled".to_string(),
            fraction: 1.0,
            seconds_done: total_secs,
            seconds_total: total_secs,
        });
        return Ok(TranscribeResult {
            srt_path,
            txt_path: None,
            cue_count: 0,
            seconds_total: total_secs,
            complete: false,
        });
    }

    tx.finish();
    for piece in tx {
        if cancel.load(Ordering::Relaxed) {
            on_progress(ProgressEvent {
                stage: "Cancelled".to_string(),
                fraction: 1.0,
                seconds_done: total_secs,
                seconds_total: total_secs,
            });
            return Ok(TranscribeResult {
                srt_path,
                txt_path: None,
                cue_count: 0,
                seconds_total: total_secs,
                complete: false,
            });
        }
        for w in piece {
            committed.push(Word {
                text: w.text,
                start: w.start as f64,
                end: w.end as f64,
                join: w.join,
            });
        }
    }

    let (want_srt, want_txt) = parse_output_format(output_format);
    let subtitles = build_subtitles(&committed, subtitle_settings)
        .map_err(|e| MediaError::Engine(e.to_string()))?;

    let mut txt_path = None;
    if !subtitles.is_empty() {
        if want_srt {
            let srt_str = render_srt(&subtitles);
            write_atomic(&srt_path, srt_str.as_bytes())?;
        }
        if want_txt {
            let text_out =
                crate::srt::words_text(committed.iter().map(|w| (w.text.as_str(), w.join)));
            let base_txt = if want_srt {
                srt_path.with_extension("txt")
            } else {
                dir.join(format!("{stem}.txt"))
            };
            let tp = unused_name(&base_txt, 1000);
            write_atomic(&tp, text_out.as_bytes())?;
            txt_path = Some(tp);
        }
    }

    on_progress(ProgressEvent {
        stage: if complete { "Done" } else { "Cancelled" }.to_string(),
        fraction: 1.0,
        seconds_done: total_secs,
        seconds_total: total_secs,
    });

    Ok(TranscribeResult {
        srt_path,
        txt_path,
        cue_count: subtitles.len(),
        seconds_total: total_secs,
        complete,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_output_format;

    #[test]
    fn parse_output_format_handles_all_variants() {
        assert_eq!(parse_output_format("SRT"), (true, false));
        assert_eq!(parse_output_format("srt"), (true, false));
        assert_eq!(parse_output_format("TXT"), (false, true));
        assert_eq!(parse_output_format("txt"), (false, true));
        assert_eq!(parse_output_format("SRT + TXT"), (true, true));
        assert_eq!(parse_output_format("srt+txt"), (true, true));
        assert_eq!(parse_output_format("both"), (true, true));
    }
}
