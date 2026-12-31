<img src="assets/banner.png" alt="RySRT — real-time offline subtitles for your microphone, faster than real time" width="100%">

<h1 align="center"><img src="assets/logo.png" width="36" alt="RySRT logo"> RySRT</h1>

<p align="center"><strong>Real-time offline subtitles from your microphone: the text appears as you speak, and recorded files are transcribed faster than real time.</strong><br>Desktop packages for Windows and Linux · macOS from source · plus a Streamlit web UI · powered by <a href="https://github.com/dkaraush/tinyasr">tinyasr</a></p>

<p align="center">
<img src="https://img.shields.io/badge/%E2%9A%A1-Real--time-FF4D6D" alt="Real-time: text appears while you speak">
<img src="https://img.shields.io/badge/Python-3.10%2B-blue" alt="Python 3.10+">
<img src="https://img.shields.io/badge/UI-PySide6%20%C2%B7%20Streamlit-7C5CFF" alt="PySide6 and Streamlit">
<img src="https://img.shields.io/badge/engine-native%20Rust-orange" alt="Native Rust engine">
<img src="https://img.shields.io/badge/license-tinyasr%20GPL--3.0--or--later-green" alt="GPL-3.0-or-later">
</p>

**English | [فارسی](README.fa.md)**

## Native Desktop Redesign (Rust + Slint)

RySRT now includes a native **Rust + Slint** desktop & CLI application (`rysrt`) powered directly by [tinyasr](https://github.com/dkaraush/tinyasr) and the [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) model catalog (38+ offline language packs including Persian & English).

- **Highlights:**
  - **Output formats:** Export `SRT`, `TXT`, or `SRT + TXT`.
  - **Global Voice Dictation:** Custom hotkey with **Sticky** / **Hold** modes and target window focus lock, plus **System Tray** background mode.
  - **Media Preview & Glass UI:** Drag-and-drop animation, embedded album art with live captions during playback, and configurable glass opacity.
  - **Windows Right-Click Menu:** Automatically registers the Explorer context menu (configurable in **Settings → Right-click menu**).
- **Screenshots:** [Selected](docs/redesign/screenshots/phase3-selected.png) · [Persian RTL](docs/redesign/screenshots/phase3-fa-rtl.png) · [Light theme](docs/redesign/screenshots/phase3-light.png) · [Compact card](docs/redesign/screenshots/phase3-compact-card.png)
- **CLI & Automation:**
  ```sh
  rysrt generate "Iceland.mp4" --language auto --format srt
  rysrt status --json
  rysrt models list --json
  rysrt shell install   # Windows per-user Explorer context menu (reversible via: rysrt shell remove)
  ```
- **Portable & Offline:** Settings and downloaded models are stored in `%LOCALAPPDATA%\RySRT` (Windows) or `$XDG_DATA_HOME/RySRT` (Linux) so models are shared across portable updates. Once a model is downloaded, transcription works 100% offline.
- **Developer build & docs:** `cargo test --workspace` · `cargo build --release -p rysrt` · [Parity matrix](docs/redesign/parity.md) · [CLI contract](docs/integrations/rysrt-cli.md) · [Measurements](docs/redesign/measurements.md)

## Video walkthrough

[![Watch the RySRT demo and technology overview](https://img.youtube.com/vi/99ebFfxcE_I/hqdefault.jpg)](https://youtu.be/99ebFfxcE_I)

RySRT listens to your microphone, transcribes it **live on your own machine** and turns the result into a subtitled `.srt` file and a `.txt` transcript. **It is real-time**: the text and the subtitle file are produced *while you speak*, not after you stop. **And it is very fast**: the native engine is quicker than real time by a wide margin, so it keeps up with speech and reads a recorded file in a fraction of its length. Nothing is sent to a cloud service. Audio is resampled to 16 kHz and streamed to a native Rust engine ([tinyasr](https://github.com/dkaraush/tinyasr)) through `ctypes`.

## Features

- **Record page** — live transcript (bright text is final, dim text is provisional), live subtitle list, input-level meter, elapsed time and inference speed, one big record/stop button (`Ctrl+R`).
- **Subtitles while you speak** — the SRT file is written to disk during the recording, atomically and at a configurable interval, and finalized when you stop or if something fails.
- **Video page** — drop a video or audio file and get its `.srt` and `.txt`, with live progress and the subtitles appearing while the file is read, far faster than real time.
- **Models page** — download any official tinyasr model with a progress bar; delete models you no longer need. From a release the engine is already there; from source, build it here too.
- **Project links** — *Project on GitHub* and *Report a problem* in the side panel open the repository and its issue list in the browser.
- **Settings page** — recognition (model, language, microphone, threads, beam width, low CPU), subtitle segmentation with a live preview, output folder, theme and language. Everything applies instantly and is remembered.
- **English and فارسی** — the whole interface switches language and flips to a right-to-left layout; dark and light themes.
- **Web UI** — Streamlit supports microphone recording, subtitle preview, and SRT and transcript downloads.

| Record | Settings (فارسی) |
| --- | --- |
| <img src="assets/screenshots/record-dark-en.png" alt="RySRT record page" width="100%"> | <img src="assets/screenshots/settings-dark-fa.png" alt="RySRT settings page in Persian" width="100%"> |

| Models | Settings (light) |
| --- | --- |
| <img src="assets/screenshots/models-dark-en.png" alt="RySRT models page" width="100%"> | <img src="assets/screenshots/settings-light-en.png" alt="RySRT settings page, light theme" width="100%"> |

## Install from a release

Download the current desktop release for **Windows x64** or **Linux x64**. The Windows installer and both portable ZIPs include the native engine, FFmpeg, the Persian/English model (`en-fa`) and Silero VAD. You can record or transcribe a file offline on the first launch. Download additional languages from **Models**. [RySRT releases](https://github.com/Ryan-PG/Ry-SRT/releases/latest)

| File | How to use it |
| --- | --- |
| `RySRT-Setup-<version>-windows-x64.exe` | Installs for the current Windows user and adds a Start menu entry and an optional desktop shortcut. Administrator access is unnecessary. |
| `RySRT-<version>-windows-x64-portable.zip` | Choose **Extract All**, then run `RySRT.exe` from the extracted folder. If Windows starts the executable from inside the ZIP, RySRT opens **Models** with an extraction message. |
| `RySRT-<version>-linux-x64-portable.zip` | Extract and run `./RySRT` on Ubuntu 22.04 x64 or a compatible newer distribution. If the extractor drops the executable bit, run `chmod +x RySRT`. |
| `rysrt-<version>-py3-none-any.whl` | Install with `python -m pip install <downloaded-wheel-file>` on Python 3.10+ and run `rysrt`. Follow the engine and model setup below. |
| `SHA256SUMS` | Compare the listed hash with `Get-FileHash <file> -Algorithm SHA256` on Windows or run `sha256sum -c SHA256SUMS` on Linux. |

The Windows files in v1.0.5 are unsigned, so SmartScreen may show a prompt on launch. [v1.0.5 release notes](https://github.com/Ryan-PG/Ry-SRT/releases/tag/v1.0.5)

On Debian/Ubuntu, install the Qt and audio libraries if needed with `sudo apt install libegl1 libgl1 libxkbcommon0 libfontconfig1 libxcb-cursor0 libportaudio2`. For macOS, use the source instructions below.

Keep the bundled engine and model files in the extracted or installed folder. RySRT stores additional models and default recording subtitles in `tinyasr_data` beside the executable when its folder is writable. If the folder is read-only, RySRT uses `%LOCALAPPDATA%/RySRT/tinyasr_data` on Windows or `$XDG_DATA_HOME/RySRT/tinyasr_data` on Linux (defaults to `~/.local/share/RySRT/tinyasr_data`). **Models** shows the paths in use.

## Run the desktop app from source

You need **Python 3.10 or later** (3.11 is what this was developed on) and a microphone.

### Windows

```powershell
py -3.11 -m venv .venv
.venv\Scripts\python -m pip install -r requirements.txt
.venv\Scripts\python -m rysrt
```

Run these commands inside the project folder. Or simply double-click **`run_rysrt.bat`**: it creates `.venv`, installs the requirements and starts the app. The first install downloads Qt for Python (PySide6, a few hundred MB), so it takes a while on a slow connection.

### Linux

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
./run_rysrt.sh          # or: .venv/bin/python -m rysrt
```

If the window does not open, install Qt's system libraries (for example `sudo apt install libegl1 libgl1 libxkbcommon0 libfontconfig1` on Debian/Ubuntu) and PortAudio (`libportaudio2`).

### macOS

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python -m rysrt
```

Grant the terminal (or the app) permission to use the microphone in **System Settings → Privacy & Security → Microphone**.

### Standalone executable (no Python needed)

```powershell
.venv\Scripts\python -m pip install pyinstaller
.venv\Scripts\python -m PyInstaller rysrt.spec
dist\RySRT.exe
```

PyInstaller packages the desktop app and FFmpeg into `dist/RySRT.exe` on Windows or `dist/RySRT` on Linux and macOS. Set up the engine and speech model below before using this local build.

### Engine and model setup for source and wheel installs

For a source or wheel installation, open **Models** to prepare the engine and a speech model.

1. **Build the native engine** (not needed from a release). This downloads the [tinyasr source](https://github.com/dkaraush/tinyasr), switches its library target to `cdylib` and runs `cargo build --release --features c-api`. It needs:
   - **Git**
   - **Rust** (install from <https://rustup.rs/>)
   - a **C linker** — on Windows, the *Desktop development with C++* workload of Visual Studio Community or the [C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

   It takes several minutes the first time. The result is `tinyasr_data/engine-src/target/release/tinyasr.dll` (or `libtinyasr.so` / `libtinyasr.dylib`).
2. **Download a model.** Pick one from the list; `en-fa` understands Persian and English. Each download also fetches `silero_vad.onnx`, which every model needs. Files go to `tinyasr_data/models/`.

Instead of building, you can place a compatible self-built library at the path shown on the Models page. Check its source and architecture first.

## Using the app

1. Open **Settings** and choose the recognition language, the microphone, CPU threads and the beam width (1 is faster, 4 is more accurate).
2. If you want to change how cues are split, adjust **Subtitles** and check the preview.
3. Go to **Record** and press the record button (or `Ctrl+R`). Speak.
4. Press the button again to stop. The last words are finalized and written.
5. **Save transcript (.txt)** and **Save subtitles (.srt)** copy the result wherever you want; **Open folder** shows the SRT that was written during the recording.

Closing the window while recording stops and finalizes the recording first.

If speech recognition cannot keep up, lower the beam width, raise the CPU threads or enable **Low CPU mode**.

## Transcribe a video or audio file

1. Open **Video** and choose or drop a file. Supported formats include MP4, MKV, MOV, WebM, MP3, WAV, M4A, OGG, FLAC and anything else ffmpeg can read.
2. RySRT decodes the audio and shows progress and subtitles as the engine processes the file. Model, language, threads, beam width and subtitle settings come from **Settings**.
3. When speech is recognized, RySRT writes `<name>.srt` and `<name>.txt` next to the input file. It adds a numeric suffix to avoid overwriting existing files. **Cancel** keeps the speech recognized so far. Use **Open folder** to find both files or **Save subtitles (.srt)** to save an SRT copy.

<img src="assets/screenshots/video-dark-en.png" alt="RySRT video page" width="100%">

RySRT decodes the first audio stream to 16 kHz mono with FFmpeg. Release executables use their bundled FFmpeg directly. Source and wheel installs look it up through `imageio-ffmpeg`, with a `PATH` fallback if lookup fails. Decoded audio stays in memory during processing, at about 3.8 MB per minute.

## Settings

| Group | Setting | Default | Notes |
| --- | --- | --- | --- |
| Recognition | Model | `en-fa` | Any model from the catalog. |
| | Language | Automatic (within model) | The available codes are read from the model itself. |
| | Microphone | System default | Listed by name, so it survives replugging. |
| | CPU threads | 2 | More threads help if inference lags. |
| | Final-pass beam width | 4 | `1` is faster, `4` is more accurate. |
| | Low CPU mode | off | For slow machines. |
| Subtitles | Minimum / maximum words | 4 / 8 | Minimum must not exceed maximum. |
| | Maximum duration | 5 s | Span from the first word's start to the last word's end. |
| | Maximum characters per line | 42 | Text wraps at word boundaries. |
| | Maximum lines | 2 | A subtitle that would need more lines is split. |
| | Pause gap | 0.6 s | A pause at least this long is a preferred boundary. |
| | Save to disk every | 5 s | How often the SRT is rewritten during recording. |
| Output | Subtitle folder | `subtitles/` under the active data folder | Each recording gets its own file. |
| Appearance | Theme | Dark | Dark or light. |
| | Application language | English | English or فارسی; the layout mirrors for Persian. |

Settings are stored by Qt (`QSettings`): the registry on Windows, `~/Library/Preferences/com.rysrt.plist` on macOS, `~/.config/RySRT/RySRT.conf` on Linux. **Reset to defaults** restores everything except theme and language.

## Subtitles (SRT)

Only words the engine has **committed** go into the transcript and the subtitle file; provisional (dim) words are shown but never saved. If the engine replaces its committed history (`replace`), the subtitles are rebuilt and the file is rewritten.

- Each subtitle starts at the `start` of its first word and ends at the `end` of its last.
- A two-line subtitle is balanced: when wrapping would leave one word alone on the second line, the split whose lines differ least in length is used, as long as both stay within the character limit.
- Ceilings win over preferences: when limits cannot all be met, minimum word count and pause are dropped first, and a word longer than the line limit is never split.
- Words joined without a space (`join`, e.g. punctuation attached to the previous word) stay together and count as one word. Characters are counted as Unicode code points.
- The file is named `subtitles_YYYYMMDD_HHMMSS_id.srt`, so recordings never overwrite each other. It is written through a temporary file and an atomic rename; nothing is written before the first subtitle is complete. The first subtitle is saved immediately, then the file is rewritten at the configured interval, on stop, and on error.
- The last subtitle in the file may still change while recording.

Word times come from the model with 0.01 s resolution; their accuracy is limited by the model, so boundaries can be slightly early or late. Invalid times are replaced predictably: missing or non-numeric times fall back to the previous word's end, negatives become zero, and no subtitle ends before it starts.

## Web UI (Streamlit)

The Streamlit interface provides local microphone recording with the same speech engine and subtitle segmentation controls.

```powershell
.venv\Scripts\python -m streamlit run tinyasr_streamlit.py --server.address 127.0.0.1
```

`run.bat` / `./run.sh` do the same and create the environment if needed. Open the address it prints, then **Build native engine**, **Download selected model + VAD**, set **4. Subtitles (SRT)**, and start recording. The server binds to `127.0.0.1`; audio never leaves the machine.

## Architecture

```mermaid
flowchart LR
  Media[Video or audio file] --> FFmpeg[FFmpeg]
  FFmpeg --> FFI
  Mic[Microphone] --> PortAudio[sounddevice / PortAudio]
  PortAudio --> Queue[Bounded audio queue]
  Queue --> Resample[16 kHz float PCM]
  Resample --> FFI[Python ctypes]
  FFI --> Rust[tinyasr Rust library]
  Models[Local TZF and VAD models] --> Rust
  Rust --> Events[commit / partial / replace events]
  Events --> SRT[subtitle_srt.py]
  SRT --> Disk[Atomic SRT file]
  Events --> UI[RySRT desktop or Streamlit UI]
  SRT --> UI
```

| File | Role |
| --- | --- |
| `rysrt/` | Desktop app: `app.py` (window and pages), `video.py` (Video page), `theme.py` (style sheets), `i18n.py` (English and Persian strings), `settings.py`, `widgets.py`, `workers.py`, `__main__.py` (entry point). |
| `tinyasr_streamlit.py` | Streamlit web UI. |
| `tinyasr_core.py` | Shared core: engine build, model download, the ctypes wrapper and the microphone `Recorder`. |
| `media_transcribe.py` | Video and audio files: ffmpeg decoding and the whole-file pass, writing `.srt` and `.txt` next to the file. |
| `subtitle_srt.py` | Subtitle segmentation, SRT formatting, event handling and the atomic incremental store. No UI, audio or engine imports. |
| `pyproject.toml` | The `rysrt` Python package (wheel): its modules, the `rysrt` command and the images it loads. |
| `packaging/installer.iss` | The Windows installer (Inno Setup). |
| `.github/workflows/` | `ci.yml` runs the tests on every push and pull request; `release.yml` builds the release files. |
| `assets/` | Logo, banner, icons and screenshots. `tools/make_assets.py` renders the branding and icons. `tools/screenshot.py` captures the app pages. |
| `tools/` | `make_assets.py` (images), `screenshot.py` (page screenshots), `smoke_exe.py` (starts the frozen executable in CI), `release_notes.py` (writes the release notes). |
| `tests/` | Desktop, web, subtitle, media and packaging-path tests. |
| `rysrt.spec` | PyInstaller build. |

The compiled library does the recognition and the voice-activity detection; Python owns the microphone stream, the UI and the files, and releases native sessions and models when a recording ends.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| Record button shows "Build the native engine…" | Download a model, and build the engine if the Models page shows it missing. From a release the engine is included. |
| Models page says the copy was started from inside the zip file | Close RySRT, right-click the downloaded zip → **Extract All**, and start RySRT from the extracted folder. |
| Building the engine fails on Windows | Install Git, Rust and the Visual Studio C++ Build Tools, then restart the terminal so `cargo` is on `PATH`. The build log is shown on the Models page. |
| "Microphone error" | Select another device in Settings, grant the OS permission, check PortAudio drivers. |
| Slow inference or "cannot keep up" | Lower the beam width, raise CPU threads or enable Low CPU mode. |
| The SRT is not updated | It is rewritten every few seconds — open the folder with **Open folder**. A file held open by another program is retried automatically. |
| The standalone executable cannot find the engine | The engine lives in `tinyasr_data/engine-src/` next to the executable and has to be for that OS and architecture. The release packages include it; an executable built by hand does not, so use **Build native engine** on the Models page. |
| Settings look wrong | **Reset to defaults** on the Settings page. |

## Development

```powershell
.venv\Scripts\python -m pip install -r requirements.txt
.venv\Scripts\python -m unittest discover -s tests
.venv\Scripts\python -m compileall -q tinyasr_core.py subtitle_srt.py tinyasr_streamlit.py media_transcribe.py rysrt tools tests
.venv\Scripts\python -m pip check
.venv\Scripts\python tools/screenshot.py        # renders every page to PNG for layout review
.venv\Scripts\python tools/make_assets.py       # re-renders logo, banner and icons from the SVG sources
.venv\Scripts\python -m pip wheel . --no-deps --wheel-dir dist   # builds the wheel
```

The [CI workflow](.github/workflows/ci.yml) runs tests on Windows and Linux and checks the wheel installation. The [release workflow](.github/workflows/release.yml) also checks the packaged executable, engine, FFmpeg and model.

Model downloads and a source build need internet once; afterwards everything works offline. Upstream publishes no checksums; the engine validates a model when loading it.

### Publishing a release

To publish a new release, set `__version__` in `rysrt/__init__.py`, push a tag with the same number (`v1.2.3`) and the [Release workflow](.github/workflows/release.yml) runs the tests, builds everything above and attaches it to the release. The tag must match `__version__`, otherwise the run stops.

The Windows executable and the installer are code-signed when the repository secrets `WINDOWS_CERTIFICATE` (the `.pfx` or `.p12` file, Base64-encoded) and `WINDOWS_CERTIFICATE_PASSWORD` exist; without them the signing step ([tools/code_sign.ps1](tools/code_sign.ps1)) is skipped and the release notes say the files are unsigned.

## License and credits

[tinyasr and its models are GPL-3.0-or-later](https://github.com/dkaraush/tinyasr/blob/main/LICENSE). [Silero VAD is MIT licensed](https://github.com/snakers4/silero-vad). Qt for Python (PySide6) is LGPLv3. The upstream README documents training data and attribution; review those terms before redistributing models or binaries. No model or binary is included in this repository.

Official references: [tinyasr repository and model list](https://github.com/dkaraush/tinyasr) · [C API header](https://github.com/dkaraush/tinyasr/blob/main/include/tinyasr.h) · [Qt for Python](https://doc.qt.io/qtforpython-6/) · [Streamlit](https://docs.streamlit.io/) · [sounddevice](https://python-sounddevice.readthedocs.io/)
