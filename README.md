<img src="assets/banner.png" alt="RySRT — Offline video & live voice subtitles, global dictation, and AI translation" width="100%">

<h1 align="center"><img src="assets/logo.png" width="36" alt="RySRT logo"> RySRT</h1>

<p align="center"><strong>Real-time offline subtitles from your microphone, fast video/audio transcription, global voice dictation, and chunked LLM subtitle translation.</strong><br>Native <strong>Rust + Slint</strong> desktop &amp; CLI app for Windows and Linux · powered by <a href="https://github.com/dkaraush/tinyasr">tinyasr</a></p>

<p align="center">
<img src="https://img.shields.io/badge/%E2%9A%A1-Real--time-FF4D6D" alt="Real-time: text appears while you speak">
<img src="https://img.shields.io/badge/Rust-native-orange" alt="Native Rust">
<img src="https://img.shields.io/badge/UI-Slint-7C5CFF" alt="Slint UI">
<img src="https://img.shields.io/badge/engine-tinyasr-blue" alt="tinyasr engine">
<img src="https://img.shields.io/badge/license-GPL--3.0--or--later-green" alt="GPL-3.0-or-later">
</p>

**English | [فارسی](README.fa.md)**

## Video walkthrough

[![Watch the RySRT demo and technology overview](https://img.youtube.com/vi/99ebFfxcE_I/hqdefault.jpg)](https://youtu.be/99ebFfxcE_I)

RySRT runs speech recognition **100% locally on your machine** using the native Rust [tinyasr](https://github.com/dkaraush/tinyasr) engine and [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) models (38+ offline language packs including Persian & English). Nothing leaves your computer during transcription or live dictation.

## Features

- **Media Transcription (Video & Audio):**
  - Drop any video or audio file (`MP4`, `MKV`, `MOV`, `WebM`, `MP3`, `WAV`, `M4A`, `OGG`, `FLAC`, and anything `ffmpeg` reads) with drag-over animation.
  - Export **`SRT`**, **`TXT`**, or **`SRT + TXT`** cleanly next to the source file.
  - Real-time progress, **Pause / Resume**, and **Cancel** (cancelling aborts cleanly without writing partial output files).
  - Embedded album art / video thumbnail preview with **`cpal` audio playback** and **live synchronized captions**.
- **Live Microphone & Global Voice Dictation:**
  - **Live Microphone view:** real-time transcript in a selectable `TextEdit` box, **Copy All** button, **Save SRT**, input-level meter, and multi-format `cpal` capture (`F32`, `I16`, `U16`, `I32`).
  - **Global Dictation Hotkey:** press your custom shortcut anywhere (`Sticky` toggle or `Hold` mode) — a floating bottom-center pill shows live speech as you talk, then copies to the **Clipboard** and pastes (`Ctrl+V`) into your focused window.
  - **System Tray:** closing the main window minimizes to the Windows system tray so global dictation stays ready in the background.
- **Chunked LLM Subtitle Translation:**
  - Configure any OpenAI-compatible API (`Base URL`, `API Token`, `Model`, `Target lang`) in **Settings** — works with cloud providers or local offline models like Ollama.
  - Choose your target language right on the main screen; once transcription finishes, the **Generate** button turns into **Translate → \<Language\>** (or drop an `.srt` file directly).
  - Preserves exact original timestamps, splits cues into small chunks, and automatically retries transient `429` / `5xx` / empty `200` responses.
- **Windows Explorer Right-Click Menu:**
  - Automatically registers a clean 2-item per-user context menu (`Generate subtitles` with a floating `CompactCardWindow` progress card using your Settings language, and `Open in RySRT`). Toggleable in **Settings**.
- **Models & Shared Storage:**
  - Download 38+ `TelegramMessenger/TinyASR` language packs + `silero_vad.onnx` with live download percentage across all model dropdowns, or import custom `.tzf` models.
  - Models are stored in `%LOCALAPPDATA%\RySRT\models` (Windows) or `$XDG_DATA_HOME/RySRT/models` (Linux) so portable updates never re-download models.
- **Glass UI, English & فارسی (RTL):**
  - Resizable frameless window with adjustable **Glass opacity**, **Dark / Light / System** themes, and full **English / فارسی** localization with RTL layout.

| Video & Subtitles | Settings (فارسی) |
| --- | --- |
| <img src="assets/screenshots/video-dark-en.png" alt="RySRT main view" width="100%"> | <img src="assets/screenshots/settings-dark-fa.png" alt="RySRT settings in Persian" width="100%"> |

| Models | Settings (Light) |
| --- | --- |
| <img src="assets/screenshots/models-dark-en.png" alt="RySRT models view" width="100%"> | <img src="assets/screenshots/settings-light-en.png" alt="RySRT settings light theme" width="100%"> |

## Install from a release

Download the latest release for **Windows x64** or **Linux x64** from [RySRT Releases](https://github.com/Ryan-PG/Ry-SRT/releases/latest).

| File | How to use it |
| --- | --- |
| `RySRT-Setup-<version>-windows-x64.exe` | Per-user Windows installer (no admin required) with Start menu shortcut and optional desktop icon & Explorer menu. |
| `RySRT-<version>-windows-x64-portable.zip` | Extract all files and run `rysrt.exe` (~21 MB standalone binary). Models are downloaded once to `%LOCALAPPDATA%\RySRT\models` and shared across updates. |
| `RySRT-<version>-linux-x64-portable.zip` | Extract and run `./rysrt` (`chmod +x rysrt` if needed). |
| `SHA256SUMS` | Verify integrity with `Get-FileHash <file> -Algorithm SHA256` (Windows) or `sha256sum -c SHA256SUMS` (Linux). |

> **Note:** `ffmpeg` is required on `PATH` (or beside the executable) for decoding video/audio files and extracting thumbnails.

## CLI & Automation

```sh
rysrt "Iceland.mp4"                                   # Open file directly in GUI
rysrt generate "Iceland.mp4" --language auto --format srt --compact
rysrt translate "Iceland.srt" --target Persian
rysrt status --json
rysrt status --watch --json
rysrt models list --json
rysrt shell install                                   # Register Windows Explorer menu (or: rysrt shell remove)
```

Full CLI and status schema documentation: [CLI contract](docs/integrations/rysrt-cli.md) · [Parity matrix](docs/redesign/parity.md) · [Measurements](docs/redesign/measurements.md)

## Settings Reference

| Group | Setting | Default | Notes |
| --- | --- | --- | --- |
| Appearance | Interface language | `English` | `English` or `فارسی` (full RTL). |
| | Theme | `dark` | `dark`, `light`, or `system`. |
| | Glass opacity | `86%` | `65%` – `100%` translucent backdrop. |
| Engine | Active model | `en-fa` | Any `TinyASR` pack or imported `.tzf`. |
| | CPU threads / Beam width | `2` / `4` | `1 · fast` or `4 · accurate`. |
| | Compact mode | `auto` | Floating progress card behavior. |
| Voice & Shell | Voice hotkey / mode | `Ctrl+Shift+Space` / `Sticky` | `Sticky` or `Hold` global dictation. |
| | Right-click menu / language | `On` / `Auto` | Per-user Explorer menu & default language. |
| Microphone | Input device / Mic model | `System default` / `Auto` | Multi-format `cpal` capture (`F32`/`I16`/`U16`/`I32`). |
| Translation | Base URL / Model / Target | OpenAI API / `gpt-4o-mini` / `Persian` | Any OpenAI-compatible endpoint (cloud or local Ollama). |

## Architecture

```mermaid
flowchart LR
  Media[Video / Audio] --> FFmpeg[FFmpeg 16 kHz PCM]
  FFmpeg --> Core[rysrt-core]
  Mic[Microphone via cpal] --> Core
  Models[TinyASR .tzf + Silero VAD] --> Core
  Core --> SRT[SRT / TXT Builder]
  SRT --> LLM[Chunked LLM Translator via ureq]
  Core --> UI[rysrt-app · Slint UI & CLI]
  Platform[rysrt-platform · Tray, Hotkeys, Shell, Clipboard] --> UI
```

| Crate / Path | Role |
| --- | --- |
| `crates/rysrt-core` | Engine (`tinyasr`), model catalog & downloader, media decode/playback, multi-format `cpal` recorder, SRT builder, chunked LLM translator, queue & settings. |
| `crates/rysrt-app` | Shared CLI + Slint desktop UI (`MainWindow`, `CompactCardWindow`, `CompactPillWindow`, `DictationOrbWindow`), i18n, and status snapshots. |
| `crates/rysrt-platform` | Windows/Linux shell integration, clipboard & `Ctrl+V` paste, global hotkeys, system tray, and DWM glass helpers. |
| `packaging/` | Windows Inno Setup (`installer.iss`), Linux `.deb` & Nautilus/Dolphin integrations. |
| `.github/workflows/` | `ci.yml` (fmt, tests, release build, smoke test) and `release.yml` (Windows & Linux portables + Windows installer). |

## Development

**Prerequisites:** Rust toolchain (`rustup`), `ffmpeg` on `PATH`, and on Linux: `libfontconfig1-dev libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev`.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --release -p rysrt
```

To publish a release, update `version` in `Cargo.toml` and push a matching `v<version>` tag; `.github/workflows/release.yml` builds, tests, optionally code-signs (`WINDOWS_CERTIFICATE` / `WINDOWS_CERTIFICATE_PASSWORD`), and publishes the GitHub Release.

## License

[tinyasr and its models are GPL-3.0-or-later](https://github.com/dkaraush/tinyasr/blob/main/LICENSE) · [Silero VAD is MIT](https://github.com/snakers4/silero-vad) · [Slint](https://slint.dev/) · [cpal](https://github.com/RustAudio/cpal) · [FFmpeg](https://ffmpeg.org/).
