# RySRT Feature Parity Matrix (Baseline v1.0.6 → Rust + Slint v1.0.7+)

This document inventories every capability from the legacy Python/PySide6/Streamlit codebase (`v1.0.6`) and its completed replacement in the native **Rust + Slint** application.

| Area | Legacy Behavior (`v1.0.6`) | Preserved Data / Config | Native Rust + Slint Implementation | Status |
|---|---|---|---|---|
| **Speech Engine** | `tinyasr_core.py` compiled `dkaraush/tinyasr` (`c-api` cdylib) via `ctypes`. | N/A | Direct Rust crate dependency (`vendor/tinyasr`) compiled into `rysrt` binary — zero runtime compilation. | **Done** |
| **Model Catalog & Source** | `tinyasr_core.py` (`CATALOG`: 13 packs). | `models/*.tzf`, `silero_vad.onnx` | Full `TelegramMessenger/TinyASR` catalog (38+ packs), atomic `.part` download, gzip unpack, magic-byte validation, live `%` in dropdowns, import & delete, shared `%LOCALAPPDATA%\RySRT\models`. | **Done** |
| **Media File Transcription** | `media_transcribe.py`, `rysrt/video.py`. | `<stem>.srt`, `<stem>.txt` | Streaming `ffmpeg` 16 kHz mono decode, `SRT` / `TXT` / `SRT + TXT` output selection, pause/resume/cancel (no file written on cancel), album art + `cpal` playback + live captions, drag-over animation. | **Done** |
| **Live Microphone & Global Dictation** | `tinyasr_core.py` (`Recorder`), `rysrt/app.py`. | `mic_device`, `mic_model`, `subtitles/` | Multi-format `cpal` (`F32`/`I16`/`U16`/`I32`) + selectable `TextEdit` transcript + Copy All + Save SRT; plus global hotkey dictation (Sticky/Hold), bottom-center live-text pill, clipboard + `Ctrl+V` paste, System Tray. | **Done** |
| **Subtitle Segmentation & Store** | `subtitle_srt.py` (`build_subtitles`, `render_srt`). | `srt/*` settings | Exact Rust port in `rysrt-core/src/srt.rs` with unit tests. | **Done** |
| **Settings & Persistence** | `QSettings` (Registry / INI). | Auto-migrated on first run | Versioned `settings.json` with atomic backup, glass opacity, custom hotkey, mic device/model, shell menu toggle/language, translation API config. | **Done** |
| **UI, Bilingual & Theme** | PySide6 (`en`/`fa`, RTL, dark/light). | `ui_language`, `ui_theme` | Slint UI with official `logo.png`/`logo.ico`, glass backdrop, resize handles, full English & فارسی RTL localization, dark/light/system themes. | **Done** |
| **Windows Shell Integration** | Installer-only / manual. | `HKCU\Software\Classes\SystemFileAssociations` | Auto-registered 2-item Explorer menu (`Generate subtitles` launching `CompactCardWindow` with Settings language, and `Open in RySRT`). | **Done** |
| **CLI & Diagnostics** | `--smoke-test`, `--paths`. | Exit codes, `status.json` | Full CLI (`generate`, `translate`, `status --json`, `status --watch --json`, `pause`, `resume`, `cancel`, `open-output`, `models list --json`, `shell`, `[file]`). | **Done** |
| **Subtitle Translation** | Not present in `v1.0.6`. | `translate_*` in `settings.json` | Chunked structured JSON translation via any OpenAI-compatible API (cloud or local Ollama), retry/backoff on 429/5xx/empty-200, UI `Translate → <lang>` button & `rysrt translate` CLI. | **Done** |
| **Legacy Python / Web UI** | `rysrt/*.py`, `tinyasr_streamlit.py`, `tests/*.py`. | Migrated to `settings.json` | Legacy Python app, Streamlit UI, and PyInstaller configs removed from repository; Rust workspace is the sole implementation. | **Removed** |
