# PaperView desktop — developer notes

> How the app is built and why (written for the original Windows build; the Linux port notes are at the end). For what the app does and how to install it, see the [README](../README.md).


A lightweight, fast-starting PDF viewer for Windows, in the spirit of
[Sumatra PDF](https://www.sumatrapdfreader.org/): small binary, near-instant
startup, low memory. Built with Rust, [egui](https://github.com/emilk/egui)
(immediate-mode GUI, no bundled runtime) and Google's
[PDFium](https://pdfium.googlesource.com/pdfium/) for rendering.

**Viewer only** — no annotation, no form filling, no editing.

## Status

Phase 1 (MVP) + Phase 2 — done:

- Open a PDF via file dialog, drag-and-drop, or command line (`paperview.exe file.pdf`)
- **Tabs**: every file opens in its own tab (browser-style strip with a Home
  pill; click to switch, `×`/middle-click/`Ctrl+W` to close, `Ctrl+Tab` /
  `Ctrl+Shift+Tab` to cycle). Open tabs are restored — parked behind the
  landing page — on the next launch.
- **Tiered toolbar**: clusters fold onto extra rows at fixed widths (no
  overlap, no mid-word wrapping); infrequent actions (rotate, save as, file
  location, cloud save, theme, close/home) live in the `⋯` menu
- Crisp page rendering (hi-dpi aware); zoom anchors on the mouse cursor
- **Continuous scroll** (default): pages flow into each other, Sumatra-style —
  the wheel carries you straight into the next page
- **Single-page mode**: wheeling past the bottom/top edge flips the page
- Page navigation: buttons, jump-to-page box, thumbnails, **table of
  contents sidebar** (document outline, TOC button), `PgUp`/`PgDn`,
  `←`/`→`, `Home`/`End`, `↑`/`↓` line scrolling, `Space`/`Shift+Space`
  screenfuls (flips the page at the edges in single-page mode)
- **Clickable links**: internal jumps and external URLs (pointer cursor +
  URL tooltip; `Alt+←`/`Alt+→` walk the jump history)
- **Password-protected PDFs**: a prompt appears for encrypted files
- **Per-file memory**: every file reopens at the page/zoom/rotation you left
  it at (Sumatra-style)
- **Annotations**: existing highlight/note/form appearances in the PDF are
  rendered
- Zoom: `Ctrl` `+`/`-`/`0`, `Ctrl`+scroll wheel, fit-to-width and fit-to-page modes
- **Thumbnail sidebar** (☰) with click-to-jump and current-page highlight
- **Text selection & copy**: click-drag to select (across pages in continuous
  mode), double-click selects a word, `Ctrl+A` selects everything, `Ctrl+C` or
  right-click → Copy puts it on the clipboard, `Esc` clears. Coordinates
  respect each page's CropBox, so print-layout PDFs highlight correctly.
- **Rotate** (toolbar `Rotate L` / `Rotate R`): turns the whole document in
  90° steps — selection, search highlights, and thumbnails all follow
- **Save as** (`Ctrl+S` or right-click): copies the open PDF anywhere — handy
  for files fetched from the cloud cache
- **Printing** (`Print…` toolbar button or `Ctrl+P`): the system print dialog
  (printer choice, page range, copies via the driver), then an **accurate
  in-app print preview** built from the chosen printer's real paper metrics —
  page through the range on a paper mock-up before committing. Pages are
  rasterized by PDFium at printer resolution (capped at 300 dpi), auto-rotated
  to the paper orientation, and printed on a background thread with progress
  in the status bar. (Windows 11's own dialog preview pane only supports
  WinRT-pipeline apps, hence the in-app preview.)
- **Open file location** (right-click on the page or on a Recent entry):
  reveals the file in Explorer
- **Text search** (`Ctrl+F`): case-insensitive, whole document, incremental
  scan (no freeze on huge files), yellow highlights + orange active match,
  `F3`/`Shift+F3` cycling
- **Dark mode** toggle (☀/🌙) with Light / Dark / System options — follows
  the system theme until you choose
- **Session persistence**: window size/position, view mode, zoom, theme,
  sidebar state, recents list, cloud credentials
- **Landing page** on every plain launch (opening a PDF directly skips it):
  a **Recent** tab with your last 20 files (click to reopen, ✕ to remove) and
  a **Saved ☁** tab backed by Backblaze B2 — the `Home` toolbar button
  returns to it
- **Auto-save to cloud**: optionally (on by default, toggle in the Saved
  tab's stats sidebar) every PDF you open is uploaded automatically when it's
  at or under a size limit (default 20 MB) — already-saved files and files
  opened from the cloud cache are skipped
- **Save to cloud**: `☁ Save` uploads the open PDF to a private
  [Backblaze B2](https://www.backblaze.com/cloud-storage) bucket (10 GB free);
  the Saved tab lists, downloads, and opens them on any launch. A stats
  sidebar shows the connected bucket, storage used/left (against the 10 GB
  free tier), file count, largest file, local cache size, live download
  progress with speed, and last measured transfer speeds. Drop PDFs (several
  at once) onto the Saved tab to queue uploads; row checkboxes enable batch
  Download and batch Delete (two-step confirm — deletes are permanent). Setup: create
  a bucket + application key on Backblaze, paste Key ID / application key /
  bucket name into the Saved tab, Connect. Credentials are stored **locally in
  plain text** in PaperView's settings file; downloads cache under
  `%LOCALAPPDATA%\PaperView\cloud`.
- **Crisp rendering at any zoom**: pages are painted on the physical-pixel
  grid at the texture's exact size — no sub-pixel resampling blur at odd
  zoom levels like 88 %

- **PDF file association**: `⋯ → Register as PDF viewer` (or
  `paperview.exe --register`) adds PaperView to Windows' "Open with" list for
  `.pdf` — per-user (HKCU), no admin, undo via the same menu or
  `--unregister`. Pick it once with "Always" to make it the default; re-run
  registration if you move the exe.
- **Portable packaging**: `py scripts/package.py` builds
  `dist/PaperView-portable.zip` (exe + pdfium.dll + notes, ~7 MB zipped) —
  unzip anywhere and run; settings stay in `%APPDATA%\PaperView`.

All three phases of the original roadmap are complete. (A classic installer
remains optional — the portable zip plus in-app registration covers the
workflow.)

## Running it

PaperView needs `pdfium.dll` next to `paperview.exe` (it is **not** bundled):

1. Download `pdfium-win-x64.tgz` from the latest
   [bblanchon/pdfium-binaries release](https://github.com/bblanchon/pdfium-binaries/releases)
   (direct link: <https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-win-x64.tgz>).
2. Extract it (`tar -xzf pdfium-win-x64.tgz`) and copy `bin\pdfium.dll` next to
   `paperview.exe`.

For development, a copy of `pdfium.dll` in the repository root (git-ignored)
also works — the app looks next to the executable first, then in the working
directory, then on the system path. `cargo run` and `cargo test` both rely on
the repo-root copy.

This project was built and tested against PDFium `chromium/7961`
(v152.0.7961.0) with `pdfium-render`'s `pdfium_latest` bindings. If a future
DLL drops symbols the bindings expect, binding fails at startup with a clear
error — pin the DLL to a matching release in that case.

## Keyboard shortcuts

| Keys                | Action                          |
| ------------------- | ------------------------------- |
| `Ctrl+O`            | Open file                       |
| `PgDn` / `→`        | Next page                       |
| `PgUp` / `←`        | Previous page                   |
| `Home` / `End`      | First / last page               |
| `Ctrl` `+` / `-`    | Zoom in / out                   |
| `Ctrl+0`            | Zoom to 100 %                   |
| `Ctrl`+scroll wheel | Zoom (anchored on the cursor)   |
| `Ctrl+F`            | Focus search box                |
| `Enter` (in search) | Search / next match             |
| `F3` / `Shift+F3`   | Next / previous match           |
| `Ctrl+C`            | Copy selected text              |
| `Ctrl+A`            | Select all text                 |
| `Ctrl+S`            | Save a copy (Save as)           |
| `Ctrl+Shift+S`      | Save a copy (Save as)           |
| `Ctrl+P`            | Print                           |
| `Ctrl+W`            | Close tab                       |
| `Ctrl+Shift+T`      | Reopen last closed tab          |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab   |
| `↑` / `↓`           | Scroll by lines                 |
| `Space` / `Shift+Space` | Scroll a screenful (page-flips at edges in single mode) |
| `Alt+←` / `Alt+→`   | Back / forward in jump history  |
| `Esc`               | Clear selection, then search    |

Drag a `.pdf` onto the window to open it. In single-page mode, scrolling past
the bottom of a page flips to the next one (and past the top, back).

## App icon

The icon (page + fold + PDF badge in the app's blue) is generated by
`py scripts/make_icon.py` (Pillow) into `assets/`: a multi-size
`paperview.ico` embedded into the exe at link time (`build.rs` +
`windres` from `~/.cargo/gnu-binutils`, using `cat` as the preprocessor since
the .rc has no directives), and `icon_128.rgba` embedded as the runtime
window/taskbar icon.

## Building from source

```
cargo build --release
```

The binary lands in `target\release\paperview.exe`; put `pdfium.dll` next to it
(the release profile uses fat LTO + strip for a small binary).

### Notes for the GNU toolchain (no Visual Studio required)

This project builds on `stable-x86_64-pc-windows-gnu`, which needs no Visual
Studio Build Tools. Two machine-setup wrinkles were solved via
`docs/windows-gnu-cargo-config.toml`, copied into `%USERPROFILE%\.cargo\config.toml`
(it holds per-machine paths, so it isn't checked in as the project's own config; MSVC
builds ignore all of it):

1. **dlltool needs an assembler.** The `windows-*` crates use `raw-dylib`
   linking, for which rustc invokes `dlltool.exe`. Rustup bundles a GNU
   dlltool but *not* the GNU assembler (`as.exe`) it silently spawns — without
   binutils installed it fails with a bare `CreateProcess` error. Fix:
   `~/.cargo/gnu-binutils/` holds `dlltool.exe` + `as.exe` (plus their four
   runtime DLLs: libintl, libiconv, zlib, zstd) extracted from the MSYS2
   `mingw-w64-x86_64-{binutils,gettext-runtime,libiconv,zlib,zstd}` packages —
   no MSYS2 installation, just the files. `-C dlltool=` points there.

   *Do not* substitute `llvm-dlltool` (tempting, since rustup's `llvm-tools`
   component ships it inside `llvm-ar`): its short-import objects mixed with
   MinGW-style import libraries make GNU ld emit a corrupt import-descriptor
   table, and depending on link layout the binaries **segfault before
   `main()`** (the loader stops fixing up IAT slots mid-table). Linking with
   LLD instead of GNU ld reshuffles but does not fix this. All-GNU import
   objects are the reliable configuration.

2. **A missing import library.** Rustup's self-contained MinGW ships a
   curated subset of Windows import libraries; `shlwapi` (linked by the
   `webbrowser` crate) is not in it. `~/.cargo/gnu-import-libs/libshlwapi.a`
   was generated from the system DLL's export table with
   [scripts/gen_implib.py](scripts/gen_implib.py) and is added via `-L`:

   ```
   py scripts/gen_implib.py shlwapi %USERPROFILE%\.cargo\gnu-import-libs %USERPROFILE%\.cargo\gnu-binutils\dlltool.exe
   ```

### Dependency footprint

- `pdfium-render` is built with `default-features = false` — its default
  `image_latest` feature would pull the `image` crate's full codec stack
  (including AVIF). PDFium renders straight into an RGBA buffer that egui
  uploads as a texture; no image crate needed.
- `eframe` is built with the `glow` (OpenGL) backend instead of the default
  `wgpu` — smaller and faster to start for a 2-D app.
- A png-only copy of `image` still rides along via eframe/arboard (window
  icons, clipboard) — that's upstream's call, and it does not include the
  heavyweight codecs.
- `accesskit` (screen-reader support) is enabled.

## Tests

```
cargo test
```

`tests/render_smoke.rs` binds PDFium headlessly, opens
`tests/fixtures/sample.pdf` (3 pages, generated by
`tests/fixtures/make_fixture.py`), renders pages, and checks pixel statistics —
including a red-vs-blue check that would catch BGRA/RGBA channel swaps.

## Licenses of bundled/linked components

- PDFium: BSD-3-Clause (Google); `pdfium-render`: MIT/Apache-2.0;
  egui/eframe: MIT/Apache-2.0; rfd: MIT.
- Noto Sans / Noto Serif (bundled in `assets/fonts`): SIL Open Font License 1.1.
- Reading faces in `assets/fonts/reading` (Literata, Merriweather, EB Garamond, Lora,
  Source Serif 4, Noto Sans bold/italic, Atkinson Hyperlegible, OpenDyslexic): all SIL
  Open Font License 1.1, licence texts alongside. Made from the Google Fonts repository
  (OpenDyslexic from its own) by `scripts/make_reading_fonts.py`: variable fonts
  instanced at 400/700, trimmed to Latin, Greek and Cyrillic, hinting dropped.

## Linux port and redesign (v0.2)

**Building on Linux.** `scripts/fetch-pdfium.sh` downloads PDFium (bblanchon/pdfium-binaries)
into `vendor/pdfium` and links it next to the debug and release binaries; `cargo build`.
`scripts/install-linux.sh` installs into `~/.local/opt/paperview` and registers a desktop entry.

**Platform split.** `assoc` (registry vs desktop entry in `~/.local/share/applications`) and
`print` (Win32 dialog + GDI vs CUPS `lp`) each have per-OS backends behind the same calls.
On Linux the print options (printer, copies, range) live in PaperView's own print preview,
and the PDF goes to CUPS as-is. Downloaded cloud documents live in
`$XDG_DATA_HOME/paperview/cloud` (not `/tmp`, which the old fallback used).

**Design system.** `src/ui/theme.rs` holds the Android app's Paper/Slate/Ink palettes
(light and dark, values copied from `Theme.kt`) and the type scale; `src/ui/widgets.rs`
the components (section heading, hairline, row, text tabs, switch, buttons, fields).
Screens compose those. Fonts are bundled because egui can't use system fonts; icons come
from egui's bundled emoji/icon fonts — check a glyph exists before using it (arrows and
`⋮` don't, and render as boxes).

**Screens.** `app/chrome.rs` (top bar with document tabs, search row, bottom bar, ☰ menu,
toasts), `app/library.rs` (cover shelf, Cloud page — only shown when a bucket is saved
and the Cloud tab switch is on), `app/settings.rs`, `app/peek.rs`. Covers render on a
worker thread (`covers.rs`).

**Peek.** One spot per document, stored page-relative (`page`, fraction down it, zoom
mode). Hold Q / the eye shows it and restores the exact scroll offset on release; tap
jumps there and back; Shift+Q saves or moves it. A held peek is never written back as
the reading position. Press and release inside one frame still counts as a tap.

**UI tests without touching the desktop.** Debug builds read `PAPERVIEW_AUTOMATE`, a
`;`-separated script of real egui input (`key shift+Q tap`, `click X Y`, `scroll -200`,
`type …`, `shot NAME`, `dump`), see `app/automate.rs`. Run it on an invisible screen:

    PAPERVIEW_AUTOMATE="wait 1500; key Q down; wait 600; dump; shot peek; key Q up; quit" \
    PAPERVIEW_SHOTS=/tmp/shots PAPERVIEW_SIZE=1100x1000 XDG_DATA_HOME=/tmp/pv-test \
    dbus-run-session kwin_wayland --virtual --width 1280 --height 1100 \
      --exit-with-session="target/debug/paperview some.pdf"

Always wrap it in `dbus-run-session`: a nested KWin on your real session bus marks your
desktop KWin's global shortcuts (Alt+Tab, Alt+F4, layout switching…) as gone when it exits.
Use a throwaway `XDG_DATA_HOME`: eframe restores window size and scroll positions from
its saved state, which makes click coordinates drift between runs.

**Covers and big folders.** Covers are cached as PNGs in `$XDG_CACHE_HOME/paperview/covers`
(keyed by path, size and mtime) by one worker thread with two queues: on-screen tiles
first, folder preparation behind. Uploads are capped per frame, textures past 240 are
evicted (they reload from disk), and shelves skip off-screen rows. Folders show a
"Preparing covers" progress state until every cover is on disk.

**Measuring.** `cargo build --profile perf` is release-optimised with the test driver
compiled in; the driver's `perf start` / `perf stop` steps report frame times. Scrolling
a 180-PDF folder: avg 16.7 ms, max ~18 ms per frame, first and later launches alike.

## Reading options, page jumps, full screen (v0.4)

**Typography.** `ReadingStyle` (in `app/reader.rs`) is the face, size, line spacing,
margins and paragraph style, saved as one string under `reading`. `block_job` sets a
block as an egui layout job; the Settings sample page uses the same function. Each face
has its own size correction (`BookFont::scale`) so 18 looks like 18 in every face.

**Jumps.** Pages are laid out a few ms per frame, so a page or place may not exist yet.
A jump is a `Seek`: `Page(n)` (the page box), `Mark` (chapter, progress line) or `Place`
(the reading position after the layout changed). Pending jumps lay out in bigger slices
until reached; only `Place` blanks the page meanwhile ("Finding your place…"). Optimised
build, War and Peace: place found in ~0.2 s, all ~2,700 pages in ~2 s.

**Full screen.** `immersive` skips the title bar, tabs, bars and sidebars; a floating
pill (`immersive_controls`) shows for 2.2 s after the pointer moves, and the pointer hides.
The continuous PDF view now keeps its spot across any resize (`resize_anchor`), which
full screen made obvious.

## Releases and polish (v0.5)

**Releasing.** Publishing a GitHub release runs `.github/workflows/release.yml`: it builds on
Ubuntu 22.04 (glibc 2.35, so the binary runs on distros from about 2022 on), runs the tests,
and attaches `PaperView-linux-x86_64.tar.gz` from `scripts/package-linux.sh` (program,
PDFium, `install.sh`/`uninstall.sh` from `packaging/linux`, licences). The asset name has no
version, so `releases/latest/download/…` and the one-line `install.sh` at the repo root
always get the newest. Linux uses rustls (Mozilla roots built in) instead of OpenSSL, so
the binary needs nothing beyond glibc and the usual desktop libraries.

**Missing files.** The covers' stat thread reports a file as gone when it's missing but its
folder exists (deleted or renamed); such files leave Recents and the Books shelf. A missing
folder usually means an unplugged drive, so those stay, marked "Not available", and can
still be removed from the right-click menu.

**Ctrl+C.** egui-winit turns Ctrl+C / Ctrl+X into `Event::Copy` / `Event::Cut` instead of
key presses, so copy listens for the event; the test driver does the same translation.

**Parked tabs** keep a scroll that hadn't happened yet (a restored session's tabs are
parked before their first frame), so they reopen at their remembered page.

## Cloud accounts (v0.6)

**Shape.** `src/cloud/` holds one `Backend` trait (list, get, put, delete, rename, mkdir)
and five implementations: `folder.rs`, `webdav.rs`, `s3.rs` (SigV4 signing, checked
against AWS's published examples in its tests), `b2.rs` (native API, `.bzEmpty` folder
markers) and `sftp.rs` (SFTP v3 over the system `ssh -s host sftp`, with reads and writes
pipelined 64 × 32 KB, so `~/.ssh/config` and keys just work). `cloud::spawn` runs one op on
a thread and reports `CloudEvent`s on the app's single channel; ops queue one at a time,
each carrying the account it was started for. Paths are `/`-separated and relative to the
account's top folder. Listings keep folders and documents (PDF + ebook extensions) and hide
dotfiles.

**Accounts** are stored as JSON under the eframe key `cloud_accounts` (plus `cloud_current`
and `cloud_dir`). Secrets live in the keyring (`cloud/secrets.rs`: the `keyring` crate,
Secret Service over zbus on Linux), are only touched from worker threads, and are cached for
the session. If the keyring refuses one, the worker sends `SecretNotStored` and the app keeps
it in `Account::plain_secret`. The old single-bucket keys (`b2_key_id`…) migrate to a B2
account on first launch, and the loose downloads (and Recents pointing at them) move into
`cloud/<account id>/`.

**Downloads** go to `$XDG_DATA_HOME/paperview/cloud/<account id>/<path>`, through a hidden
`.name.part` file. Folder accounts open files in place instead. `can_upload` refuses
downloads and files already inside a Folder account.

**Testing without the UI:** `examples/cloud_probe.rs` runs list → mkdir → upload → download
(byte-compared) → rename → delete against any account given as JSON (`PROBE_ACCOUNT`,
`PROBE_SECRET`); `PROBE_LIST=dir` only lists. `PAPERVIEW_NO_KEYRING=1` (debug builds) makes
the keyring look absent. The UI's Cloud tab can be seeded through a scratch
`$XDG_DATA_HOME/paperview/app.ron` with a `cloud_accounts` entry.

**Connection checks.** "Connect and save" in the account form runs a `List("")` on its own
channel (`settings::CloudTest`, separate from the op queue) with the typed secret passed as
`plain_secret` on a throwaway copy. The account is committed only when that listing arrives,
and the listing then seeds the Cloud tab. On failure the form keeps the error, offers *Save
anyway*, and saves nothing. Workers report stages ("Connecting to nagasab over SSH…",
"Signed in — reading the folder…") and the UI adds the seconds. `cloud_health` keeps each
account's last result for Settings (Test button per row). HTTP has resolve/connect/response
timeouts (10/15/30 s) and SSH a 15 s `ConnectTimeout`; `cloud::network_hint` turns DNS,
refused and timeout errors into a sentence.

**Folder uploads.** `CloudOp::UploadFolder(dir, target)`: the worker walks the folder
(`cloud::documents_in`: documents only, hidden entries skipped, folder links not followed),
makes the subfolders on backends that need them (not S3/B2), uploads one by one with overall
progress, keeps going past failures and reports them in `FolderUploaded`. A dropped folder
on the Cloud tab uploads instead of joining the Library.

**Android:** `docs/ANDROID_CLOUD_PORT.md` lists what the phone app needs to match.

## Windows port (v0.6, `windows` branch)

The Linux code base builds unchanged on Windows; the port fills in what was
Linux-only. Built here with the GNU toolchain (`docs/windows-gnu-cargo-config.toml`
as `.cargo/config.toml`); the release workflow builds with MSVC.

- **PDFium:** `scripts/fetch-pdfium.sh` runs in Git Bash too: `pdfium-win-x64.tgz`
  at the same pinned tag, copied (no symlinks) into `vendor/pdfium`, `target/{debug,release,perf}`
  and the repo root (`cargo test` loads it from the working directory).
- **Exe icon:** `build.rs` uses `rc.exe` (found under Windows Kits when not on PATH) for
  MSVC and GNU `windres` for GNU; no build dependencies.
- **Tabs between windows:** `app/handoff.rs` speaks the same `OFFER <page> <path>` /
  `YES|NO` protocol over loopback TCP. Each window writes `<pid>.port` (`<port> <secret>`)
  to `%LOCALAPPDATA%\PaperView\windows`; offers must start with the secret. The pointer
  test asks Win32 (`WindowFromPoint` → `GetAncestor(GA_ROOT)` == our HWND), so z-order
  counts. The offering window calls `AllowSetForegroundWindow(ASFW_ANY)` so the taker may
  come to the front. Without Wayland drag and drop a tab dropped outside the bar is offered
  on release; nobody taking it means a window of its own (`spawn_window`).
- **Default app:** `assoc/windows.rs` registers `PaperView.Document` (PDF) and
  `PaperView.Book` (`.epub .mobi .prc .azw .azw3 .fb2 .cbz`, the Linux MIME list) under
  HKCU, plus Capabilities + `RegisteredApplications`, so "Make default" opens
  `ms-settings:defaultapps?registeredAppUser=PaperView`. `is_default` reads the user's choice
  (`UserChoiceLatest\ProgId` on 24H2+, else `UserChoice`) and checks the ProgID's command
  runs this exe; Settings re-checks when the window regains focus.
- **Full screen from maximized:** winit keeps a maximized window at work-area size, so
  `set_immersive` un-maximizes first on Windows and maximizes again on the way out.
- **`~` paths** (Folder accounts) fall back to `USERPROFILE`; SSH accounts use Windows'
  built-in OpenSSH (`System32\OpenSSH\ssh.exe`).
- **Keyring:** `keyring`'s v1 mode is Windows Credential Manager (round-trip checked).
- **Packaging:** `py scripts/package.py` → `dist/PaperView-windows-x64.zip` (exe, pdfium.dll,
  `install.cmd`/`.ps1`, `uninstall.cmd`/`.ps1`, README, licenses). The installer copies to
  `%LOCALAPPDATA%\Programs\PaperView`, adds a Start-menu shortcut and runs `--register`.
- **UI tests:** `PAPERVIEW_STATE=<file>` (debug builds) keeps eframe's settings in a
  scratch file — Windows has no `XDG_DATA_HOME` for `%APPDATA%`; set `LOCALAPPDATA` to a
  scratch folder too (covers, cloud cache, window registry). Tab tear-off can be scripted
  (`press`/`move`/`release` across the bar edge); a second window must share `LOCALAPPDATA`.


**Fixed while testing by hand on Windows** (shared code, so Linux gets them too):

- *Selection lost its first characters* on a quick drag: `drag_started` fires a few
  pixels into the drag, and the anchor used that position. It now anchors at
  `pointer.press_origin()`. The head is also updated on the release frame (`drag_stopped`)
  and in the same frame as `drag_started`, so a flick that moves and lets go between two
  frames ends where the pointer stopped.
- *A selection dragged to the end of a line dropped its last character* (usually the
  final "."), depending on where in the line's height the pointer was: PDFium ranks the
  nearest *tight* box, and a low "." loses to the letter before it. `pdf::walk_right` steps
  right along the same line while the point is past the next character's left edge (only
  characters that really sit further right, so RTL lines are untouched, and never onto
  PDFium's generated `\r\n`). Test: `past_the_line_end_reaches_the_last_char` sweeps the
  line height and fails without the fix.
- *Restore down did nothing visible* after a session that ended maximized: eframe recreates
  the window at the maximized size, which Windows then takes as the normal size.
  `fix_restored_size` (Windows) resizes a window that leaves maximized at ≥90 % of the
  monitor to 1100×800, centred when the restore came from our button or a title-bar
  double-click (`chrome::RESTORE_BY_HAND` temp note), left in place after a title-bar drag.

Checked by hand on Windows 11: Ctrl+C / Ctrl+A / right-click Copy (also with the Arabic
keyboard layout active), selecting while turning the wheel across pages, drag-past-edge
auto-scroll, search, Ctrl+W / Ctrl+Shift+T, rotated-page selection, Ctrl+P → system dialog →
in-app preview → Microsoft Print to PDF (3 pages out), tab dragged from one window into
another (taken, source window closed), the default-app status in Settings.
