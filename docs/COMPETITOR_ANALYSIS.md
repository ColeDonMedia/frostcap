# Competitor analysis (Dec 2026)

Confidence: medium-low. Sourced from the tools' own pages and READMEs, mostly as summaries. Not checked: Loom,
ScreenPal, Clipchamp, Xbox Game Bar, Kap. No competitor CPU/GPU/RAM benchmarks were found in primary sources.

Compared: OBS, Cap, ShareX, ScreenToGif, Screen Studio (Mac only), Camtasia, Tella, Bandicam, FlashBack Express,
Recordly, OpenScreen.

## Where Frostcap stands
On the editing side it matches or beats the free and open-source field: auto-zoom, cursor smoothing and click
effects, annotations, speed regions, device frames, webcam bubble with green-screen removal, per-track audio.

## Gaps that fit the project rules (ranked)
1. Hardware encoder control (NVENC/AMF/QSV via Media Foundation hardware MFTs, rate control, B-frames, HEVC). M. Deferred: hardware is already tried first with a software fallback, and rate-control settings cannot be verified on NVIDIA, AMD and Intel from one machine.
2. Game / exclusive-fullscreen / DirectX capture (Bandicam, OBS). L.
3. Scheduled or timed recording (FlashBack). Done: stop-after limit and start-in-N-minutes (Unreleased). A start at a clock time while Frostcap is closed would need a background service or Task Scheduler entry; not planned.
4. HEVC export (open) and APNG output (done: `apngenc`, lossless, GIF-style caps). S-M. 60 fps and 4K export already exist (presets in `frostcap-export`). WebM is not possible: Media Foundation has no WebM muxer (AV1 in MP4 is offered instead). HEVC needs an encoder MFT that some PCs only get from the Microsoft Store HEVC extension; not verified here, so offer it only when `encoder_caps` finds one. APNG needs a permissive Rust encoder, not Media Foundation.
5. Scrolling and still-image capture, plus a local "after capture" action (ShareX; no uploads). M.
6. Extra overlays and audio regions (music, images). M.

## Deliberately skipped (conflict with no-AI / no-network)
Auto-transcription, AI background removal, AI voices, filler-word removal by model, translation, share links,
cloud comments and analytics. Local substitutes already present: SRT/VTT import, silence/idle cut suggestions.

## Performance expectations to match
- OBS exposes NVENC, AMF and QSV and recommends the primary adapter's encoder on hybrid-GPU laptops.
- AV1 colour-range metadata is a known pitfall (OBS 32.0 fix).
- Windows Graphics Capture + WASAPI loopback is the common modern capture path (Recordly); Frostcap already uses it.
- Reliable separate-track audio is a differentiator: Snipping Tool has reported mic/system-audio problems.
