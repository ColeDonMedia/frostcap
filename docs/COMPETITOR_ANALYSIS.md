# Competitor analysis (Dec 2026)

Confidence: medium-low. Sourced from the tools' own pages and READMEs, mostly as summaries. Not checked: Loom,
ScreenPal, Clipchamp, Xbox Game Bar, Kap. No competitor CPU/GPU/RAM benchmarks were found in primary sources.

Compared: OBS, Cap, ShareX, ScreenToGif, Screen Studio (Mac only), Camtasia, Tella, Bandicam, FlashBack Express,
Recordly, OpenScreen.

## Where Frostcap stands
On the editing side it matches or beats the free and open-source field: auto-zoom, cursor smoothing and click
effects, annotations, speed regions, device frames, webcam bubble with green-screen removal, per-track audio.

## Gaps that fit the project rules (ranked)
1. Hardware encoder control (NVENC/AMF/QSV via Media Foundation hardware MFTs, rate control, B-frames, HEVC). M.
2. Game / exclusive-fullscreen / DirectX capture (Bandicam, OBS). L.
3. Scheduled or timed recording (FlashBack). S. Stop-after limit shipped (Unreleased); start-at-time scheduling still open.
4. 60 fps / 4K and HEVC export options; APNG and WebM output. S-M.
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
