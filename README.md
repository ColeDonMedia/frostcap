<p align="center">
  <img src="assets/brand/logo.png" alt="Frostcap logo" width="128" height="128">
</p>

<h1 align="center">Frostcap: Screen Recorder and Editor</h1>

<p align="center">
  A free, open-source screen recorder and editor for Windows.<br>
  Record your screen, let Frostcap zoom in where the action is, polish it, export it.<br>
  <strong>No account. No network. No telemetry. MIT licensed.</strong>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-389AF5"></a>
  <img alt="Platform: Windows 10/11" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0752F1">
  <a href="../../releases/latest"><img alt="Version: 0.4.0" src="https://img.shields.io/badge/version-0.4.0-4ED2FB"></a>
</p>

> **Version 0.4.0.** [Download it](../../releases/latest) or build from source.
> Everything below is implemented and covered by automated tests. Capture has been tried most on Windows 11 with one or two monitors; reports from other setups (Windows 10, three or more monitors, unusual GPUs) are welcome.

## Features

**Record**
- Record a whole monitor, all monitors at once, a single window, or a region you draw, with a 3-2-1 countdown. The yellow Windows capture border can be turned off (Frostcap asks to confirm).
- Frostcap's own windows are hidden from your recordings. HDR monitors are tone-mapped to normal SDR video.
- Use an open app window (for example an avatar app) as the webcam picture instead of a camera. There is no see-through channel: give the app a flat background and remove it with the green screen (pick the app's background colour from the preview; turn the bubble shadow down to remove the disc behind it).
- Webcam, microphone and system audio, each on its own track, all on one clock (with drift correction for long sessions).
- Start now or schedule a start in 1 to 60 minutes, and stop automatically after a time limit.
- Pause and resume (paused spans are cut from every track). Global hotkeys: Ctrl+Alt+Shift+R start/stop, Ctrl+Alt+Shift+P pause (configurable).
- Cursor path, clicks and window focus are recorded alongside the video so the cursor and zooms can be re-rendered later.
- Optional keystroke capture for a key overlay: off by default; "shortcuts only" or "all keys" (with a password warning).
- Crash-safe: fragmented MP4 plus recovery files. If Frostcap or Windows stops mid-recording, the recording can be recovered with at most about a second lost.

**Edit**
- Automatic zoom that follows your clicks and typing (gentle, balanced or snappy), with every zoom editable on the timeline.
- Crop the recording afterwards: 16:9, 1:1, 4:3 or 9:16 presets, or trim each edge by percentage. Non-destructive, so Reset brings the whole picture back.
- Timeline with trims, splits, undo/redo and keyboard shortcuts; real video and audio preview with a waveform.
- Speed regions (0.25x to 4x) and "Suggest cuts", which proposes silent, idle stretches for you to accept or reject one by one.
- Annotations: arrows, straight lines (draw them on the preview with the Line tool, edit them in the inspector), text, rectangles, ellipses, highlights, spotlight, blur and pixelate, each with its own time range on the timeline. Ready-made animated shapes (callouts, numbered badges, underlines, pulses) add in one click or one drag.
- Smooth, resizable cursor with motion blur and click ripples, or hide it.
- Backgrounds (gradients or your own image, with optional blur), padding, rounded corners, shadow and frames (none, minimal, Windows, macOS, laptop, phone).
- Webcam bubble (circle, rounded or square, any corner, size and margin) with border, mirror, brightness/contrast/saturation, and green-screen removal with a colour, gradient, image or blurred background behind you.
- No green screen needed: turn on "Find me without a green screen" (off by default) to cut yourself out, or put a colour, gradient, picture or blur behind you. A small AI model ([Google's MediaPipe Selfie Segmentation](https://developers.google.com/ml-kit/vision/selfie-segmentation), Apache-2.0) runs on your PC. It makes export slower, and edges can shimmer on close-ups or an arm pointed at the camera.
- Captions: import SRT/VTT, choose size, position and background.
- Audio: per-track gain and mute, noise gate, high-pass filter and loudness normalisation for the mic.

**Export**
- GPU compositor (wgpu on DirectX 12) renders every edit into a new MP4 (H.264 + AAC through Windows Media Foundation, hardware encoder when available) an animated GIF, or a lossless animated PNG.
- AV1 export (in MP4) when your PC has an AV1 encoder.
- 16:9, 9:16 and 1:1 presets, resolution and frame rate options, progress and cancel. Batch export writes several sizes and formats in one go. Falls back to software rendering when no GPU is available.

**Principles**
- Light on an idle PC: background animation pauses after 15 seconds without input, so an open Frostcap uses about 0.2% of a processor.
- Free and MIT licensed: no watermarks, no paywalls, no account.
- No network requests, no telemetry. Everything stays on your PC.
- Only permissive open-source dependencies (checked in CI); no bundled codecs.
- Glassmorphism interface in the Frostcap palette, with a solid mode for reduced transparency, light and dark themes, and full keyboard support. Available in 21 languages: English, Spanish, German, French, Portuguese (Brazil), Italian, Dutch, Swedish, Polish, Ukrainian, Russian, Turkish, Arabic (right to left), Hindi, Indonesian, Vietnamese, Thai, Chinese (Simplified and Traditional), Japanese and Korean.

## Screenshots

**Recorder:** pick a display, window or region, toggle webcam, mic, system audio and cursor polish.

![Frostcap recorder](assets/screenshots/recorder.png)

**Editor:** auto-zoom segments, input markers and audio waveform on the timeline, with the inspector for zoom, cursor, frame, webcam, audio and captions.

![Frostcap editor, dark theme](assets/screenshots/editor.png)

**Light theme**

![Frostcap editor, light theme](assets/screenshots/editor-light.png)

**Annotations:** draw arrows, boxes, highlights, spotlights, blur and text right on the preview.

![Frostcap annotations](assets/screenshots/annotations.png)

**Webcam effects:** green-screen removal with a replacement background, plus colour and border controls.

![Frostcap webcam effects](assets/screenshots/webcam.png)

**Batch export:** several sizes and formats in one go.

![Frostcap batch export](assets/screenshots/batch-export.png)

<sub>Screenshots use the built-in demo data (the browser preview mode), so the preview shows a demo scene instead of a real recording.</sub>

## AI connector (MCP)

`frostcap-mcp` is a small local MCP server, built into `frostcap.exe`, that lets any [Model Context Protocol](https://modelcontextprotocol.io) client (an AI assistant or agent from any vendor, or your own script) record and edit with Frostcap. It is only a connector: it runs on your PC over stdio, adds no AI to Frostcap and makes no network requests.

The connector is built into `frostcap.exe` (installer or portable): running `frostcap.exe --mcp` serves it over stdio with no window, so there is nothing extra to download. Register it with your client as a local stdio server whose command is `frostcap.exe` with the argument `--mcp`. Most clients take a config entry like this:

```json
{ "mcpServers": { "frostcap": { "command": "C:\\path\\to\\frostcap.exe", "args": ["--mcp"] } } }
```

For Claude Code: `claude mcp add frostcap -- "C:\path\to\frostcap.exe" --mcp`.

Building from source also produces a standalone `frostcap-mcp.exe` (`cargo build -p frostcap-mcp --release`) that behaves the same.

Tools: `list_sources`, `start_recording`, `stop_recording`, `recording_status`, `get_project`, `auto_zoom`, `add_zoom`, `add_caption`, `add_annotation`, `cut`, `set_crop`, `export` (MP4, GIF or APNG).

**Animated shapes, lines and text** (`add_annotation`): arrow, line, text, rect, ellipse, highlight, spotlight, blur, pixelate, underline, callout (dark panel with outline and text), badge (numbered disc, for step-by-step guides) and pulse (rings spreading from a point, to draw the eye to a click). Animate the entrance with `motion`: `grow`, `draw` (lines, arrows, boxes), `slide`, `pop`, `fade`, or `blink`, over `motionMs`. Style with `color`, `strokeWidth`, `fill`, `fontSize`, `opacity`, `cornerRadius`, `strength`, `dim` and `fadeMs`. Positions are fractions (0 to 1) of the screen. Up to 8 shapes can show at once (a callout or badge counts as 3), so scenes stay readable.

- Files stay under `%USERPROFILE%\Videos\Frostcap` (override with `FROSTCAP_MCP_ROOT`). Paths outside that folder, or containing `..`, are refused.
- Clicks and typing: recordings track clicks and when keys are pressed, so `auto_zoom` follows both. Only the timing of key presses is kept; which keys were pressed is erased when the recording stops (so a typed password is never saved). Pass `typing: false` to `start_recording` to record no key timing.
- Safe by default: the client cannot record the microphone or system audio (set `FROSTCAP_MCP_ALLOW_AUDIO=1` to allow it), sees window names as `(hidden)` (set `FROSTCAP_MCP_WINDOW_TITLES=1` to show them; titles then reach the AI client's context, and a web page title can carry text that tries to steer it, so enable this only with clients and pages you trust), cannot export over an existing file without `overwrite: true` (and then only inside `Exports/`), and can never write into a `.frostcap` project folder. Junctions and symlinks that lead out of the Frostcap folder are refused.
- A recording stops by itself after `maxSeconds` (default 1800, at most 7200) or on a capture fault such as a full disk; `recording_status` and `stop_recording` then report why.
- The connector validates everything it writes: errors quoted from a project file are shortened and stripped of control, invisible and direction-changing characters, and Windows device names (`NUL`, `COM1`, `COM¹` and so on) are refused as file names.
- Frostcap does not click or type for you. For a prompt like "make a tutorial on signing in to WordPress", the AI client drives the browser with its own tools while Frostcap records, then edits and exports.

## Privacy

Frostcap works entirely on your computer. The optional person finder for the webcam runs on your PC too; no picture leaves it.

- It makes **no network requests**: no update checks, no analytics, no crash reporting, no
  accounts. The app's Content Security Policy only allows local resources.
- Recordings and settings stay on your disk (by default under `Videos\Frostcap`).
- Keystroke capture is **off by default**. When you turn it on, only key-downs are stored in
  the project file, never text.
- Recorded projects can contain window titles and other details; check before you share one.

Full details, including what each file contains and how to delete it: [docs/PRIVACY.md](docs/PRIVACY.md).

## Install

Download the latest version from the [Releases](../../releases/latest) page:

- `Frostcap_<version>_x64-setup.exe` - installer
- `Frostcap_<version>_x64-portable.exe` - single exe, no installation
- `SHA256SUMS.txt` - checksums ([how to verify](docs/RELEASING.md#verifying-a-download))

The exes are not code-signed yet ([why](docs/CODE_SIGNING.md)), so Windows SmartScreen may
warn "Windows protected your PC". Choose **More info**, then **Run anyway**. Check the
download against `SHA256SUMS.txt` first if you want to be sure it is the real file.

**Requirements**

- Windows 11, or Windows 10 x64 (version 2004 or newer recommended). Windows 11 is the
  main target: on Windows 10 some capture options are limited by the OS (for example the
  capture border cannot be hidden) and the Mica backdrop is not available. Windows 10
  support is less tested.
- **Microsoft Edge WebView2 Runtime (Evergreen)**, which draws the user interface. It is
  preinstalled on Windows 11 and on up-to-date Windows 10. The installer can fetch it if it
  is missing; the portable exe needs it already installed
  ([download from Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/)).
- **Windows N / KN editions** do not include Media Foundation codecs. Install the
  [Media Feature Pack](https://support.microsoft.com/topic/media-feature-pack-list-for-windows-n-editions-c1c6fffa-d052-8338-7a79-a4bb980a700a)
  first, or recording will fail.

Early builds are not code-signed, so Windows SmartScreen may show "Windows protected your PC".
Verify the checksum, then choose "More info" -> "Run anyway" if you trust the download.

## Build from source

Prerequisites (all free):

- Windows 10/11 x64
- [Rust](https://rustup.rs/) via rustup. The exact toolchain (1.100.0, with clippy and
  rustfmt) is pinned in [`rust-toolchain.toml`](rust-toolchain.toml) and installed automatically.
- MSVC build tools: "Visual Studio Build Tools" with the **Desktop development with C++**
  workload (MSVC + Windows SDK). The free Build Tools edition is enough.
- [Node.js](https://nodejs.org/) 20 or newer (CI uses 24) with npm
- WebView2 Runtime (see above)

```powershell
git clone <repository-url> frostcap
cd frostcap

# Optional: keep the Rust toolchain, cargo cache and build output inside the repo
# (useful when the system drive is small). Do this in every new shell.
. .\env.ps1

# 1. Build the UI (embedded into the exe at compile time)
cd ui
npm ci                     # with env.ps1: npm ci --cache ..\.toolchain\npm-cache
npm run build              # typecheck + vite build -> ui/dist
cd ..

# 2. Build and run the app
cargo run -p frostcap --release
```

The release binary is `target\release\frostcap.exe`. It statically links the C runtime, so it
is a single file (WebView2 is still required).

**UI development with hot reload:** run `npm run dev` in `ui/` (Vite on port 5173), then
`cargo run -p frostcap --no-default-features` in another terminal. The UI also runs in a normal
browser against a mock backend (`npm run dev`, open the printed URL), which is handy for
layout work.

**Checks** (the same ones CI runs):

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check                       # license policy + RustSec advisories
node scripts/gen-third-party.mjs --check
cd ui; npm run typecheck; npm run build
```

Smoke tests that touch real hardware: `cargo run -p frostcap-core --example record`
(records a few seconds of the primary monitor and validates the MP4).

**Installer:** see [docs/RELEASING.md](docs/RELEASING.md). The bundler is off in
`tauri.conf.json` for day-to-day builds and enabled only for releases.

## Notes on H.264 and WebView2

- Frostcap does **not** ship a video codec. It asks Windows' own Media Foundation for its
  H.264 (and AAC) encoder, using a hardware encoder from your GPU vendor when one is
  available. This is why N editions need the Media Feature Pack, and why there is no FFmpeg.
- The interface is a web UI rendered by the system WebView2 (Chromium-based Edge) runtime.
  Frostcap does not bundle or modify it.
- Legal background (licenses, codec patents, WebView2 terms, trademarks):
  [docs/LEGAL.md](docs/LEGAL.md). It is not legal advice.

## Project layout

```
assets/brand/            logo master (logo.png) and source
assets/screenshots/      README screenshots (demo data)
crates/frostcap-project/ project.json types and validation (shared, serde only)
crates/frostcap-core/    capture, audio, webcam, input metadata, recovery, auto-zoom, hotkeys (no UI)
crates/frostcap-render/  export renderer: decode -> GPU compositor -> encode, GIF, APNG
crates/frostcap-export/  export orchestration (validate, render or copy, atomic output)
crates/frostcap-mcp/     MCP connector (stdio) so an AI client can record and edit
crates/option-ext-shim/  MIT replacement for the MPL-2.0 option-ext crate
src-tauri/               Tauri 2 app shell (window, commands) -> frostcap.exe
ui/                      React + TypeScript + Vite user interface
docs/                    architecture, UI, brand, privacy, legal, releasing
scripts/                 license inventory, full verification sweep (full-scan.ps1)
.github/                 CI, release workflow, templates, Dependabot
deny.toml                dependency license and advisory policy (cargo-deny)
env.ps1                  optional repo-local toolchain environment
```

A recording is a folder, `<name>.frostcap/`, holding `screen.mp4`, optional `webcam.mp4`,
`audio-mic.wav`, `audio-system.wav` and `project.json` (tracks and edits). See
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#project-format).

## Contributing

Contributions are welcome: bug reports, testing on different hardware, code and docs.
Read [CONTRIBUTING.md](CONTRIBUTING.md) first; it covers the dependency license policy
(permissive licenses only) and the no-network rule. Please follow the
[Code of Conduct](CODE_OF_CONDUCT.md). Report security issues privately as described in
[SECURITY.md](SECURITY.md).

## License

Frostcap is released under the [MIT License](LICENSE). Third-party components and their
licenses are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

The Frostcap name and logo are released under the same MIT license as the code (see [docs/LEGAL.md](docs/LEGAL.md#name-and-logo)).

---

<p align="center"><sub>Built by Cole at <a href="https://coledonmedia.com">Cole Don Media</a> with Claude Code</sub></p>

## Name and logo

The code is MIT licensed. The name "Frostcap" and the logo are the project's own: if you fork it and publish your own build, please give it a different name so users can tell the two apart.
