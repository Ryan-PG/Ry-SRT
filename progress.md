# RySRT Redesign Progress

## Current Phase
**Phase 8 · Acceptance** — **COMPLETED** (Assignment A complete).

## Completed Phases (1–8)
- **Phase 1 · Baseline**: Full feature inventory (`docs/redesign/parity.md`), `AGENTS.md`, verified `docs/design/rysrt-reference.png` and `TelegramMessenger/TinyASR` (`models/*.tzf.gz`).
- **Phase 2 · Feasibility**: Rust + Slint + `tinyasr` workspace, Vazirmatn fonts, real `en-fa.tzf` + `silero_vad.onnx` download and `smoke_speech.wav` -> `.srt` transcription.
- **Phase 3 · Desktop**: Complete Slint UI (`MainWindow`, `CompactCardWindow`, `CompactPillWindow`), Empty/Selected/Working/Complete/Settings/Models/Live Mic states, Light/Dark themes, English & Persian RTL.
- **Phase 4 · Engine**: Versioned `AppSettings` + legacy `QSettings` migration, streaming chunked `ffmpeg` decode, pause/resume/cancel, `QueueStore` crash recovery, `cpal` live mic recorder, `model_languages`, `import_model`, `extract_waveform`, `extract_thumbnail`.
- **Phase 5 · Local interfaces**: CLI subcommands (`generate`, `translate`, `status --json`, `status --watch --json`, `pause`, `resume`, `cancel`, `open-output`, `models list --json`), PID liveness recovery, `docs/integrations/rysrt-cli.md` & `docs/integrations/fixtures/status-v1-states.json`.
- **Phase 6 · Shell**: Windows classic per-user shell verbs (`rysrt shell install/detect/repair/remove`), Windows 11 `AppxManifest.xml` + `register_sparse.ps1`, Linux `.desktop`, Dolphin service menu, and Nautilus extension.
- **Phase 7 · Delivery**: Removed `renderer-femtovg` (`8.85 MiB` portable ZIP, `37.34 MiB` idle WorkingSet / `9.74 MiB` PrivateBytes), updated `packaging/installer.iss`, added `packaging/linux/build-deb.sh`, and added Rust CI job in `.github/workflows/ci.yml`.
- **Phase 8 · Acceptance**: `cargo fmt --all -- --check`, `cargo test --workspace`, Python baseline tests, `docs/redesign/measurements.md`, `docs/integrations/pilune-handoff.md`, and `README.md` / `README.fa.md` updates.

## Note
`RySRT-Implementation.md` remains untracked and MUST NOT be committed.
Assignment B (Pilune integration) has NOT been started and awaits explicit authorization.
