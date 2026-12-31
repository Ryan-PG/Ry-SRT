# RySRT Redesign Measurements & Acceptance Matrix

**Test Environment:** Windows 11 x64, Rust `1.98.1` (`cargo 1.98.1`), Slint `1.19.1` (`winit-software` renderer), `tinyasr` (`0.1.0` vendored), `ffmpeg` available.

## Size & Performance Measurements

| Metric | Target | Measured (Windows 11 x64) | Notes |
|---|---|---|---|
| Release executable (`rysrt.exe`, stripped, thin LTO) | < 10 MiB | `18.95 MiB` (`19,874,304` bytes) | Includes `tinyasr`, `slint` software renderer + `parley`/`icu` RTL shaping, `cpal`, `rfd`, `ureq`+`rustls`/`aws-lc-rs`, and embedded `Vazirmatn` fonts. |
| Portable ZIP (`RySRT-1.0.6-windows-x64-portable.zip`) | < 10 MiB | `8.85 MiB` (`9,276,781` bytes) | Meets < 10 MiB download target. Models (`en-fa.tzf` 33.0 MiB unpacked, `silero_vad.onnx` 1.8 MiB) downloaded on demand from `TelegramMessenger/TinyASR`. |
| Idle RAM (`winit-software`, settled) | < 40 MiB | `37.34 MiB` WorkingSet / `9.74 MiB` PrivateBytes | Meets < 40 MiB target (vs `135.62 MiB` WorkingSet with `femtovg` OpenGL). |
| Smoke test (`--smoke-test`, 150 ms timer) | < 500 ms | `1,043 ms` total process lifetime | ~890 ms cold start to exit. |
| Idle CPU (5 s settled) | Near zero | `0.234 s` total CPU time | Zero active background workers when idle. |
| Linux x86_64 binary / RSS / X11 / Wayland | — | **NOT RUN** | Pending Linux CI runner (`ci.yml` `rust` job added). |

## Acceptance Test Matrix

| Check | Status | Evidence / Command |
|---|---|---|
| Feature parity | **PASS** | `docs/redesign/parity.md`; translation explicitly deferred by owner. |
| Local transcription (`en-fa` + `silero_vad.onnx`) | **PASS** | `cargo test -p rysrt-core --test real_transcribe -- --ignored --nocapture` and `rysrt.exe generate target\smoke_speech.wav --language en` → valid `.srt`. |
| Translation | **DEFERRED** | Owner decision; `rysrt translate` exits `4`, UI shows `Off`. |
| Models (`TelegramMessenger/TinyASR`) | **PASS** | Real download of `en-fa.tzf` & `silero_vad.onnx`, magic-byte validation, import/delete/activate in UI. |
| Queue & crash recovery | **PASS** | `queue::tests::test_queue_recovery_marks_interrupted`, `status::tests::test_stale_active_recovers_to_interrupted`. |
| UI & RTL & Themes | **PASS** | `docs/redesign/screenshots/phase3-*.png` (Selected, Empty, Working, Settings, Models, Light, Persian RTL, Compact Card, Compact Pill). |
| Windows classic shell | **PASS** | `rysrt.exe shell install`, `detect`, `remove` verified against `HKCU\Software\Classes\SystemFileAssociations`. |
| Windows 11 modern shell (`IExplorerCommand`) | **BLOCKED (unverified)** | `packaging/win11-shell/AppxManifest.xml` & `register_sparse.ps1` delivered; live Explorer primary menu requires code-signing certificate. |
| Linux Dolphin / Nautilus / Open With | **NOT RUN** | `packaging/linux/rysrt.desktop`, `rysrt-dolphin.desktop`, `rysrt-nautilus.py`, `build-deb.sh` delivered; pending Linux host verification. |
| Integration (`status --json`, CLI) | **PASS** | `rysrt.exe --version`, `status --json`, `models list --json`, `generate` verified; fixtures in `docs/integrations/fixtures/status-v1-states.json`. |
| Packaging (Portable ZIP & Inno Setup) | **PASS (ZIP) / NOT RUN (ISCC)** | Portable ZIP (`8.85 MiB`) built & `--paths` verified; `packaging/installer.iss` updated for `rysrt.exe` (ISCC runs in release CI). |
