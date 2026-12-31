# Pilune Integration Handoff (Assignment B — Future Scope)

> **Status:** Assignment A (standalone RySRT) is complete. Do **not** modify Pilune automatically; wait for explicit authorization before starting Assignment B.

## Verified RySRT Contract for Pilune

- **Executable discovery:**
  - Installed Windows: `%LOCALAPPDATA%\Programs\RySRT\rysrt.exe` or `%ProgramFiles%\RySRT\rysrt.exe` (or `PATH`).
  - Portable Windows: `<portable_dir>\rysrt.exe` (with `<portable_dir>\tinyasr_data\`).
  - Installed Linux: `/usr/bin/rysrt` (from `.deb`) or `~/.local/bin/rysrt`.
- **CLI contract:** See [rysrt-cli.md](rysrt-cli.md) and fixtures in [status-v1-states.json](fixtures/status-v1-states.json).
  - One-shot poll: `rysrt status --json` (exits immediately, never starts inference/GUI, recovers stale crashed workers).
  - Real-time stream: `rysrt status --watch --json` (newline-delimited JSON on `sequence` change).
  - Controls: `rysrt pause --job <JOB_ID>`, `rysrt resume --job <JOB_ID>`, `rysrt cancel --job <JOB_ID>`, `rysrt open-output --job <JOB_ID>`.
- **Subtitle translation:** Chunked OpenAI-compatible LLM SRT translation is available via `rysrt translate <file.srt> --target <lang>` and the GUI **Translate** action.

## Assignment B Roadmap (To Execute Later)

### B1. Confirm the host and build the simplest compatible plugin
1. Inspect the current [Pilune plugin guide](https://github.com/JunnDung/pilune/blob/main/docs/plugins.md), bundled plugins, TOML parser, command runner, rendering, security policy, install flow and contribution rules. Record the tested Pilune revision.
2. Start with `plugin.toml` in `%APPDATA%/Pilune/plugin/rysrt/`, local PNG icon, `rysrt status --json` on stdout, and host-rendered bar/card. Reconfirm polling interval and command timeout against the actual Pilune version.
3. Display active stage, progress, ETA, language, model and queue as supported. Keep RySRT's own standalone pill available until host support is proven.
4. Provide optional installation, detection, reload guidance, repair and removal from RySRT settings when Pilune is available.

### B2. Solve the Pilune-only installation case
- When Pilune is installed but RySRT is absent, deliver a setup step linking to the official RySRT release page over HTTPS (or propose a generic optional dependency feature in Pilune with verified publisher/checksum and explicit consent).
- Distinguish installing RySRT from downloading a `TelegramMessenger/TinyASR` model.

### B3. Real-time activity and controls
- If Pilune only supports slow polling, propose an opt-in generic local event source backed by `rysrt status --watch --json`.
- Target the right-side card and taskbar pill in `docs/design/rysrt-reference.png` within Pilune's supported design.
- In `compact_mode: "auto"`, suppress RySRT's standalone pill only while an enabled, capable Pilune host is confirmed alive; restore standalone progress immediately if the host is lost.
