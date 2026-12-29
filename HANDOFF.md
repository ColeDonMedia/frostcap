# Handoff
Covers-through: eef36b3e6a2d61aa25c98a48d11fc72952e80435

## Done
- 0.4.0 released (PR 29 merged as 3ea3ae5, tag `v0.4.0`).
- Merged into local `main` 2026-12-29 at the owner's request (not pushed or released): window as webcam (e7fe184), and the shown first camera is now recorded when none was picked (eef36b3).

## Half-done
- Neither change was tried from the app's own Record button. The window webcam was proven with short recordings through the `record` example; the camera fix only by a UI test (546 UI tests pass).
- Toolchain: `D:\frostcap-toolchain`; build env in `D:\frostcap-tmp\env.sh` (`env.ps1` as-is failed to link from this shell).

## Do first
- Try both changes in the app before any release.
- Try the 0.4.0 installer on a clean computer.
- `feat/background-blur` is superseded by PR 29: do not push it.

## Failed or not verified
- 2026-12-29 full Rust run: two `frostcap-render` GPU tests failed; rerunning that group passed 164 of 164. Treat as flaky.
- Shapes and crop screens not looked at in a running app. Licence file inside the installer not inspected.
- Person finder: edge, halo and shimmer limits. Translations not native-reviewed.
- Webcam panel: no screen reader, 320px, 200% zoom or contrast check.

## Questions waiting for the user
- None.
