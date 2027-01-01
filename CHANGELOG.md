# Changelog

## 0.10.10 — 2027-01-01

- Links embedded in text are excluded from search suggestions.
- Switching between YouTube and Music clears old search suggestions.
- Pressing Escape while previewing a suggestion restores the typed search.
- Focusing an empty Search field shows recent searches.

## 0.10.9 — 2027-01-01

- The toolbar adapts gradually as the window narrows. Search stays readable and YouTube and Music switch to icons without hiding toolbar actions.
- Pasted links stay out of search suggestions, even when DooTube can’t open them. Editing disables previous suggestions immediately so a click or arrow key can’t submit an old result.
- Focusing Search, including with ⌘L, closes open drawers without taking focus away from the search field.

## 0.10.8 — 2026-12-28

- If DooTube crashes from an internal error, the reason is saved to `~/Library/Logs/DooTube/crash.log`. It stays on your Mac.

## 0.10.7 — 2026-12-27

- Settings → Appearance → App font changes text across DooTube, including YouTube, YouTube Music and the Mini Player, without reloading. Choose System, Rounded, Serif, Sukhumvit Set (Thai), or a font installed on your Mac. Existing Mini Player font choices carry over; if a font is unavailable, DooTube uses System without forgetting your choice.
- Appearance groups theme, toolbar and motion options and previews YouTube and Music separately. An invalid HEX value stays in the field with an explanation below it.
- Search suggestions stay in place while you type, and Escape closes them without a late reply reopening them. The search focus outline appears immediately. An empty field shows up to eight recent searches from this session; use the arrow keys to choose one.
- Mini Player puts artwork beside the track and its controls and fades the artwork separately. When nothing is playing, the last track has a labeled Continue Listening button. Controls stay visible and support keyboard navigation; Reduce Motion stops the playback bars immediately.
- A small grip marks the hidden toolbar. YouTube and Music have full-width click targets with a sliding highlight, and toolbar buttons light up from the center. Reduce Motion keeps the state changes without the slides.
- Settings switches show a dash for off and a checkmark for on. The thumb stretches toward the next state while held.
- Up Next animates individual edits, and brief notices appear near the top of the window.

## 0.10.6 — 2026-12-24

- Connecting Google for playlist tools no longer drops the sign-in reply when the browser sends it a moment late.
- Searches that start with words such as “data:” or “file:” now search instead of being rejected as links.

## 0.10.5 — 2026-12-23

- Hide the toolbar with ⌥⌘T, its first button, or Settings → Appearance, and the page fills the window. Point at the window's top edge, or press ⌘L, and the toolbar floats down over the page; it leaves when the pointer does. Saving a video brings it down for a moment too.
- The page is now a rounded card in a frame tinted with your accent, which follows the video with the Ambient accent.
- Drawers, the command palette, search suggestions, notices and the floating toolbar are Liquid Glass on macOS 26 and later, tinted with your accent. Earlier versions keep solid panels, which now follow the accent too. Search suggestions use brighter text.
- ⌘L outlines the search field again.
- Settings switches now move when clicked: in 0.10.4 a click jumped straight to the new position. The knob slides across, spreads your accent along the track and draws a tick, and a quick second click turns it around mid-slide. The glow and halo are gone.
- Toolbar buttons sink while held and rise when released, and light sweeps across them under the pointer. The headphones stay lit while Audio-Only is on, and the YouTube/Music highlight slides more smoothly.

## 0.10.4 — 2026-12-23

- Upgraded native motion with crisp ease-out curves, symmetric drawer slide-outs, command palette and suggestion transitions, staggered list entrances, and full Reduce Motion support.
- Replaced Settings checkboxes with animated pill toggle switches featuring spring sliding knobs, press stretch, hover glow, live accent tinting, and expanding halo pulses.
- Added smooth ambient accent color transitions across the toolbar, drawers, and Mini Player, plus clickable preset color swatches and tab crossfades in Settings → Appearance.
- Added tactile press feedback on toolbar buttons, pop feedback on playback/save toggles, an animated Mini Player equalizer, a linear Auto-Next countdown bar, Apple Music-style synced lyrics fading and smooth scrolling, hover/slide-out deletes in Chapters & Bookmarks, and smooth CSS micro-interactions in Transcript, Playlist, Folders, and DeArrow tools.

## 0.10.3 — 2026-12-15

- Click the house beside Back and Forward to go home in YouTube or Music.
- Turn on Settings → Tools → Look up missing Music lyrics to try LRCLIB, then lyrics.ovh, when YouTube Music has no lyrics. Timed LRCLIB lines follow playback.
- Extra lookup is off by default. When enabled, it sends the song title and artist to the services it queries while the Lyrics drawer is open.

## 0.10.2 — 2026-12-15

- Check for updates, read release notes, install and relaunch directly from DooTube with Sparkle. Daily checks are optional.
- If you use 0.10.1 or earlier, install this release manually once to enable future in-app updates.

## 0.10.1 — 2026-12-15

- Choose a custom accent in Settings → Appearance with the macOS color picker or a HEX code. Your color is saved on this Mac and included in settings backups. Dark colors are lightened for readability without changing the saved swatch.

- New monochrome ribbon app icon: solid at small sizes and glass at larger sizes. The toolbar now starts with Back and Forward and groups media controls beside the account. Home remains available from View → Home (⇧⌘H).

## 0.10.0 — 2026-12-15

- **DeArrow anti-clickbait (Settings → Connections):** opt-in replacement of clickbait video titles and thumbnails on YouTube cards and watch pages via the DeArrow API (hash-prefix lookup with automatic fallback).
- **Chapters & Bookmarks drawer (`⇧⌘B`) and Markdown export:** browse YouTube video chapters alongside local timestamp bookmarks (`⌘B`), jump to moments or delete bookmarks, and copy or save `.md` notes with `dootube://open?url=...&t=...s` deep links and matched transcript context.
- **Custom summary prompts & Ollama preset (Settings → Connections):** pick a summary prompt preset or enter custom instructions, and configure local Ollama (`http://localhost:11434/v1/chat/completions`) in one click.
- **Audio-Only / Podcast Mode (`⌥⌘A`):** collapses the YouTube watch video stage to a compact audio strip and upgrades the Mini Player with elapsed/duration time, −15s/+15s skip buttons, and a `1×/1.25×/1.5×/2×` speed toggle while playing in the background.
- **YouTube Music Lyrics drawer (`⌃⌘L`):** reads and tracks the active song's official YouTube Music lyrics with live search, a copy button, synced-line highlight & auto-scroll when timed lyrics are available, a Mini Player lyrics button, and `⌘K` lyric line search.
- **New crystal glass app icon & obsidian CI theme:** replaced the app icon with the translucent cyan/violet glass ribbon mark (`resources/icon/DooTube-source.png` → `DooTube.icns`) and harmonized the native toolbar, drawers, Mini Player, Settings accents (adding Crystal Cyan & Cobalt), and in-page tool overlays to an obsidian-navy, crystal-cyan (`#38C7FF`), and iridescent-violet (`#A385FF`) palette.
- **Toolbar quick actions & CI packaging:** added section-aware Audio-Only, Chapters & Bookmarks, and Music Lyrics buttons to the toolbar (togglable in Settings → Appearance), added `Casks/dootube.rb` with `--update-cask` in `scripts/make-dmg.sh`, and added JS tests, Cask syntax checks, and `./scripts/build-app.sh` to CI.
- **Backups, CI & Keychain hardening:** `Export/Import Tool Settings…` (v2 backup, backward-compatible with v1) now includes Timestamp Bookmarks and Music Pins; GitHub Actions CI runs `node --test tests/power/*.test.cjs`; Keychain storage uses modern `SecItem*` APIs.
- **Fixes from 0.9.0:** trimmed summary endpoint/model/client ID inputs and synced `endpoint` checks; added OAuth connect cancellation in Playlist tools; validated Subscription folder names by character count rather than UTF-8 bytes and rolled back failed saves; kept active Settings text edits from resetting and showed Keychain save status; synced menu speed shortcuts with Remember Playback Speed; added locale-agnostic transcript button lookup, ad-seek guard, Thai watched badge support, VOD timestamp bookmarking, and cleared stale Continue Listening auto-play on manual Music navigation.

## 0.9.0 — 2026-12-15

- **Timestamp bookmarks:** press ⌘B on a YouTube video, name the moment, and find it again with ⌘K. Bookmarks stay on this Mac.

- **YouTube tools in the app:** Feed, Tools and Connections in Settings add watched filtering, separate focus controls, clean search, transcript search/copy and optional summaries, subscription folders, bulk playlist tools, fine speed control, wheel volume and dislike estimates. File can import or export preferences and folders without credentials.

- **Continue Listening now plays the track it restores.** It reopened the last YouTube Music track but left it paused; the restored page now presses play once it finishes loading.
- **SponsorBlock, A–B loop, Capture Frame, and any-app shortcuts graduated from Beta.** They moved from the Beta settings pane to Playback, and the loop/capture commands sit directly in the Controls menu. Each is still off until turned on.

## 0.8.0 — 2026-12-02

- A new two-tone Play icon and a quieter toolbar give search more room, including in narrow windows.
- **Appearance** lets you pick Comfortable or Compact toolbar spacing and show or hide the Home logo, Back and Forward, Save and Picture in Picture, and the Up Next count. Changes apply immediately.
- **Music Pins** saves shortcuts to YouTube Music albums and playlists. Press ⌘D on a collection page to pin or unpin it, then find it by name in ⌘K.
- **Continue Listening** remembers the last YouTube Music track you played. Open it from the Mini Player, View, or ⌘K. If the track is still loaded, DooTube returns to it at its current position.

## 0.7.1 — 2026-12-02

- Click **Undo** after removing a video from Up Next to restore its place and watch progress. After the notice closes, **Up Next → Undo Last Removal** works until the next list edit or switch.
- Capture Frame keeps each PNG when several captures share the same video title and timestamp.
- Turning off A–B Loop clears the marked range and lets playback continue.
- Global playback shortcuts control the section that's playing. When both sections are paused, they control the open section.

## 0.7.0 — 2026-11-30

- **Settings** (DooTube → Settings…, ⌘,): a native window with General, Playback, Appearance, and Beta tabs. New choices: the section to open in (YouTube, Music, or the last one used), checking for updates automatically, the Dock badge, the Up Next countdown (3, 5, or 10 seconds), keeping playback going while the window is hidden, an accent color (Ambient, Teal, Amber, Violet, Rose, Ocean, or Lime), Reduce motion (also on when macOS reduces motion), and hiding Shorts shelves. Existing menu toggles (resume, quality, Focus Mode, Play Up Next automatically, Music in the menu bar) appear there too and stay in step with the menus.
- **Beta** features, each off until turned on in Settings → Beta:
  - **SponsorBlock**: skips sponsor and self-promotion segments marked by the SponsorBlock community, each once per video, with a notice. Only the first four hex digits of the video ID's SHA-256 are sent.
  - **A–B loop**: Controls → Beta → Set Loop Start (⌥⌘[) and Set Loop End (⌥⌘]) repeat that part of the playing video; Clear Loop (⌥⌘\\) stops. Loading another video ends the loop.
  - **Capture frame** (⌥⌘C): saves the playing video's picture as a PNG in Pictures → DooTube, named after the video and time, and copies it.
  - **Shortcuts in any app**: ⌃⌥⌘P plays or pauses, ⌃⌥⌘] skips, ⌃⌥⌘[ goes back. They control Music when it has a track, otherwise the YouTube video.

## 0.6.0 — 2026-11-30

### A livelier, more modern look

- **New app icon**: a dark teal squircle with a glowing, rounded play mark and a single amber dot.
- **Ambient accent**: the toolbar's lit edges, the Up Next panel, and the Mini Player take the dominant color of the open video's thumbnail (or Music's artwork) and crossfade as it changes. Gray pictures keep the icon's teal.
- **Saving feels like saving**: the page shrinks into the Up Next button, which hops with its count. Adding from a link's context menu hops too.
- **Up Next** springs in from the right and fades out. Rows show how far each saved video was watched, as a bar on the thumbnail and a percentage, and Play and Remove buttons appear under the pointer.
- **Command palette** (File, ⌘K): one box that finds any menu command (with its shortcut), every saved video in every list, and the other lists. ↑/↓ and Return, or click.
- **Sections switch with motion**: the lit pill slides between YouTube and Music with a slight overshoot, and the pages crossfade.
- **Equalizer bars** dance beside Music while it plays.
- **Mini Player, redesigned**: borderless and rounded over the track's blurred artwork, with a seek bar. The title gives way to the controls under the pointer. Dropped anywhere, it glides to the nearest screen corner.
- **Notices** have an icon (amber for problems), spring up, and fade away.
- **Haptics**: a Force Touch trackpad taps as a dragged Up Next row passes each gap, and once more when it drops.
- **Loading** shows the app icon breathing in a soft glow instead of a spinner.

### Features

- **Resume where you left off** for every YouTube video, not only saved ones: DooTube remembers the last 300 videos in the page's own storage, so videos opened from YouTube's feeds resume too. Links that name a time still start there. Controls → Resume Videos Where You Left Off turns it off.
- **Focus Mode** (View, ⇧⌘F) hides comments, suggested videos, and end-screen cards on watch pages.
- **Video Quality** (Controls): Auto, 2160p, 1440p, 1080p, 720p, or 480p. Each video plays at that quality, or the best one it offers below it.
- **Sleep Timer** (Controls): pause after 15, 30, 45, or 60 minutes, or when the current video or Music track ends. YouTube's autoplay countdown is cancelled too. Music has no end-of-track event, so that choice pauses a moment into the next track.
- **Mini Player** (View, ⌃⌘M): a floating window with YouTube Music's artwork, track, and controls. Click the artwork to return to Music. While it is open, Music keeps playing when the main window is closed, minimized, or hidden.
- **Lists**: Up Next → Lists opens, creates, renames, and deletes lists; the drawer shows the open list's name. File → Export Lists… saves every list as JSON; Import Lists… adds the videos from such a file to the lists of the same names. Imports keep only YouTube links.
- **Open links from other apps**: Services → Open in DooTube for a selected link, `open -a DooTube <link>`, and `dootube://open?url=…` / `dootube://search?q=…` links. A link that launches DooTube opens instead of Home.
- **Update check**: once a day DooTube asks GitHub's API for the latest release and shows a notice when a newer one exists. DooTube → Check for Updates… checks now, or opens the download page once an update is known.

## 0.5.0 — 2026-11-14

- Right-click a video link on a YouTube or YouTube Music page for **Add to Up Next** and **Play Next** (right after the open video, or first when the open page isn't saved). A link that is already saved says so.
- New look for the native chrome, using the app icon's teal and amber instead of YouTube red. The bar is a row of equal-height glass capsules with a thin teal edge and a soft glow: the app icon (Home) and Back/Forward on the left; the YouTube/Music switch beside search in the center; Save/Picture in Picture/Up Next and the account photo on the right. Icons and labels are larger, toolbar buttons light up under the pointer, and the search capsule brightens while it has focus. The window no longer opens with the search field focused; press ⌘L.
- Up Next is a floating rounded panel rather than a full-height drawer, and its empty hint wraps instead of being cut off. Notices and search suggestions share the same rounded, hairline-edged surface.

## 0.4.3 — 2026-11-11

- The toolbar underlines the selected YouTube or Music section and keeps more room for search in narrow windows. Up Next rows show longer titles and whether each item is YouTube or Music, and the empty drawer explains how to save a video.
- Controls → Play Up Next Automatically is opt-in. When a saved, non-live YouTube watch video finishes outside an ad and has a following entry, a five-second countdown offers Play Now and Cancel before opening that entry with its saved resume position. YouTube watch entries continue in the same page; if that navigation is unavailable, the normal opening path may leave playback paused. Escape, native navigation, switching sections, hiding or minimizing the window, and entering video fullscreen cancel the countdown; YouTube's own in-page autoplay does not. Queue entries are not removed or reordered.
- A YouTube Music menu-bar item appears when a track is available, with track artwork in its menu, Play/Pause, Next, Previous, and a shortcut to Music. View → Show Music in Menu Bar controls it.

## 0.4.2 — 2026-10-31

- Search suggestions as you type: ↑/↓ to move through them, Enter to search, Escape to close, or click one.
- Full screen keeps the letterbox pure black: no grey bands from the page background or ambient mode.

## 0.4.1 — 2026-10-31

- Signing out now updates the account button: DooTube checks YouTube's `SAPISID` session cookie instead of `LOGIN_INFO`, which YouTube keeps after sign-out.
- Playback speed up to 4×: Controls → Speed Up (⌥⌘.), Slow Down (⌥⌘,), and Normal Speed (⌥⌘0). The chosen speed carries over to the next video.
- Shorts shelves are hidden in Home, Subscriptions, and search. The guide's Shorts entry still opens Shorts.
- The Dock icon shows how many videos are in Up Next.
- No more system beep for player keys YouTube handles, such as T (theater) and F (full screen).
- Licensed under MIT.
- CI on GitHub Actions (macOS): format, Clippy, and tests on every push and pull request.
- `scripts/make-dmg.sh` also writes `DooTube.dmg.sha256` for the release page.
- Split `src/main.rs` into one module per app area (window, panes, sidebar, queue, page state, account, navigation, notices, lifecycle). No behavior change.
- Removed the leftover Cinema prototype (`design-preview/`, root `tokens.css`).

## 0.4.0 — 2026-10-29

Published on GitHub; it also carries the unpublished 0.3.0 changes below.

- Back to a YouTube-like app: DooTube opens straight into YouTube's own home feed, and the YouTube and YouTube Music guides (Home, Shorts, Subscriptions, You; Home, Explore, Library) are shown again. Only the sites' headers stay hidden.
- Removed Cinema Home and its local web view, font, and assets; one less web process at launch. The brand button and ⇧⌘H open the section's provider home.
- The native bar is one 52-point row in the titlebar, beside the traffic lights: Back/Forward, sections, centered search, Save, PiP, Up Next, and account. It is clear over the page color; window and drawer colors follow YouTube's dark theme. The Up Next count hides when the queue is empty.

## 0.3.0 — 2026-10-25

Locally installed at `/Applications/DooTube.app` after clean checks and signature verification. The published GitHub release remains 0.2.3; no 0.3.0 public download has been published.

- Promoted the approved Cinema design into the real app: bundled Cinema Home, Netflix-inspired display typography, current-media imagery, and a saved-video shelf driven by the actual Rust state. An empty queue is shown honestly; prototype samples are not shipped.
- Replaced the persistent split sidebar and standard toolbar with a dark native Cinema bar and an on-demand Up Next drawer. The official YouTube/Music web views, account session, queue file, native menus, fullscreen stage, and PiP commands are retained.
- Cinema Home has its own nonpersistent local web view, restricted document/bridge origin, and bundled fonts/styles/scripts; no local server or Electron runtime is required.
- Opening a provider destination or a search/link after a first-load failure now replaces the old error with the loading state while the new request is pending. A previous repeated-web-process error is cleared too; a new failure still offers Try Again.
- The separate `design-preview/` remains a reference prototype. Its sample content is not used by the app; production assets and tokens live in `resources/cinema/`.

## 0.2.3 — 2026-10-24

- A video saved to Up Next resumes where you left it: while it plays on YouTube, DooTube notes the position (every 15 seconds, and when it pauses, ends, or you leave the page), and opening it from Up Next starts there. Near the start or the last 20 seconds it starts over. Music, Shorts, and live links open as saved.
- The Dock icon's menu shows what YouTube Music is playing with Play/Pause, Next, and Previous.
- Up Next rows show each video's thumbnail. Drag a row to reorder Up Next, or drag it out of the sidebar to use its video link elsewhere; Move Up and Move Down are still in the row's menu.
- The Now Playing card is separated from the sidebar list by a hairline, with a clearer play control and larger click targets. Switching play and pause no longer redraws the cover. The first-load state names what is loading.
- Added Now Playing for YouTube Music: while the YouTube section is shown, the sidebar shows the playing track's artwork, title, and artist with Previous, Play/Pause, and Next; click the artwork to go to Music.
- Added a Controls menu (Play/Pause ⌘P, Next ⌘→, Previous ⌘←) that controls YouTube Music from either section. Next and Previous step aside while you're typing, so ⌘←/⌘→ still move the cursor.
- YouTube Music now offers next and previous to the system's media controls by pressing its own player-bar buttons.

## 0.2.2 — 2026-10-24

- Added a Home button next to Back/Forward and View → Home (⇧⌘H). The three now sit together at the leading edge of the toolbar, like Finder and Safari.
- The toolbar no longer repeats the page title, which crowded the controls on video pages. The window title (Window menu, Mission Control) and saved Up Next titles drop YouTube's unread-notification count, such as `(1) `.
- The strip behind the toolbar takes the page's own background color, so the toolbar no longer sits on a gray band above YouTube's dark page.
- The search field clears a previous query when you leave the results page.
- Aligned the Up Next sidebar heading with the rows below it.
- Pressing F starts the full-screen zoom in about 0.3 s instead of 0.7 s: the page snapshot that stands in for the page is now taken at standard resolution, which WebKit paints about five times faster with a 60 fps video playing.
- Leaving full screen no longer flashes the video back to the frame from when full screen began while the page lays out again; the current frame stays in place instead.
- When a page's web process crashes or macOS reclaims its memory, the page reloads on its own like in Safari instead of showing "Can't Reach YouTube". If it happens again within a minute, the section says a problem repeatedly occurred and offers Try Again.

## 0.2.1 — 2026-10-24

- Fixed F making the whole page full screen instead of the video: YouTube requests full screen on the page and only reacts when `onfullscreenchange` exists, which disabling WebKit's own full screen had removed.
- Pressing F repeatedly now reverses the zoom from wherever it is instead of dropping presses or jumping.

## 0.2.0 — 2026-10-24

- Video full screen (F or the player's button) now fills the screen with only the video instead of putting the app window in full screen, zooming smoothly out of and back into the page.
- The toolbar shows the Google account's photo, and the account menu combines photo, name, and email into one header.
- Added `scripts/make-dmg.sh` and a downloadable `DooTube.dmg` on GitHub Releases.
- Added a custom DooTube app icon, editable SVG source, and reproducible ICNS/preview renderer.
- Added `scripts/install.sh` to build and install an optimized, ad-hoc-signed DooTube in Applications, register it with Launch Services, and optionally launch it with `--open`, preserving existing sign-in and website data.
- Replaced the browser-style button row, URL field, and status line with native Mac chrome: a unified toolbar (sidebar toggle, Back/Forward, search/link field, Save to Up Next) and a source-list sidebar with Home, Shorts, and Up Next.
- YouTube's website masthead and guide are hidden because the native toolbar and sidebar replace them; the official player and page content are unchanged. YouTube now follows the system light/dark appearance.
- Up Next shows saved video titles, highlights the open video, and supports click to open plus context-menu and menu-bar Move Up/Down and Remove. The same video in another link form is no longer saved twice.
- The app opens YouTube Home at launch; first-load failures show a Try Again state, and messages appear as a dismissible bubble instead of a permanent status line.
- Removed the "Open / Search", "Reload", "Show Up Next", and pasted-URL fallback for Save; reload is Command-R and saving works on the open video page.
- Added separate YouTube and YouTube Music sections (toolbar switch, Command-1/2), each with its own web view, sidebar destinations, and search; links open in their own section. Only one section plays at a time.
- Added in-app Google sign-in through Google's official page, shared by both sections, with an account toolbar menu (Sign In, Switch Account, Sign Out). Google's sign-in pages no longer offer passkeys, which macOS rejects in embedded web views and which left the flow stuck on a "check Bluetooth" error; Google goes straight to password and other verification.
- Tightened in-app sign-in navigation to an exact allowlist of Google's published regional domains, and generated passkey suppression's host check from the same list; allowed sign-in popups remain in the current web view.
- The account menu shows the active YouTube account's display name and email or channel handle, fetched from YouTube's same-origin session and kept in memory only.
- The player's full-screen button now works, and a Picture in Picture toolbar button and View menu command (Control-Command-P) float the playing video; a video in Picture in Picture keeps playing when the window is hidden or minimized.
- Reworked both full-screen transitions: web views use an auto-resizing container, and native window full screen uses AppKit's auto-hiding menu bar and toolbar while keeping fullscreen geometry separate from the saved normal frame.
- Documented the video formats WebKit offers YouTube on the verification Mac (H.264, VP9, VP9 HDR; no AV1).

## 0.1.0 — 2026-10-23

- Added the Rust/AppKit Watch app with an official YouTube `WKWebView` surface, native search/link input, navigation controls, and saved manual Up Next URLs.
- Added collapsible queue controls, native menus, startup search/link input, input validation, visible errors, and app-owned state persistence.
- Added local macOS build/run scripts and an ad-hoc-signed `DooTube.app` bundle with a 14.2 deployment target, high-resolution rendering, and no added privacy permissions or ATS exceptions.
- Preserved the original design/architecture history and documented the implementation/data boundaries.
- Verified the frozen optimized local bundle builds without warnings, launches, loads public search/video pages, rejects a non-YouTube startup URL, passes strict code-signature verification, and matches the 14.2 binary/bundle minimum. Recorded isolated in-process queue/resize/lifecycle-method smoke separately from read-only native window observation. Actual video playback, smoothness, and user-driven native input remain unverified because the required live-control grant returned `no-ui`. See [Verification](docs/verification.md) for fingerprints and precise limits.

YouTube Music, EQ, auto-next, custom playback controls, and background audio are not included.
