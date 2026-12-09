# Frostcap design brief

The source of truth for tokens is `ui/src/styles.css`; palette rules are in `docs/BRAND.md` and screen behaviour in `docs/UI.md`. This file is the short brief every screen follows.

## Feel and personality

Calm, cold and precise: frosted glass over a deep blue mesh. A recorder you trust with your screen, so quiet by default, never loud or playful. Plain words, no jokes, no exclamation marks. Tools stay out of the way of the video.

## Colors

Dark is the default theme; light follows Windows. Gradients are decoration only. Never put text on the brand gradient.

- background: `#0c0f1a`
- surface: `#161a2a`
- text: `#eef1f8`
- muted: `#959eb5`
- accent: `#4ed2fb`
- error: `#ff6b7a`
- success: `#4ade80`
- warning: `#f59e0b`

Light theme equivalents: background `#eef1f8`, text `#0f1322`, muted `#545d73`, accent `#0752f1`, error `#c4162d`, success `#15803d`. Brand set: Frost Cyan `#4ED2FB`, Glacier Blue `#389AF5`, Arctic Blue `#0752F1`, Deep Frost Blue `#1151EF`, Snow White `#FCFDFC`. Text on a brand fill uses `--accent-grad` (Snow White on it is at least 5.03:1).

## Typography and fonts

System font only (Segoe UI Variable, then Segoe UI): no web fonts, no network. Body 14px, captions 13px, headings semibold. Numbers that change (timers, timecodes) use tabular figures.

## Spacing and layout

A 4px base scale (4, 8, 12, 16, 24, 32). Radii `--r-lg` 20px and `--r-xl` 26px for glass panels, smaller for controls; nested radius is outer minus padding. Group with space first, borders second. One filled primary action per view.

## Components

Buttons, inputs, switches, segmented controls, sliders, toasts and dialogs come from `ui/src/components` and share one focus ring (`--focus`, 3:1 or better on every surface). Controls are at least 24x24px; frequent ones aim for 36px or more. Disabled controls stay readable. Destructive actions confirm or offer undo; errors name the fix and use `role=alert`.

## Speed and feel

Snappy: no spinner for anything under 200ms, interactions respond on the next frame. Motion is short (150-250ms, ease-out), never on high-frequency interactions, and always has a static cue as well. Solid surfaces replace glass and animation when Windows asks for reduced transparency or motion (`prefers-reduced-motion`).

## Accessibility

WCAG 2.2 AA is the bar. Everything works by keyboard (focus trap in dialogs, roving tabindex in toolbars, arrow keys move annotations); every control has an accessible name; colour is never the only signal; text survives 200% zoom. Contrast is audited by `ui/src/dev/contrastAudit.ts`.

## References

Inspiration and the apps we compare against are in `docs/COMPETITOR_ANALYSIS.md`: Windows 11 Fluent glass, Screen Studio's auto-zoom polish, OBS's honesty about what is captured.

## Quality bar and polish

A screen is done when it has empty, loading and error states, works at 320px and 200% zoom in both themes, has no clipped text, passes `/better-interface` with no HIGH finding, and its tests pass.
