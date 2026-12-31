# RySRT Agent & Developer Guidance

## Repository Rules
- **Never commit `RySRT-Implementation.md`** (it is a local planning/reference brief). Check `git status` before staging or committing.
- Keep `docs/design/rysrt-reference.png` and design fixtures outside release binaries/installers.
- Preserve existing Python code and tests (`tests/`) until the Rust + Slint replacement has full verified parity.

## Baseline Commands
- Python tests: `.venv\Scripts\python.exe -m unittest discover -s tests -v` (Windows) / `QT_QPA_PLATFORM=offscreen python -m unittest discover -s tests` (Linux).
- Rust checks (once workspace is initialized):
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets`
  - `cargo test --workspace`
  - `cargo build --release`

## Architecture
- `rysrt-core`: Job lifecycle, `tinyasr` engine, model catalog (`TelegramMessenger/TinyASR`), SRT cue builder/store, media decoding, settings. No UI types.
- `rysrt-cli` / `rysrt`: Shared CLI + Slint desktop UI, single-instance queue/IPC, status JSON snapshots.
- `rysrt-platform`: OS shell actions, paths, notifications, backdrop/window helpers.
