# Frostcap — master document

## What it is
A free, MIT-licensed screen recorder and editor for Windows. Record the screen, webcam and audio, edit the result on your PC, and export it.

## Stack and why
- Tauri v2 + Rust: small desktop app, native Windows capture.
- wgpu (`crates/frostcap-render`): GPU compositing for export.
- React 19 + TypeScript + Vite (`ui/`): the editor interface.
- Windows Media Foundation: video and audio encoding, so no codecs are bundled.

## How to run it
Run `. .\env.ps1` first. Commands are listed in CLAUDE.md.

## Architecture map
See ARCHITECTURE.md and docs/CONTRACT.md (the UI to backend contract).

## Boundaries
<leave this line as it is: the first checkpoint replaces it from `bounds-check.mjs --suggest` with what each area may import
(`- src/billing/ may use: src/lib/, src/db/invoices.ts`) and the one owner of each kind of stored data
(`- src/db/invoices.ts only used by: src/billing/ — billing owns invoices`), and `bounds-check.mjs` checks every import against it>

## Decisions
See DECISIONS.md.

## Current state
- Released builds: recording, editing, export, 21 interface languages, built-in AI connector (`--mcp`).
- 0.4.0 (released 2026-12-23): ready-made and animated shapes, crop after recording, and webcam backgrounds without a green screen (Google's on-device model). Webcam backgrounds were tried in the built app on a real clip, preview and export; the shapes and crop screens were not. Not tried in an installed copy.
- 0.4.1 (2026-12-29) adds the three items below. Not tried in an installed copy.
- Close button fix: closing the window closes the app again.
- An open app window can be the webcam picture (`window:<hwnd>:<pid>`), never falling back to a camera. Covered by unit and UI tests and short real recordings through the `record` example and one from the app's own Record button (2026-12-29). Those runs showed the last picture held while the window was closed or minimised, and moving again after restore.
- With the webcam on and no camera ever picked, the Recorder sends the id of the camera the picker showed, lists cameras again on focus and when the webcam is switched on, and says when no webcam will be recorded (b8707ef). The id is sent rather than `default` so a list that changed since cannot turn on a camera that was never shown. Proven by UI tests; no real camera was opened.

## Known problems
- Person finder: hard straight edge where you reach the camera frame's edge, slight halo in blur, shimmer on close-ups and an arm pointed at the camera. Exports are slower.
- The shapes and crop screens have not been looked at in a running app.
- Exports smaller than about 64x48 pixels fail with a Windows encoder error.
- On a very small crop, full-strength blur is weaker than on the uncropped picture.
- Translations are not checked by native speakers.
- The installer has not been tried on a clean computer.
- Window as webcam: stopping the window capture waits for its thread with no time limit.
- Window as webcam: the webcam picture may miss the opening second of the recording.
- Window as webcam: if the webcam track ends early (window closed), export freezes its last frame.
- Window as webcam: on a still window, a change painted during a pause is dropped.
- Window as webcam: with window titles off, several windows of one app are told apart only by number.
- Window as webcam: a slow close, or pressing Stop while the window is closing, can still leave black frames.
- Window as webcam: a recovered recording places the window webcam at the start, so it can play early.
- Camera list: a camera plugged in while Frostcap has focus is not listed until you switch away and back; the "no webcam" line shows while cameras are still being looked for.
- Closing: the window usually goes at once, but sometimes takes about 5 seconds; one test copy was still running 15 seconds after being asked to close. Cause not found.
- Opening Frostcap straight after it was force-closed (for example from Task Manager) can fail with a WebView2 "resource is in use" error. Opening it again works.
- 0.4.0 very likely has the close button fault that 0.4.1 fixes.

## Data inventory
No personal data is collected. Recordings and projects stay on the user's PC, and the app makes no network calls.

## Success measures
TODO

## Risks
TODO

## Next steps
0. Try the camera fix on a PC with a camera.
1. Look at the shapes and crop screens in a running app.
2. Try the 0.4.1 installer on a clean computer.
