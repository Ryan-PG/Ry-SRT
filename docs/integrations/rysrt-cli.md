# RySRT CLI & Status Contract (Schema v1)

This contract is standalone and independent of Pilune or any external host.

## Commands

| Command | Behavior | Exit codes |
|---|---|---|
| `rysrt --version` | Prints `rysrt <version>` | `0` |
| `rysrt generate <files...> [--language auto\|<code>] [--format srt] [--compact]` | Transcribes media files sequentially, writes adjacent `.srt` (and `.txt`), updates atomic `status.json`. | `0` ok, `1` failed, `3` missing model |
| `rysrt translate <file.srt> --target <lang>` | Deferred in current build; prints notice on stderr. | `4` deferred |
| `rysrt status --json` | Single cheap local read of `status.json` + PID liveness check. Never starts inference, downloads, or GUI. | `0` |
| `rysrt status --watch --json` | Emits initial `status.json` followed by newline-delimited JSON updates on sequence change. Exits cleanly on pipe disconnect. | `0` |
| `rysrt pause --job <JOB_ID>` | Queues validated pause command for active worker. | `0` ok, `1` error |
| `rysrt resume --job <JOB_ID>` | Queues validated resume command for paused worker. | `0` ok, `1` error |
| `rysrt cancel --job <JOB_ID>` | Queues validated cancel command for active worker. | `0` ok, `1` error |
| `rysrt open-output --job <JOB_ID>` | Opens generated `.srt` for a known job in OS shell. | `0` ok, `1` not found |
| `rysrt models list --json` | Lists `TelegramMessenger/TinyASR` catalog, install state, and active model. | `0` |

## Status Snapshot Schema v1 (`status.json`)

- Location:
  - Installed/per-user: `%LOCALAPPDATA%\RySRT\status.json` (Windows) / `$XDG_DATA_HOME/RySRT/status.json` (Linux)
  - Portable: `<exe_dir>\tinyasr_data\status.json`
- Liveness: Active jobs hold `worker.lock` with `{ "pid", "job_id" }`. Any `status --json` read whose `active: true` has a dead PID automatically recovers to `status: "interrupted"`, `active: false`, `error_code: "worker_exited"`.
- Fixtures: See `docs/integrations/fixtures/` for `idle`, `missing_model`, `downloading`, `processing`, `paused`, `completed`, `cancelled`, `interrupted`, and `failed`.
