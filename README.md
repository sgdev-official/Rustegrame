# Rustegrams

**An ultra-lightweight, privacy-first Telegram desktop client written in 100% Rust.**

No webview. No JavaScript. No Electron. No TypeScript build step. Rustegrams talks
MTProto directly through [`grammers`](https://github.com/Lonami/grammers) and renders
with [`egui`](https://github.com/emilk/egui) — a native, immediate-mode GUI.

```
┌──────────────────────────────────────────────────────────────┐
│ Rustegrams   100% Rust        Settings  Theme  Ghost: ON      │
├───────────────────┬──────────────────────────────────────────┤
│ Search chats      │  Chat title                    Mark read │
│ All Unread Groups │  ┌────────────────────────┐              │
│ ───────────────── │  │ incoming bubble         │              │
│ ▍Ada Lovelace  2m │  └────────────────────────┘              │
│  Grace Hopper  9m │            ┌──────────────────────────┐   │
│  Rust India    1h │            │ outgoing bubble          │   │
│                   │            └──────────────────────────┘   │
│                   │  [ Write a message… ]            [ Send ] │
└───────────────────┴──────────────────────────────────────────┘
```

## Highlights

| Area | What Rustegrams does |
| --- | --- |
| **Pure Rust** | Rust for the protocol, the GUI and packaging. Zero JS/TS/Electron assets. |
| **MTProto** | Real user-account client via `grammers-client` 0.12 + `grammers-session`. |
| **Native UI** | `egui`/`eframe` vector rendering, no browser engine, no bundled web runtime. |
| **Theme engine** | "Pure Black & Orange Doodle" by default; every colour is a live hex field saved to `theme.toml` **and** `theme.json`. |
| **Doodle wallpaper** | Drawn procedurally with the egui painter — no image assets, near-zero RAM. |
| **Ghost mode** | Global and per-chat: forces `account.updateStatus(offline: true)`, suppresses typing, and never auto-sends read receipts. |
| **Manual read receipts** | Nothing is marked read unless you click **Mark read**. |
| **Ad filter** | Sponsored messages are never requested; keyword/regex filters hide matches at render time. |
| **Auto-reply** | Local keyword/regex rules with per-chat cooldowns and global pacing to avoid `FLOOD_WAIT`. |
| **Memory** | Lazy media, bounded dialog/history windows, RAM cache ceiling < 200 MB, zero-copy snapshots. |
| **Cross-platform** | Windows (x86_64) and Linux (x86_64) built in CI. |

## Why it is light

* Release profile: `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
* One GUI thread + one 2-thread Tokio runtime for the MTProto worker.
* Dialogs are capped at 400 entries per refresh; history is paginated (default 60).
* Media is never downloaded unless you enable it; the RAM cache ceiling is configurable and clamped to 180 MB.
* No image files, icon fonts, or web payloads are embedded — the doodle wallpaper is painted, not loaded.

## Requirements

* **Rust** 1.85+ (CI uses stable).
* A Telegram application: create one at <https://my.telegram.org> → *API development tools*.
  You need the `api_id` and `api_hash`.
* **Windows**: MSVC toolchain (`x86_64-pc-windows-msvc`).
* **Linux**: `pkg-config`, `libgtk-3-dev`, `libxkbcommon-dev`, X11 and/or Wayland development packages.

## Build

```bash
git clone https://github.com/sgdev-official/Rustegrame.git
cd Rustegrame
cargo build --release
```

The binary is `target/release/rustegrams`.

> Builds are produced by GitHub Actions, not by the repository's author machine.
> See `.github/workflows/release.yml`.

## First run

1. Launch Rustegrams.
2. Paste your `api_id` and `api_hash`, click **Save credentials**.
3. Enter your phone number in international format and click **Send login code**.
4. Enter the OTP, plus your two-step password if the account uses one.
5. The SQLite session is stored locally, so later launches skip the login step.

Settings live in:

| Platform | Config | Data / session |
| --- | --- | --- |
| Windows | `%APPDATA%\Rustegrams\` | `%LOCALAPPDATA%\Rustegrams\` |
| Linux | `~/.config/rustegrams/` | `~/.local/share/rustegrams/` |

Files: `settings.toml`, `theme.toml`, `theme.json`, `session.sqlite`.

## Privacy model

* Ghost mode is **client-side presence control**. Rustegrams calls
  `account.updateStatus(offline: true)` and refreshes it while enabled, and it
  does not send `messages.readHistory` unless you explicitly ask it to.
* Typing indicators are never sent by this client.
* The ad filter is applied locally at the rendering layer; it never mutates
  server-side history or Telegram account settings.
* Auto-replies run entirely on-device with cooldowns and global pacing.
* API credentials and the session file stay on your machine.

## Project layout

```
src/
  main.rs                 eframe entry point
  config/
    paths.rs              cross-platform config/data paths
    settings.rs           persisted settings (privacy, media, automation)
    theme.rs              theme engine + presets + hex parsing
  features/
    ghost_mode.rs         offline status / per-chat stealth
    ad_filter.rs          sponsored + keyword/regex filtering
    auto_reply.rs         local rules with rate limiting
  telegram/
    auth.rs               phone → OTP → 2FA state machine
    client.rs             MTProto worker: commands/events, dialogs, messages
    models.rs             UI-facing snapshots (no protocol types in UI)
  ui/
    app.rs                app state, sidebar, chat view, dialogs
    doodle.rs             procedural orange doodle wallpaper
    panels.rs             settings and theme editors
installer/setup.iss       Inno Setup script for the Windows installer
.github/workflows/        CI: build Windows + Linux, package installer, release
```

## License

MIT — see [LICENSE](LICENSE).

Rustegrams is an independent client. It is not affiliated with or endorsed by Telegram.
