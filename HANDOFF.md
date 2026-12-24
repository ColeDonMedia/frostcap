# Handoff
Covers-through: 6e3b9d545d008321132df481d6abc539681ef22e

## Done
- Shapes, crop and webcam backgrounds without a green screen, on `feat/background-blur`.
- Version 0.4.0 set everywhere, release notes and privacy note written, licence file now ships with the downloads.
- Security review: approved (through 6e3b9d5).

## Half-done
- The owner asked to ship. Final checks, `ship-mark`, push, merge, tag `v0.4.0` and publishing the draft release remain.

## Do first
- Finish the full sweep, then follow `docs/RELEASING.md`. Check the draft has `THIRD_PARTY_LICENSES.md`.

## Failed or not verified
- Person finder: straight edge at the camera frame edge, halo in blur, shimmer on close-ups and pointed arm. Translations not native-reviewed.
- The AI connector has no control for the person-finder switch.
- A hand-edited, unreadable webcam gradient may preview differently from the export.
- Webcam panel not walked by keyboard or screen reader, not checked at 320px or 200% zoom, contrast not measured.
- The finder-failed message was never seen on screen.
- Exports smaller than about 64x48 pixels fail.
- Installer not tried on a clean computer. GitHub release build takes about 17 minutes (kit budget 10).
- Model and training files are in `D:\frostcap-ml\` (private clip there; never commit).

## Questions waiting for the user
- None.
