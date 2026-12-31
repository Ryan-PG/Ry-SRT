# RySRT Agent & Developer Guidance

## Repository Rules
- **Never commit `RySRT-Implementation.md`** (it is a local planning/reference brief). Check `git status` before staging or committing.
- Keep `docs/design/rysrt-reference.png` and design fixtures outside release binaries/installers.

## Baseline Commands
- Rust checks:
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets`
  - `cargo test --workspace`
  - `cargo build --release -p rysrt`

## Architecture
- `rysrt-core`: Job lifecycle, `tinyasr` engine, model catalog (`TelegramMessenger/TinyASR`), SRT cue builder/store, chunked LLM translator, media decoding, settings. No UI types.
- `rysrt-app` (`rysrt`): Shared CLI + Slint desktop UI, single-instance queue/IPC, status JSON snapshots, compact progress card & dictation pill.
- `rysrt-platform`: OS shell actions, paths, clipboard/paste, global hotkeys, tray icon, backdrop/window helpers.
