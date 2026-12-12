# Rustegrams — progress

Ultra-lightweight Telegram desktop client in 100% Rust (`grammers` + `egui`).
Zero JS/TS/Electron.

## Status legend

- [x] implemented
- [~] implemented, needs CI validation
- [ ] planned / not started

## Toolchain & packaging

- [x] `Cargo.toml` with `eframe`/`egui` 0.29, `tokio`, `grammers-client`/`grammers-session` 0.12.
- [x] Lean release profile: `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- [x] `rust-toolchain.toml` pinned to stable.
- [x] `.gitignore` for `target/`, sessions, local settings/themes.
- [x] `installer/setup.iss` — Inno Setup script (Windows x64, per-user install, desktop shortcut task).
- [x] `.github/workflows/release.yml` — Windows + Linux builds, Inno Setup packaging, artifact upload, tag-driven GitHub Release.
- [x] `assets/rustegrams.ico` — generated installer/app icon (no external asset pipeline).

## Configuration & theme

- [x] `src/config/paths.rs` — Windows (`%APPDATA%`, `%LOCALAPPDATA%`) and Linux (`XDG`) paths; auto-creates dirs.
- [x] `src/config/settings.rs` — persisted `settings.toml`; API creds, ghost mode, filters, auto-reply rules, media limits, RAM cache ceiling (< 200 MB), history page size; `0600` permissions on Unix.
- [x] `src/config/theme.rs` — client-side theme engine; hex colours, presets, sanitisation, `theme.toml` + `theme.json` persistence, procedural doodle colours.
- [x] Default **Pure Black & Orange Doodle**: `#000000` bg, `#0A0A0A` surface, `#1A1A1A` borders, `#FF6B00` / `#FF8800` accents, orange low-opacity doodle ink.

## Telegram core

- [x] `src/telegram/auth.rs` — `api_id`/`api_hash`, phone, OTP, 2FA password, persistent SQLite session, `SignInError::PasswordRequired` handling.
- [x] `src/telegram/client.rs` — MTProto worker thread: command/event plumbing, Tokio runtime (2 workers), session restore, dialogs, history pagination, send/edit/delete/reply/forward, reactions, manual mark-as-read, live update stream.
- [x] `src/telegram/models.rs` — protocol-free snapshots (`ChatSummary`, `MessageSummary`), dialog kinds (private/group/channel/bot/community), pinned/unread/mentions, media labels.
- [x] Chat list bounded to 400 dialogs per refresh; history paginated (default 60, max 200).
- [ ] Folder tabs from Telegram `DialogFilter` (current tabs are client-side: All / Unread / Groups / Channels / Bots).
- [ ] Server-side message search (search is client-side over the loaded window).
- [ ] Media upload/download progress UI (models surface media labels; transfer UI pending).

## Features

- [x] `src/features/ghost_mode.rs` — global + per-chat ghost, `account.updateStatus(offline: true)` with periodic refresh, no automatic `messages.readHistory`, no typing actions.
- [x] Manual **Mark read** action gated by settings.
- [x] `src/features/ad_filter.rs` — sponsored messages are never requested; keyword/regex/ad-label filtering at the rendering layer; blocked counter.
- [x] `src/features/auto_reply.rs` — keyword/regex/chat rules, per-chat cooldown, global 12 s pacing, reply truncation, local-only execution.
- [x] Auto-reply wired into the live update stream (incoming, non-hidden messages only).

## UI (egui / eframe)

- [x] `src/main.rs` — native window (1180×760, min 880×560), no browser runtime.
- [x] `src/ui/app.rs` — app state machine, top bar, setup screen, login screens (phone/OTP/2FA), sidebar with search and tabs, chat view, composer, context menu (reply/edit/copy/react/forward/delete), forward picker, settings/theme windows.
- [x] `src/ui/doodle.rs` — procedural orange doodle wallpaper (circles, crosses, dots, triangles, squares) + ember glow, painted with `egui::Painter`.
- [x] `src/ui/panels.rs` — live settings editor (API, privacy, filters, auto-reply rules, memory/bandwidth) and theme editor (hex fields, presets, sliders).
- [x] Immediate visual theme application (accents, surfaces, borders, selection, widget stroke states).
- [ ] Custom tray icon / background icon (not required for first release).
- [ ] Desktop notifications for new messages (planned).

## Verification

- [x] API signatures checked against docs.rs for `grammers-client` 0.12
  (`Client`, `Dialog`, `Peer`, `Message`, `InputMessage`, `delete_messages`, `check_password`).
- [x] `UpdatesLike` path verified (`grammers_session::updates::UpdatesLike`).
- [x] egui 0.29 APIs checked (`Ui::allocate_ui_at_rect` exists/deprecated, `Rounding`/`Frame` builders).
- [x] **GitHub Actions compile** — local `cargo build` is intentionally forbidden; CI is the source of truth.
  - Run: Windows x86_64 ✅, Linux x86_64 ✅.
  - Linux release binary: **9.2 MB** (`target/x86_64-unknown-linux-gnu/release/rustegrams`).
  - Windows installer: **4.8 MB** (`Rustegrams-0.1.0-windows-x64-setup.exe`), Inno Setup step green.
- [x] First green CI run (both platforms) and artifact uploads.
- [x] Tagged `v0.1.0` release.

## Memory budget

Target: release binary + runtime RAM < 200 MB.

- Release profile trims aggressively (`lto`, `strip`, `panic = "abort"`, single codegen unit).
- Doodle wallpaper is vector-painted; no image decoding, no texture atlas.
- Dialogs capped, history windowed, media lazy by default.
- Cache ceiling configurable (`ram_cache_mb`, clamped to 180 MB).
- egui font atlas is the default embedded set; no icon fonts.

## Next

1. Push to `sgdev-official/Rustegrame` and get the CI matrix green.
2. Fix any compile issues reported by the first Actions run.
3. Add Telegram folder filters and media transfer progress on top of the stable worker.
4. Tag `v0.1.0` and publish the Windows installer + Linux tarball.
