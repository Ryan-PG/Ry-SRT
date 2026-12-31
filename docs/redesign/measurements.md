# RySRT Redesign Measurements & Acceptance Matrix

**Test Environment:** Windows 11 x64, Rust (`cargo`), Slint (`winit-software` renderer), `tinyasr` (`0.1.0` vendored), `ffmpeg` available.

## Size & Performance Measurements

| Metric | Target | Measured (Windows 11 x64) | Notes |
|---|---|---|---|
| Release executable (`rysrt.exe`, stripped, thin LTO) | ~20 MiB | `21.46 MiB` | Includes `tinyasr`, `slint` software renderer + `parley`/`icu` RTL shaping, `cpal`, `rfd`, `ureq`+`rustls`/`aws-lc-rs`, embedded `Vazirmatn` fonts, and `logo.png`/`logo.ico`. |
| Portable ZIP (`RySRT-1.0.7-windows-x64-portable.zip`) | < 10 MiB | `9.54 MiB` | Lightweight download. Models (`en-fa.tzf` 33.0 MiB unpacked, `silero_vad.onnx` 1.8 MiB) are downloaded once to `%LOCALAPPDATA%\RySRT\models` and shared across portable updates. |
| Idle RAM (`winit-software`, settled) | < 40 MiB | `37.34 MiB` WorkingSet / `9.74 MiB` PrivateBytes | Meets < 40 MiB target (vs `135.62 MiB` WorkingSet with `femtovg` OpenGL). |
| Smoke test (`--smoke-test`, 150 ms timer) | < 1.2 s | `~1,043 ms` total process lifetime | ~890 ms cold start to exit. |
| Idle CPU (5 s settled) | Near zero | `0.234 s` total CPU time | Zero active background workers when idle. |
| Linux x86_64 binary / CI | CI | Built & smoke-tested in `ci.yml` / `release.yml` | Runs on `ubuntu-latest` / `ubuntu-22.04` with `SLINT_BACKEND=winit-software`. |

## Acceptance Test Matrix

| Check | Status | Evidence / Command |
|---|---|---|
| Feature parity | **PASS** | `docs/redesign/parity.md`; legacy Python/PySide6/Streamlit removed. |
| Local transcription (`en-fa` + `silero_vad.onnx`) | **PASS** | `cargo test --workspace` + `rysrt.exe generate <file> --format srt\|txt\|srt+txt` → valid `.srt` / `.txt`; Cancel aborts cleanly with no partial file output. |
| Chunked LLM Translation | **PASS** | OpenAI-compatible API (`Base URL`, `API Token`, `Model`, `Target lang`), HTTP 429/5xx/empty-200 retry backoff, `Translate` button & `rysrt translate` CLI. |
| Global Dictation & Live Mic | **PASS** | Bottom-center `DictationOrbWindow` pill with live text, Sticky/Hold hotkey, clipboard + `Ctrl+V` paste, selectable `TextEdit` mic transcript + Copy All, multi-format `cpal` capture (`F32`/`I16`/`U16`/`I32`). |
| Models (`TelegramMessenger/TinyASR`) | **PASS** | Real download of `.tzf` & `silero_vad.onnx`, live `%` in all model dropdowns, magic-byte validation, import/delete/activate in UI. |
| Queue & crash recovery | **PASS** | `queue::tests::test_queue_recovery_marks_interrupted`, `status::tests::test_stale_active_recovers_to_interrupted`. |
| UI, Glass, RTL & Themes | **PASS** | `docs/redesign/screenshots/phase3-*.png`, official `logo.png`/`logo.ico`, glass opacity control, full English/Persian RTL localization. |
| Windows Explorer Shell | **PASS** | Auto-registered 2-item context menu (`Generate subtitles` with configurable Settings language + `CompactCardWindow`, and `Open in RySRT`). |
| Integration (`status --json`, CLI) | **PASS** | `rysrt.exe --version`, `status --json`, `models list --json`, `generate`, `translate`, `shell` verified. |
| Packaging (Portable ZIP & Inno Setup) | **PASS** | Portable ZIP (`9.54 MiB`) + `packaging/installer.iss` (`ISCC.exe`) in `.github/workflows/release.yml`. |
