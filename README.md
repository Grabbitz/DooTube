# DooTube

<img src="resources/icon/preview-512.png" width="96" align="right" alt="DooTube icon">

A native Mac app for YouTube and YouTube Music. Rust + AppKit chrome around the official websites. No Electron, no custom player.

## In-app updates (0.10.2 and later)

**Upgrading from 0.10.1 or earlier?** Install the latest DMG or upgrade via Homebrew once. Then choose **DooTube → Check for Updates…** to read release notes, install a signed update and relaunch. Settings → General controls daily checks. Installation still requires your confirmation.

## What's new in [0.10.7](../../releases/tag/v0.10.7)

- Change the app font in Settings → Appearance, including text on YouTube and YouTube Music, without reloading.
- Appearance previews each section separately. Search suggestions stay in place while you type and show your recent searches when the field is empty.
- Mini Player keeps its controls visible and keyboard-accessible, with a labeled Continue Listening button when playback stops.

## YouTube tools in the Mac app

Press **⌘,** to open Settings. These controls apply to the YouTube pane; YouTube Music keeps its own interface. **File → Export Tool Settings… / Import Tool Settings…** transfers preferences, subscription folders, timestamp bookmarks, and Music Pins as JSON, without credentials.

- **Feed:** hide Shorts (including the guide entry), hide watched videos at a chosen percentage, or hide Home, recommendations, comments and end screens independently. Clean search filters discovery shelves; **Newest videos** uses YouTube’s upload-date sort.
- **Subscriptions:** enable folders to create groups on Subscriptions or the channel list. Assign channels and select a folder to filter the feed. Grouping is local; it does not change your subscriptions.
- **Playlists:** search or select loaded rows without connecting another account. To move, remove or reorder videos in an editable playlist, enable YouTube Data API v3 for a Google OAuth **Desktop app** client, enter its ID and secret in **Connections**, then choose **Connect Google** on the playlist. Consent opens in the system browser. Confirm the source and destination before moving; originals are removed only after all copies succeed. Google quota and playlist restrictions still apply.
- **Transcripts:** on a watch page, open the video's transcript. Search lines, jump to a timestamp, or copy text with or without timestamps. Optional summaries send the transcript only after confirmation. Set a model and a full OpenAI-compatible chat completions URL (HTTPS, or HTTP on loopback), use the one-click **Ollama (localhost:11434)** preset, and pick a prompt preset or write custom instructions; API keys stay in macOS Keychain.
- **DeArrow:** opt in under **Settings → Connections** to replace clickbait titles and thumbnails using crowd-sourced DeArrow entries (4-character SHA-256 prefix lookups).
- **Chapters, Bookmarks & Markdown export:** press **⌘B** to save a timestamp bookmark, open **View → Chapters & Bookmarks (⇧⌘B)** to jump between YouTube chapters and bookmarks or delete old bookmarks, and copy or export `.md` notes with `dootube://open?url=...&t=...s` deep links and matched transcript snippets.
- **Audio-Only / Podcast Mode (`⌥⌘A`):** collapse the YouTube video stage into a compact audio bar and use the Mini Player (with elapsed/duration time, −15s/+15s skips, and `1×–2×` speed toggle) to control podcasts or talks even while the main window is hidden.
- **Music Lyrics Drawer (`⌃⌘L`):** read, copy, and search lyrics with synced-line highlighting when available. Open the drawer from the Mini Player or search lyric lines in **⌘K**.
- **Player:** use **Playback** for quality or SponsorBlock and **Tools** for default speed, **Shift + < / >** in 0.1× steps, wheel volume over the player, and Return YouTube Dislike estimates.

**Custom colors:** open **Settings → Appearance** (⌘,), pick a swatch or enter a HEX code such as `#FF905C`, then press Return. The toolbar, drawers, Mini Player and DooTube tools follow your color. Settings backups include your custom color.

## Download

Get **DooTube.dmg** from the [latest release](../../releases/latest) and drag it to Applications, or install via Homebrew Tap using `Casks/dootube.rb`:

```sh
brew tap Grabbitz/dootube https://github.com/Grabbitz/DooTube
brew install --cask dootube
```

Requires an Apple silicon Mac with macOS 14.2 or later.

The app isn't notarized, so macOS blocks the first launch. Open System Settings → Privacy & Security and click **Open Anyway**, or run:

```sh
xattr -dr com.apple.quarantine /Applications/DooTube.app
```

## Known limitations

- **Apple silicon only**, macOS 14.2 or later.
- **Not notarized**: macOS blocks the first launch (see above).
- **No passkeys**: they can't be used in embedded web views, so Google asks for your password or another verification method instead.
- **Depends on YouTube's page layout**: a YouTube redesign can break the hidden headers and other page tweaks until DooTube is updated.

## Features

- **YouTube and Music** in separate sections (⌘1 / ⌘2). Only one plays at a time.
- **Opens straight into YouTube** with its own feed and sidebar, like youtube.com.
- **One slim bar** in the title bar row: Back/Forward, Home, YouTube/Music, search, grouped media controls, and your account. Click the house to return to the current section's home page. Use the plus button to save a video to Up Next. The headphones and book open Audio-Only and Chapters & Bookmarks on YouTube; Music shows Lyrics instead. The official players remain unchanged.
- **Google sign-in** in the app. Your existing WebKit session is retained.
- **Up Next**: save videos with ⌘S, then reorder or remove them in the drawer. Click **Undo** to restore a removed video to its place with its watch progress. **Up Next → Undo Last Removal** stays available until the next list edit or switch. Keep several lists (Up Next → Lists) and move them between Macs with File → Export Lists… / Import Lists….
- **Resume where you left off**: every YouTube video starts where you stopped watching it (Controls → Resume Videos Where You Left Off).
- **Focus Mode** (⇧⌘F): watch pages without comments, suggested videos, or end-screen cards.
- **Video quality**: Controls → Video Quality plays every video at the quality you pick, or the best below it.
- **Sleep timer**: Controls → Sleep Timer pauses playback after 15–60 minutes or when the current video or track ends.
- **Mini Player** (⌃⌘M): a small floating window with Music's track and controls—or YouTube's elapsed/duration time, −15s/+15s skips, and `1×–2×` speed toggle when Audio-Only Mode is active. While it is open, playback keeps going when the main window is closed or hidden.
- **Continue Listening**: reopen the last track you played in YouTube Music from the Mini Player, View → Continue Listening, or ⌘K.
- **Open links from other apps**: select a YouTube link and choose Services → Open in DooTube, run `open -a DooTube <link>`, or use `dootube://open?url=<link>` and `dootube://search?q=<text>` links.
- **Music Pins**: press ⌘D on a YouTube Music album or playlist to pin or unpin it. Press ⌘K to find a pin by name, or search “Music Pins” for recent pins.
- **Command palette** (⌘K): find commands, Music Pins, timestamp bookmarks, Music lyrics lines, saved videos, and lists.
- **Theme color** (Settings → Appearance): pick a color or enter a six-digit HEX code and press Return. Choose Custom to reuse it after switching to a preset or Ambient. Ambient follows the current video or track, falling back to Crystal Cyan (`#38C7FF`).
- **App font** (Settings → Appearance → Theme): use an installed font or choose System, Rounded, Serif, or Sukhumvit Set (Thai). It changes DooTube’s interface and the YouTube and YouTube Music pages immediately. macOS still draws system window titles and dialogs. Backups keep your choice even if the font isn’t installed on the destination Mac.
- **Settings** (⌘,): start section, accent color (including Crystal Cyan and Cobalt), Reduce motion, background playback, Shorts, and more. Appearance lets you adjust toolbar spacing and show or hide Back/Forward, video actions, tool buttons (Audio-Only, Chapters, Lyrics), and the Up Next count.
- **More playback tools** (Settings → Playback): SponsorBlock skipping, an A–B loop, frame capture, and play/pause shortcuts that work in any app.
- **Now Playing**: the drawer offers Music controls while browsing YouTube. The Controls and Dock menus remain available.
- **Video full screen**: press F and the video zooms out to fill the screen. Press F or Esc to zoom back.
- **Picture in Picture** (⌃⌘P). Keeps playing while the app is hidden.
- **Playback speed up to 4×** (⌥⌘. / ⌥⌘,), kept for the next video. ⌥⌘0 returns to normal.
- **Dock badge** shows how many videos are in Up Next.
- **Crash log**: if DooTube quits from an internal error, the reason is in `~/Library/Logs/DooTube/crash.log`. It stays on your Mac; attach it when you report a bug.

| Shortcut | Action |
| --- | --- |
| ⌘L | Search |
| ⌘K | Command palette |
| ⌘B | Bookmark the current YouTube timestamp. Name it, then search that name in ⌘K to reopen the video at the saved second. |
| ⇧⌘B | Open the Chapters & Bookmarks drawer (and export Markdown notes) |
| ⌥⌘A | Toggle Audio-Only / Podcast Mode for YouTube |
| ⌃⌘L | Open YouTube Music Lyrics drawer |
| ⌘, | Settings |
| ⌘[ / ⌘] | Back / Forward |
| ⇧⌘H | Home |
| ⌘R | Reload |
| ⌘P | Music: Play / Pause |
| ⌘← / ⌘→ | Music: Previous / Next |
| ⌃⌘S | Toggle Up Next |
| ⌃⌘M | Mini Player |
| ⌥⌘T | Hide or keep the toolbar. While hidden, point at the window's top edge to call it. |
| ⇧⌘F | Focus Mode |
| ⌃⌘F | Window full screen |
| ⌥⌘. / ⌥⌘, | Speed up / Slow down |
| ⌥⌘0 | Normal speed |

## Build from source

Requires Rust and Xcode Command Line Tools. The first build downloads and verifies the pinned Sparkle framework.

```sh
./scripts/run.sh                        # debug build and launch
./scripts/install.sh --open             # optimized build into /Applications
./scripts/make-dmg.sh [--update-cask]   # target/DooTube.dmg (and Casks/dootube.rb sha256)
```

For releases, `./scripts/make-dmg.sh --update-cask` uses the **com.dootube.app** Sparkle signing key in the maintainer's Keychain. Add the version's notes to `CHANGELOG.md` first. Publish `target/appcast.xml`, `target/DooTube.dmg` and `target/DooTube.dmg.sha256` together on the corresponding GitHub release. Keep a secure backup of the signing key outside the repository.

## More

[Implementation](docs/implementation.md) · [Verification](docs/verification.md) · [Changelog](CHANGELOG.md) · [MIT License](LICENSE)
