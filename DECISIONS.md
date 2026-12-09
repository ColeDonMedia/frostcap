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
