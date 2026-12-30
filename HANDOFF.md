# Handoff
Covers-through: de745534fb2e924d317ef365893f84d56ceeca84

## Done
- Version 0.4.1 (de74553) prepared for release at the owner's yes (2026-12-29).
- Close button fix (6d4036e): the main window now has `core:window:allow-destroy`. A release build with a separate app id closed in 12 of 12 timed tries.
- Window as webcam (e7fe184). Tried from the app's Record button before the last picker fixes: `webcam.mp4` full length.
- Webcam camera fix (b8707ef): with nothing picked, the shown camera's id is sent; cameras re-listed on focus and when the webcam is switched on; the picker says when no webcam will be recorded and stays if the list fails.
- 556 UI tests and typecheck passed; 440 Rust tests passed (19 ignored). Code and UI reviews approved.

## Half-done
- Nothing.

## Do first
- Try the camera fix on a PC with a camera (this PC has none).
- Try the 0.4.1 installer on a clean computer, and click the close button there.
- A new recording opens with the webcam overlay off (existing default). Turning it on automatically was offered, not decided.
- Later: camera plugged in while Frostcap has focus is not listed; "Looking for cameras…" shows with "No webcam will be recorded"; failed list with nothing picked suggests plugging in a camera.
- Later (window picker): "(2)" numbers can swap; "window gone" not announced; long titles cut (ja/sv); 2px hint spacing; Arabic arrow overlap; 320px sideways scroll.
- `feat/background-blur` is superseded by PR 29: do not push it.

## Failed or not verified
- One full Rust run had two flaky `frostcap-render` GPU test failures; later full run passed.
- Shapes and crop screens not seen running. Installer licence file not inspected.
- Translations not native-reviewed. No screen reader or keyboard-order check.
- Closing sometimes takes about 5 seconds, and opening right after a force-close can fail (see PROJECT.md).
- `env.ps1` failed to link from the Git Bash shell; a local env script was used instead.
- The UI test in `recording.test.ts` that waits 3.1 s failed once while a Rust build was running; passed alone.

## Questions waiting for the user
- None.
