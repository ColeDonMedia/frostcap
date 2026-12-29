# Handoff
Covers-through: b8707ef50cb0827d8e51493b52af9592e6ae969c

## Done (local `main` only, not pushed or released)
- Window as webcam (e7fe184). Tried from the app's Record button before the last picker fixes: `webcam.mp4` full length.
- Webcam camera fix (b8707ef): with nothing picked, the shown camera's id is sent; cameras re-listed on focus and when the webcam is switched on; the picker says when no webcam will be recorded and stays if the list fails.
- 555 UI tests and typecheck passed; 440 Rust tests passed (19 ignored). Code and UI reviews approved.

## Half-done
- Nothing.

## Do first
- Try the camera fix on a PC with a camera before any release (this PC has none).
- Try the 0.4.0 installer on a clean computer.
- A new recording opens with the webcam overlay off (existing default). Turning it on automatically was offered, not decided.
- Later: camera plugged in while Frostcap has focus is not listed; "Looking for cameras…" shows with "No webcam will be recorded"; failed list with nothing picked suggests plugging in a camera.
- Later (window picker): "(2)" numbers can swap; "window gone" not announced; long titles cut (ja/sv); 2px hint spacing; Arabic arrow overlap; 320px sideways scroll.
- `feat/background-blur` is superseded by PR 29: do not push it.

## Failed or not verified
- One full Rust run had two flaky `frostcap-render` GPU test failures; later full run passed.
- Shapes and crop screens not seen running. Installer licence file not inspected.
- Translations not native-reviewed. No screen reader or keyboard-order check.
- Build env: `D:\frostcap-tmp\env.sh` (`env.ps1` failed to link from that shell).

## Questions waiting for the user
- None.
