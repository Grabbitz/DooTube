# DooTube — resume checkpoint

Updated 2026-12-02 (0.8.0). Earlier checkpoints (including the Cinema UI of 0.3.0) are in Git history.

## Confirmed direction

- A YouTube-like native Mac app: Rust + AppKit own the window, the slim title-bar row, the Up Next drawer, menus, and the fullscreen stage. The official YouTube and YouTube Music sites run in their own persistent `WKWebView`s; no Electron, unofficial extractor, local server, or custom player.
- Page tweaks stay small and easy to drop: hidden site headers, hidden Shorts shelves, player keys, playback speed.
- Preserve the existing account session and saved queue.

## Where things are

- **0.8.0** (2026-12-02) updates the icon and toolbar, adds toolbar options to Appearance, and adds Music Pins and Continue Listening. [Release page](https://github.com/Grabbitz/DooTube/releases/tag/v0.8.0)
- **0.7.1** (2026-12-02) adds Undo for Up Next removals and fixes frame capture filename collisions, clearing A–B loops, and global shortcut routing. [Release page](https://github.com/Grabbitz/DooTube/releases/tag/v0.7.1)
- 0.7.0 added Settings (⌘,; `src/settings.rs` holds every key, its default, and how it applies) and four Beta features, off by default (`src/beta.rs`): SponsorBlock skipping via a hash-prefix request, an A–B loop, frame capture to `~/Pictures/DooTube`, and ⌃⌥⌘ P/]/[ shortcuts that work in any app (Carbon hot keys; ⌃⌥Space was avoided because macOS uses it to switch input sources). Seen working: the Settings window's General and Beta panes, and SponsorBlock's live reply shape. Not seen: any Beta feature with a playing video, the other Settings panes, or each setting's effect.
- 0.6.0 added resume for every video (page `localStorage`, last 300), Focus Mode, a default video quality (YouTube's internal `setPlaybackQualityRange`), a sleep timer, a borderless Mini Player that keeps Music playing while the window is away, several Up Next lists with JSON import/export, links from other apps (Services, `open -a`, `dootube:`), and a daily GitHub update check. Look and feel: a new icon, an accent color taken from the playing thumbnail or artwork, a save flight into Up Next, a springing Up Next panel with watch progress and hover actions, a ⌘K command palette, a sliding section switch, Music equalizer bars, iconed notices, haptics, and a breathing loading logo. Motion helpers live in `src/motion.rs`.
- Seen working in the debug app (screenshots): cold launch and running `dootube:` links, every new menu, Focus Mode hiding comments and suggestions, the accent turning orange on an orange thumbnail, the ⌘K palette, the Up Next panel with a thumbnail row, and the update check reaching GitHub. Not seen: the save flight after its rewrite to a layer transform, the Mini Player, equalizer bars, row hover actions, palette typing, haptics, notice motion, the loading logo, resume, quality, the sleep timer, and Services.
- 0.5.0 restyled the native chrome (glass capsules with a teal edge and glow, from the app icon; design notes in `.impeccable.md`) and added Add to Up Next / Play Next to the page context menu. The creator confirmed the context menu appears in the debug app; the bar at rest and the Up Next panel were checked in screenshots. Hover highlights, the suggestions list, notices, and Up Next rows with thumbnails were not looked at.
- Seek-bar preview images come from YouTube's `storyboards` in the player response; a video without them (seen on a day-old, hour-long upload) shows only the time pill, in a browser too.
- 0.4.1 added: sign-out detection by the `SAPISID` cookie (YouTube keeps `LOGIN_INFO` after sign-out), playback speed up to 4× (⌥⌘. / ⌥⌘, / ⌥⌘0) carried over to the next video, hidden Shorts shelves, the Up Next count on the Dock icon, and no system beep for player keys the page handles (`QuietWindow` in `src/main.rs`).
- Code is one module per app area under `src/` (window, panes, sidebar, queue, page state, account, navigation, notices, lifecycle, status_item, playback, lists, mini_player, palette, effects, motion, updates, settings, beta). Page scripts and CSS: `src/web.rs`, `src/youtube_chrome.css`, `src/music_chrome.css`, `src/music_player.js`.
- Current behavior and data boundaries: [docs/implementation.md](docs/implementation.md). Earlier evidence: [docs/verification.md](docs/verification.md).
- CI (GitHub Actions, macOS): format, Clippy, and tests on every push and pull request.

## Verification status

- **0.8.0:** Local AppKit checks covered the toolbar at 820 and 1,180 points, instant Appearance changes, and Music Pins and Continue Listening across relaunches with fixture pages. A live YouTube Music page supplied the track ID. Live playback after restoring the track was not verified.

Current combined tree: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (21 passed), and `./scripts/build-app.sh` passed (exit 0). The Music menu-bar item was seen running with a Music track, and its View toggle was checked and unchecked. In the debug app, a manually clicked Up Next row opened paused at 0:00. After manually starting the first of two short queued videos, the native five-second countdown appeared and the next video opened playing with YouTube Autoplay both on and off. With Autoplay on and the second entry saved at 20 seconds, its seek position was observed at 28 seconds and the player offered Pause; with Autoplay off, it advanced from 3 to 19 seconds with Pause shown. A temporary probe forced the SPA app-element lookup to fail: the normal load-request fallback opened the next entry paused; the probe was removed before the final build. These observations cover those two videos and do not establish behavior for every link, ad, or provider change. The original state file was restored byte-identically, the initially unset auto-next preference was removed, and YouTube Autoplay was restored on.

After adding the three-second fallback check, the debug app was run again with YouTube Autoplay on: the five-second notice appeared and the next video showed Pause while its seek position advanced from 3 to 18 seconds. The saved state checksum and initially unset preference were restored; YouTube Autoplay remained on. The four checks above were rerun successfully.

0.4.1: `cargo build`, `cargo clippy`, and `cargo test` (19 pass) are clean, CI passed on `main`, and the speed-step logic was checked in Node. The DMG reports version 0.4.1. The new features were installed to `/Applications` but have not been tried by hand yet: sign-out updating the account button, speed carrying over to the next video, Shorts shelves hidden, the Dock badge, and no beep on T/F.

Known ceilings: the Shorts CSS and speed carry-over depend on YouTube's page (the carry-over keys on the video's `currentSrc`; switch to `yt-navigate-finish` if YouTube starts reusing it). Auto-next playback depends on YouTube's internal `yt-navigate` event on `ytd-app` and its watch-endpoint shape (`commandMetadata.webCommandMetadata` and `watchEndpoint`). If the app element is missing or the script fails, it falls back to a full load, which was observed opening paused. If the event is silently ignored and the source URL is still unchanged after three seconds, it also falls back to a full load; that timeout path has not been exercised at runtime.

## Possible next steps

- **0.10.0** (2026-12-15): fixed 0.9.0 issues (endpoint trim, playlist OAuth cancel, UTF-8 folder names, Keychain placeholders/editor preservation, speed sync, locale-agnostic transcript button, VOD bookmarks) and added DeArrow (`PowerDeArrow`), Chapters & Bookmarks drawer + Markdown export (`src/bookmarks.rs`), custom summary prompts & Ollama preset, Audio-Only / Podcast Mode (`AudioOnlyMode`), Music Lyrics drawer (`src/lyrics.rs`), and Homebrew Cask (`Casks/dootube.rb`).

Verified live 2026-12-15 (debug checks, signed-out session): SponsorBlock skipped a real segment with its notice; A–B loop held position inside the marked range; Capture Frame saved a 2096×1180 PNG to `~/Pictures/DooTube`; ⌃⌥⌘P paused/resumed from Chrome in front (⌃⌥⌘]/[ share the same registration but were not pressed individually — the user was using Chrome). Continue Listening restored the track paused; fixed so the restored page presses play, then re-verified: ad, then the track itself playing. The retry loop re-checks the expected track ID and its 15s deadline before every click, so navigating away mid-startup cannot toggle another track (stub-DOM harness over the shipped script; live nav-away could not land in the paused window because play starts within ~1s). The four extras were promoted out of Beta (Settings → Playback; loop/capture items sit directly in the Controls menu) in the same pass. User defaults/state were backed up before testing and restored after; the installed bundle in /Applications was not replaced (fixed build ran from `target/release/DooTube.app`).

## Build and run

- `./scripts/build-app.sh [--release]`, `./scripts/run.sh [--release]`, `./scripts/install.sh --open`, `./scripts/make-dmg.sh`.
- Saved queue: `~/Library/Application Support/DooTube/state.json`. Don't overwrite the user's saved queue during testing.
- Push and release as the Grabbitz GitHub account (`gh auth switch -u Grabbitz`).
