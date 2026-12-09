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
