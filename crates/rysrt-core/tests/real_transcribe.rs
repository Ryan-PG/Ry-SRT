use rysrt_core::media::transcribe_file;
use rysrt_core::models::{SILERO_VAD_NAME, fetch_model};
use rysrt_core::srt::SubtitleSettings;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[test]
#[ignore = "downloads model from HuggingFace and runs real tinyasr inference"]
fn real_tinyasr_transcription_produces_srt() {
    let local_app = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target"));
    let models_dir = local_app.join("RySRT").join("models");

    let model_path = fetch_model(&models_dir, "en-fa.tzf", |frac, msg| {
        if frac == 1.0 {
            eprintln!("Model: {msg}");
        }
    })
    .expect("download en-fa.tzf");

    let vad_path = fetch_model(&models_dir, SILERO_VAD_NAME, |frac, msg| {
        if frac == 1.0 {
            eprintln!("VAD: {msg}");
        }
    })
    .expect("download silero_vad.onnx");

    let wav_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("smoke_speech.wav");
    assert!(wav_path.is_file(), "missing {}", wav_path.display());

    let cancel = Arc::new(AtomicBool::new(false));
    let mut events = Vec::new();
    let res = transcribe_file(
        &wav_path,
        &model_path,
        &vad_path,
        "en",
        4,
        2,
        &SubtitleSettings::default(),
        cancel,
        |ev| {
            eprintln!(
                "Progress: {} {:.0}% ({:.1}s / {:.1}s)",
                ev.stage,
                ev.fraction * 100.0,
                ev.seconds_done,
                ev.seconds_total
            );
            events.push(ev);
        },
    )
    .expect("transcribe_file");

    assert!(res.complete);
    assert!(res.cue_count >= 1, "expected at least 1 subtitle cue");
    assert!(
        res.srt_path.is_file(),
        "expected SRT file at {}",
        res.srt_path.display()
    );
    let srt_content = std::fs::read_to_string(&res.srt_path).expect("read srt");
    eprintln!(
        "--- Generated SRT ({}) ---\n{}",
        res.srt_path.display(),
        srt_content
    );
    assert!(srt_content.contains("-->"));
}
