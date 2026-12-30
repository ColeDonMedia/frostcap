# Changelog

All notable changes to Frostcap are listed here. Versions follow
[semantic versioning](https://semver.org/); while below 1.0, a minor version adds features and
a patch version fixes bugs.

## [Unreleased]

## [0.4.1] - 2026-12-29

### Added
- Use an open app window (such as a desktop avatar) as the webcam picture. All webcam controls work on it. If the window is gone, the recording has no webcam; a real camera is never used in its place.

### Fixed
- Closing the window now closes Frostcap. Before, the close button did nothing.
- With the webcam on and no camera ever picked, the camera shown on the Recorder screen is now recorded. Before, no webcam was recorded and nothing said so.
- With no camera picked, only the camera the Recorder screen showed is ever turned on. Cameras are listed again when you return to Frostcap, and the Recorder says when no webcam will be recorded. (b8707ef)
- Removing window titles from a project also removes a title stored as the webcam track name.
- Exporting a recording whose webcam picture ends early no longer fails; the last picture stays.

### Known issues
- The camera fixes have not been tried with a real camera.
- Closing sometimes takes about 5 seconds.
- Opening Frostcap straight after force-closing it can fail once; open it again.

## [0.4.0] - 2026-12-23

### Added
- Webcam backgrounds without a green screen: "Find me without a green screen" (off by default) cuts you out, or puts a colour, gradient, picture or blur behind you. A small model runs on your PC; export is slower and edges can shimmer. (#29)
- Crop the screen recording after recording, in the editor's Frame tab: aspect presets (original, 16:9, 1:1, 4:3, 9:16) or a percentage off each edge, with Reset. The original video is not changed, zooms and annotations stay on the same spot of the picture, and the AI connector has a matching `set_crop` tool. (#29)
- Ready-made shapes in the editor's Annotate tab: callout, badge, underline, pulse, text, arrow, line, rectangle, ellipse and highlight, with grow, draw on, slide, pop, fade and blink motions. Add one at the playhead or drag on the preview to place it. It uses the same code as the AI connector.

### Changed
- Project rules now allow a small AI model that runs on your PC, for effects you turn on. The webcam person finder above is the first. (#29)

### Fixed
- The sidebar showed version 0.1; it now shows the release's version. (#29)
- The editor preview now fills boxes, ellipses and highlights as strongly as the exported video does.
- The third-party licence notices now ship with the installer and as a release download.

### Known issues
- The person finder can leave a straight edge at the edge of the camera picture and a halo in the blur, and can shimmer on close-ups or an arm pointed at the camera.
- Exports with the person finder on are slower.
- The AI connector cannot switch the person finder on.
- Exports smaller than about 64x48 pixels fail.

## [0.3.2] - 2026-12-19

### Fixed
- The AI connector is now built into `frostcap.exe`: run `frostcap.exe --mcp` to serve MCP over stdio (no window, no extra download). Releases shipped it nowhere before; it could only be built from source.

## [0.3.1] - 2026-12-16

### Added
- 15 more interface languages, 21 in all: Italian, Dutch, Swedish, Polish, Ukrainian, Russian, Turkish, Arabic, Hindi, Indonesian, Vietnamese, Thai, Simplified Chinese, Traditional Chinese and Korean, besides English, Spanish, German, French, Brazilian Portuguese and Japanese. The language follows your system by default; change it in Settings → Appearance.
- Right-to-left layout for Arabic. The timeline and video preview stay left to right.

## [0.3.0] - 2026-12-15

### Added
- Recording time limit: stop automatically after 5, 15, 30, 60 or 120 minutes (Recorder options).
- Animated PNG (APNG) export: lossless, loops forever, no audio; capped at 30 fps and 1280 px like GIF. Also available through the connector (`format: "apng"`).
- Scheduled start: "Start in" 1, 5, 15, 30 or 60 minutes; the usual 3-2-1 countdown still runs, and Frostcap must stay open.

## [0.2.0] - 2026-12-09

### Added
- AI connector (`frostcap-mcp`): a local MCP server any MCP client can use to record, edit and
  export. Tools cover sources, recording, auto-zoom that follows clicks and typing, zoom, cut,
  captions, annotations and export.
- Animated annotations through the connector: arrows, lines, text, boxes, callouts, numbered
  badges, pulses and underlines, with grow, draw, slide, pop, fade and blink entrances.
- Line annotation in the editor (draw on the preview, edit in the inspector).

### Changed
- Annotation end times are exclusive.
- Background animation pauses after 15 seconds without input; idle processor use is about 0.2%.
- Capture encodes on its own thread, fixing a possible stall; dropped frames are reported.
- Export reuses buffers between frames.

### Security
- Connector: private data stays out of results by default (window names, thumbnails, audio),
  key names are erased when a recording stops, paths stay under the Frostcap folder, Windows
  device names are refused, and errors quoted from project files are shortened and stripped of
  control and invisible characters.
- Project files refuse the same device-name spellings.

### Known issues
- Idle memory is about 400 to 490 MB, almost all the WebView2 runtime.

## [0.1.0] - 2026-11-19

First public release. Windows 10/11 x64; needs the Microsoft Edge WebView2 Runtime.

### Record
- Record a whole monitor, all monitors at once, a single window or a region you draw, with a
  3-2-1 countdown.
- Webcam, microphone and system audio on separate tracks, kept on one clock with drift
  correction for long sessions.
- Pause and resume; global hotkeys (Ctrl+Alt+Shift+R start/stop, Ctrl+Alt+Shift+P pause).
- Frostcap's own windows are hidden from recordings. The yellow Windows capture border can be
  turned off (Windows 11, with a confirmation).
- HDR monitors are tone-mapped to SDR video.
- Cursor path, clicks and window focus are saved so the cursor and zooms can be re-rendered.
- Optional keystroke capture for a key overlay (off by default).
- Crash-safe recording: if Frostcap or Windows stops, the recording can be recovered with
  about a second lost.

### Edit
- Automatic zoom that follows clicks and typing, editable on the timeline.
- Timeline with trims, splits, undo/redo, waveform and keyboard shortcuts.
- Speed regions (0.25x to 4x) and "Suggest cuts" for silent, idle stretches.
- Annotations: arrows, lines, text, rectangles, ellipses, highlights, spotlight, blur and pixelate.
- Smooth, resizable cursor with motion blur and click ripples, or hide it.
- Backgrounds (gradients or your own image, with optional blur), padding, rounded corners,
  shadow and frames (minimal, Windows, macOS, laptop, phone).
- Webcam bubble with shape, corner, size, margin, border, mirror and colour controls, plus
  green-screen removal with a colour, gradient, image or blurred background.
- Captions from SRT/VTT files.
- Audio: per-track gain and mute, noise gate, high-pass filter and loudness normalisation.

### Export
- MP4 (H.264 + AAC through Windows Media Foundation, hardware encoder when available), AV1 in
  MP4 when the PC has an AV1 encoder, and animated GIF.
- 16:9, 9:16 and 1:1 presets, resolution and frame rate options, progress and cancel.
- Batch export of several sizes and formats in one go.
- GPU rendering (DirectX 12) with a software fallback.

### App
- Glassmorphism interface with light and dark themes, a solid mode for reduced transparency
  and full keyboard support.
- English, Spanish, German, French, Portuguese (Brazil) and Japanese.
- No network requests, no telemetry, no account, no watermarks.

### Known issues
- The executables are not code-signed, so Windows SmartScreen may warn on first run. Verify
  the download against `SHA256SUMS.txt`.
- Tested mainly on Windows 11 with standard (SDR) monitors. HDR capture, "All displays" with
  three or more monitors, and Windows 10 have had little real-world testing.
- Batch export avoids overwriting files it wrote in the same session, but can overwrite files
  with the same name from an earlier session.

[0.3.0]: https://github.com/ColeDonMedia/frostcap/releases/tag/v0.3.0
[0.2.0]: https://github.com/ColeDonMedia/frostcap/releases/tag/v0.2.0
[0.1.0]: https://github.com/ColeDonMedia/frostcap/releases/tag/v0.1.0
