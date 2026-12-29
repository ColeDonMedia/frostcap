# Handoff
Covers-through: eef36b3e6a2d61aa25c98a48d11fc72952e80435

## Done
- 0.4.0 released (PR 29 merged as 3ea3ae5, tag `v0.4.0`).
- Merged into local `main` 2026-12-29 at the owner's request (not pushed or released): window as webcam (e7fe184), and the shown first camera is now recorded when none was picked (eef36b3).

## Half-done
- Committed to local `main` 2026-12-29 (not pushed or released): the camera fix revised. With nothing picked, the id of the camera the picker showed is sent (not `default`), cameras are re-listed on focus and when the webcam is switched on, the picker says when no webcam will be recorded, and a failed camera list keeps the picker. 555 UI tests and typecheck pass; 440 Rust tests pass (19 ignored).
- Window webcam tried from the app's own Record button (debug build with its own app identifier): `webcam.mp4` recorded at full length. The camera path was not tried: this PC has no camera.
- Seen there: a new recording opens with the webcam overlay off (`style.webcam.enabled` false, existing default).
- Toolchain: `D:\frostcap-toolchain`; build env in `D:\frostcap-tmp\env.sh` (`env.ps1` as-is failed to link from this shell).

## Do first
- Try the camera fix on a PC with a camera before any release.
- Later, from the 2026-12-29 code review (approved): a camera plugged in while Frostcap has focus is not listed until you switch away and back; "Looking for cameras…" shows together with "No webcam will be recorded"; a failed list with nothing picked still suggests plugging in a camera.
- Later, from the 2026-12-29 UI review: window "(2)" numbers can swap with stacking order; the "window gone" line looks like a tip and is not announced (WCAG 4.1.3); long window titles cut mid-letter and the "not available" label overflows in ja/sv; hint sits 2px under the picker; Arabic dropdown arrow overlaps the first word (`.select`); the page scrolls sideways at 320px (the app's minimum is 960x600).
- Try the 0.4.0 installer on a clean computer.
- `feat/background-blur` is superseded by PR 29: do not push it.

## Failed or not verified
- 2026-12-29 full Rust run: two `frostcap-render` GPU tests failed; rerunning that group passed 164 of 164. A later full run the same day passed (440, 0 failed), so treat as flaky.
- Shapes and crop screens not looked at in a running app. Licence file inside the installer not inspected.
- Person finder: edge, halo and shimmer limits. Translations not native-reviewed.
- Webcam panel: contrast, 320px and 200% zoom checked in the browser preview; no screen reader or keyboard-order check.

## Questions waiting for the user
- None.
