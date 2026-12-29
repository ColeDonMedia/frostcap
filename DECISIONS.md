# Decisions

One line per decision: what, and why.

## 2026-12-08 — MCP animated shapes

- **Motions are plain annotations.** A motion (grow, draw, slide, pop, fade, blink) is synthesized as consecutive, non-overlapping annotations with `fade_ms = 0`. The project file and renderer stay unchanged, and every frame stays editable in the UI.
- **Annotation end is exclusive** in the renderer, so back-to-back frames never overlap or flicker.
- **No typewriter motion.** The renderer centres text, so growing text would jitter sideways.
- **No exit motions and no renderer-level motion field.** Out of scope; they would change the project format.
- **Pulse that would leave the screen is refused**, not clamped. Clamping silently changes what the author asked for.
- **Motion plus `fadeMs` is an error.** The two both control opacity and would fight.
- **Limits:** 8 annotations on screen at once (renderer), 500 per project, 240 per call. A call that would show more than 8 at once is refused.
- **`Line` is a first-class annotation kind** in the project, renderer and UI. Callout, badge, pulse and underline are composites built from primitives, not new kinds.
- **Typed key names are scrubbed on every way a connector recording ends** (stop, time limit, fault, shutdown, export). A failed scrub on a finished recording is an error to the client, never a silent success.
- **Connector exports may overwrite only inside `Exports/`**, and only with `overwrite: true`.
- **Text from a project file is untrusted.** Project names are capped at 80 characters and errors at 300, with control characters removed, before they reach the AI client.
- **Windows device names are refused in every path segment** (CON, NUL, COM1-9, LPT1-9 and the superscript forms).  `frostcap-project` uses the same rule, including `COM0` and `LPT0`.
- **Release workflow cancels superseded branch runs but never a tag run.** `cancel-in-progress` is false for `refs/tags/*`, so a release in progress is not cut off.
- **Background animation pauses after 15 s without input.** Idle GPU use fell from about 16% to under 1% of a processor; the infinite blob drift was the cause.
- **Idle memory is over the 250 MB desktop budget and is not hidden.** The Frostcap process uses about 73 MB; the WebView2 runtime processes make up the rest (about 330 MB summed, shared pages counted once per process). Not reducible from our code. The budget stays unchanged until the owner decides.
- **WebView2 launch flags do not lower idle memory.** Tried `additionalBrowserArgs` (fewer features, smaller JS heap, no background networking): 486.7 MB against 485.7 MB without. Reverted.
- **Desktop idle-memory budget is 600 MB, not 250 MB (owner decision, 2026-12-09).** Measured 406 to 487 MB, almost all the WebView2 runtime; the Frostcap process is about 73 MB. Idle processor budget (2%) is unchanged and met at 0.1 to 0.2%.

## 2026-12-21 — Animated shapes in the editor

- **The editor calls the connector's shape code** (`add_shape` wraps `frostcap_mcp::add_annotation`) so there is one implementation and no TypeScript copy. The browser mock draws shapes without motion.
- **Placement is chosen before adding** (Add, or drag on the preview). An animated shape is several annotations, so dragging one afterwards would move only that frame; Undo removes the whole shape.

## 2026-12-21 — Crop after recording

- **Crop is stored as fractions of the full frame and everything else stays in full-frame coordinates.** Changing or clearing the crop never moves a zoom or annotation relative to the picture, and old projects need no migration.
- **The layout keeps two rectangles:** the visible view (the window wraps it) and the full frame extending past it (coordinates map through it). The exporter clamps video, blur and pixelate sampling inside the crop so cut-off pixels cannot bleed in.
- **No drag handles on the preview.** Presets and edge sliders are keyboard accessible and enough for now.
- **Minimum crop side is 10%** of the frame.

## 2026-12-23 — Webcam backgrounds without a green screen

- **Google's MediaPipe Selfie Segmentation (landscape), not our own model** (owner approved). It misses the strict pass mark by thin strips at shoulders, hair and glasses; the model we trained was worse.
- **Same choices as the green screen:** cutout, colour, gradient, picture, blur. A moving video background is not included.
- **Plain Rust on the processor,** about 36 ms per mask, so no new runtime dependency. Export costs up to about 1 extra second per second of 30 fps video.
- **A separate switch, off by default, that overrides the green screen,** so there is only ever one mask.
- **A cutout with no background has no bubble, border or shadow.** Blur keeps the colour behind a person (it stays grey for green screen).
- **Soft edge between 0.35 and 0.65. No smoothing over time:** it barely reduced flicker.
- **A failed preview mask shows the normal bubble and one message;** switching off and on retries.

## 2026-12-29 — A window as the webcam picture

- **The window is captured like the screen and written to the normal webcam track**, so every webcam control works and the project format is unchanged.
- **A real camera is never used in place of a missing window.** Turning a camera on unasked is worse than no webcam.
- **Window frames are written 200 ms late and dropped if the window closes**, because Windows delivers black frames while a window is closing. Minimising holds the last picture.
- **No see-through background.** The green screen removes the app's flat colour.
