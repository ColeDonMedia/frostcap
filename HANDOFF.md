# Handoff
Covers-through: 3ea3ae5b266122809121574c95f92e464e6c0f33

## Done
- 0.4.0 (shapes, crop, webcam backgrounds) released and marked latest: PR 29 merged as 3ea3ae5, tag `v0.4.0`, installer, portable exe, checksums and licence file attached.
- All 4 GitHub checks passed on the pull request and on `main`; security review approved; stricter unmaintained-library check ok.
- After publishing: app started, window shown, about 385 MB memory (limit 600).

## Half-done
- Window as webcam, on local branch `feat/window-as-webcam`, unmerged. Recorder screen checked in the browser preview (English and German, 960x600).
- Proven with three smoke recordings of a test window and an avatar window (`record` example): bubble shape, size, position and green screen work on export; minimising holds the last picture (re-proven on the final code with a fifth recording: held while minimised, moving after restore, full 10 s).
- Those runs found two bugs, both fixed: export failed when the webcam track ended early; a closing webcam window left black frames. A fourth recording (window closed partway) proved both: the webcam clip is green to its last frame and the export runs (303 frames), holding that picture. Committed locally on the branch with the owner's OK; not pushed or released. Not yet tried from the app's own Record button.
- Seen in existing code, not changed: with the webcam on and no camera ever picked, the Recorder shows the first camera but sends none, so no webcam is recorded.
- Toolchain used here: `D:\frostcap-toolchain` (`env.ps1` as-is failed to link from this shell). The workspace build also needs `CC`/`CXX` = its `clang-cl.exe`, `AR` = `llvm-lib.exe`, `RC` = `llvm-rc.exe`; all in `D:\frostcap-tmp\env.sh`.

## Do first
- Try the 0.4.0 installer on a clean computer.
- `feat/background-blur` is superseded by PR 29: do not push it.
- Release records are pushed through 5b2000c; anything newer on `main` is notes only.

## Failed or not verified
- Shapes and crop screens not looked at in a running app. Licence file inside the installer not inspected (it is in the bundle config).
- Person finder: straight edge at the camera frame edge, halo in blur, shimmer on close-ups and pointed arm. Translations not native-reviewed.
- The AI connector has no control for the person-finder switch.
- A hand-edited, unreadable webcam gradient may preview differently from the export.
- Webcam panel not walked by keyboard or screen reader, not checked at 320px or 200% zoom, contrast not measured; finder-failed message never seen.
- Exports smaller than about 64x48 pixels fail. Released files were not downloaded and run.
- The kit's desktop check reported 23 MB here (too low); memory above was summed by process tree.

## Questions waiting for the user
- None.
