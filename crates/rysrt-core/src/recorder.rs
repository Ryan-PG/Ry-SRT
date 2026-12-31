use crate::srt::{SubtitleSettings, Word, build_subtitles, render_srt, write_atomic};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct MicSnapshot {
    pub running: bool,
    pub state: String,
    pub committed_text: String,
    pub partial_text: String,
    pub cue_count: usize,
    pub elapsed_secs: f64,
    pub level: f32,
    pub srt_path: Option<PathBuf>,
    pub error: Option<String>,
}

pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    devices.filter_map(|d| d.name().ok()).collect()
}

pub fn linear_resample(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src_rate == dst_rate || input.is_empty() {
        return input.to_vec();
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = input[idx];
        let s1 = input.get(idx + 1).copied().unwrap_or(s0);
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

pub struct MicRecorder {
    stop_flag: Arc<AtomicBool>,
    snapshot: Arc<Mutex<MicSnapshot>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl MicRecorder {
    pub fn start(
        model_path: PathBuf,
        vad_path: PathBuf,
        lang: String,
        beam: usize,
        threads: usize,
        device_name: String,
        out_dir: PathBuf,
        sub_settings: SubtitleSettings,
    ) -> Result<Self, String> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let snapshot = Arc::new(Mutex::new(MicSnapshot {
            running: true,
            state: "Loading model".into(),
            ..Default::default()
        }));

        let stop_c = stop_flag.clone();
        let snap_c = snapshot.clone();
        let handle = std::thread::spawn(move || {
            let res = run_mic_loop(
                model_path,
                vad_path,
                lang,
                beam,
                threads,
                device_name,
                out_dir,
                sub_settings,
                stop_c,
                snap_c.clone(),
            );
            let mut g = snap_c.lock().unwrap();
            g.running = false;
            if let Err(e) = res {
                g.state = "Error".into();
                g.error = Some(e);
            } else {
                g.state = "Stopped".into();
            }
        });

        Ok(Self {
            stop_flag,
            snapshot,
            handle: Some(handle),
        })
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }

    pub fn snapshot(&self) -> MicSnapshot {
        self.snapshot.lock().unwrap().clone()
    }
}

#[allow(clippy::too_many_arguments)]
fn run_mic_loop(
    model_path: PathBuf,
    vad_path: PathBuf,
    lang: String,
    beam: usize,
    threads: usize,
    device_name: String,
    out_dir: PathBuf,
    sub_settings: SubtitleSettings,
    stop_flag: Arc<AtomicBool>,
    snapshot: Arc<Mutex<MicSnapshot>>,
) -> Result<(), String> {
    let asr_bytes = std::fs::read(&model_path)
        .map_err(|e| format!("Missing model ({}): {e}", model_path.display()))?;
    let vad_bytes = std::fs::read(&vad_path)
        .map_err(|e| format!("Missing VAD ({}): {e}", vad_path.display()))?;
    let mut models = tinyasr::Models::load(tinyasr::Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .map_err(|e| e.to_string())?;
    models.set_threads(threads.max(1));

    let chosen_lang = if lang.trim().is_empty() || lang.trim().eq_ignore_ascii_case("auto") {
        models
            .langs()
            .first()
            .map(|s| (*s).to_string())
            .ok_or_else(|| "model has no languages".to_string())?
    } else {
        lang.trim().to_string()
    };

    let mut session = tinyasr::Session::new(
        &models,
        &chosen_lang,
        tinyasr::Options {
            beam: beam.max(1),
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;

    let host = cpal::default_host();
    let device = if device_name.is_empty() {
        host.default_input_device()
    } else {
        host.input_devices()
            .ok()
            .and_then(|mut ds| ds.find(|d| d.name().ok().as_deref() == Some(&device_name)))
            .or_else(|| host.default_input_device())
    }
    .ok_or_else(|| "No microphone device found.".to_string())?;

    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let src_rate = config.sample_rate().0;
    let channels = config.channels() as usize;
    let sample_format = config.sample_format();
    let stream_cfg: cpal::StreamConfig = config.into();
    let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(64);

    fn forward_samples<T: Copy>(
        data: &[T],
        channels: usize,
        to_f32: impl Fn(T) -> f32,
        snap_lvl: &Arc<Mutex<MicSnapshot>>,
        tx: &mpsc::SyncSender<Vec<f32>>,
    ) {
        let ch = channels.max(1);
        let mut mono = Vec::with_capacity(data.len() / ch);
        let mut peak = 0.0_f32;
        for frame in data.chunks(ch) {
            let mut sum = 0.0_f32;
            for &sample in frame {
                sum += to_f32(sample);
            }
            let s = sum / frame.len() as f32;
            peak = peak.max(s.abs());
            mono.push(s);
        }
        if let Ok(mut g) = snap_lvl.try_lock() {
            g.level = peak.max(g.level * 0.8);
        }
        let _ = tx.try_send(mono);
    }

    let snap_lvl = snapshot.clone();
    let stream = match sample_format {
        cpal::SampleFormat::F32 => {
            let tx_c = tx.clone();
            device.build_input_stream(
                &stream_cfg,
                move |data: &[f32], _| forward_samples(data, channels, |s| s, &snap_lvl, &tx_c),
                |_| {},
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let tx_c = tx.clone();
            device.build_input_stream(
                &stream_cfg,
                move |data: &[i16], _| {
                    forward_samples(data, channels, |s| s as f32 / 32768.0, &snap_lvl, &tx_c)
                },
                |_| {},
                None,
            )
        }
        cpal::SampleFormat::U16 => {
            let tx_c = tx.clone();
            device.build_input_stream(
                &stream_cfg,
                move |data: &[u16], _| {
                    forward_samples(
                        data,
                        channels,
                        |s| (s as f32 - 32768.0) / 32768.0,
                        &snap_lvl,
                        &tx_c,
                    )
                },
                |_| {},
                None,
            )
        }
        cpal::SampleFormat::I32 => {
            let tx_c = tx.clone();
            device.build_input_stream(
                &stream_cfg,
                move |data: &[i32], _| {
                    forward_samples(
                        data,
                        channels,
                        |s| s as f32 / 2147483648.0,
                        &snap_lvl,
                        &tx_c,
                    )
                },
                |_| {},
                None,
            )
        }
        other => return Err(format!("Unsupported microphone sample format: {other:?}")),
    }
    .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    {
        let mut g = snapshot.lock().unwrap();
        g.state = "Listening".into();
    }

    let started = Instant::now();
    let mut committed: Vec<Word> = Vec::new();
    let srt_path = out_dir.join(format!("mic_{}.srt", std::process::id()));

    while !stop_flag.load(Ordering::Relaxed) {
        if let Ok(chunk) = rx.recv_timeout(Duration::from_millis(100)) {
            let resampled = linear_resample(&chunk, src_rate, 16_000);
            let events = session.push(&resampled);
            apply_events(
                &events,
                &mut committed,
                &snapshot,
                &sub_settings,
                &srt_path,
                started.elapsed().as_secs_f64(),
            );
        } else {
            let mut g = snapshot.lock().unwrap();
            g.elapsed_secs = started.elapsed().as_secs_f64();
        }
    }

    drop(stream);
    let events = session.finish();
    apply_events(
        &events,
        &mut committed,
        &snapshot,
        &sub_settings,
        &srt_path,
        started.elapsed().as_secs_f64(),
    );
    Ok(())
}

fn apply_events(
    events: &[tinyasr::Event],
    committed: &mut Vec<Word>,
    snapshot: &Arc<Mutex<MicSnapshot>>,
    sub_settings: &SubtitleSettings,
    srt_path: &PathBuf,
    elapsed: f64,
) {
    let mut partial = String::new();
    let mut changed = false;
    for ev in events {
        match ev {
            tinyasr::Event::Commit(words) => {
                for w in words {
                    committed.push(Word {
                        text: w.text.clone(),
                        start: w.start as f64,
                        end: w.end as f64,
                        join: w.join,
                    });
                }
                changed = true;
            }
            tinyasr::Event::Partial { open, tail } => {
                partial = crate::srt::words_text(
                    open.iter()
                        .chain(tail.iter())
                        .map(|w| (w.text.as_str(), w.join)),
                );
            }
            _ => {}
        }
    }
    let subs = build_subtitles(committed, sub_settings).unwrap_or_default();
    if changed && !subs.is_empty() {
        let _ = write_atomic(srt_path, render_srt(&subs).as_bytes());
    }
    let mut g = snapshot.lock().unwrap();
    g.elapsed_secs = elapsed;
    g.committed_text = crate::srt::words_text(committed.iter().map(|w| (w.text.as_str(), w.join)));
    if !partial.is_empty() {
        g.partial_text = partial;
    } else if changed {
        g.partial_text.clear();
    }
    g.cue_count = subs.len();
    if !subs.is_empty() {
        g.srt_path = Some(srt_path.clone());
    }
}
