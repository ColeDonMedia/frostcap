# Performance notes

## Done (UI)
- Background blobs no longer use `filter: blur(80px)` (four animated 60vmax layers re-blurred every frame).
- Title bar backdrop blur reduced to 28px / 180% saturation.
- Endless CSS animations pause when the window is hidden or unfocused (`html[data-idle]`, set in `main.tsx`).
- Timeline: the playhead is its own component, so the track list no longer re-renders each playback frame; key
  markers are memoised.
- Preview redraws are capped at the recording fps during playback.
- Annotation blur draws only the annotated box plus margin, not the whole content rect.
- Webcam scratch canvas is no longer reallocated every frame.
- Toast hover uses `onMouseEnter`.

## Open (UI)
- Cache static preview layers (background, shadow, frame chrome) in an offscreen canvas.
- Webcam chroma key does a `getImageData` readback every frame; recompute only when the camera frame changes.
- About ten panels use `backdrop-filter`; keep it on chrome only.
- Replace Motion hover/pulse animations with CSS; downscale recorder thumbnails in the backend.

## Open (Rust, need a compile plus a real capture/export smoke run)
1. `crates/frostcap-core/src/mf.rs` `H264Writer::create`: set rate control, low latency and B-frame count through
   `ICodecAPI` (none are set today).
2. `screen.rs` allocates a new D3D11 texture per captured frame (and per snapshot). Use a small pool; do not reuse
   a texture the encoder still holds.
3. `hdr_gpu.rs` creates an SRV and RTV per blit; cache them per texture.
4. `input.rs` queries the foreground window rect at 120 Hz; cache the HWND and refresh at about 10 Hz.
5. `audio.rs` polls WASAPI every 10 ms; switch to event-driven capture.
6. `export.rs`: `scene::build` and annotation `Vec<TextItem>` rebuilt every output frame; `pack_nv12` and
   `gpu.rs finish_one` allocate per frame.
7. `render/audio.rs` decodes each whole audio track into memory (about 1.4 GB per hour per track); stream it.
8. `backend.rs` emits `recording://tick` at 10 Hz and reads free disk space every health check.

## Rust-side changes (library crates)

Done, each with a test written first:

- Input sampler caches the foreground window rect (one query per ~100 ms instead of 120 per second).
- Audio capture drains every eighth of the device buffer (25 ms for the usual 200 ms buffer) instead of every 10 ms.
- H.264 sink writer asks for low-latency mode and no B-frames through ICodecAPI; it fails soft. One of the two options was accepted on the test machine.
- Export reuses NV12 planes, readback buffers and the text-item list across frames. Decoded frames hash identically before and after on 12 scenarios.

Not done, and why:

- Texture pool in screen capture: the encoder reads the frame asynchronously, so reuse needs in-flight tracking. Not shipped unverified.
- SRV/RTV caching in `hdr_gpu.rs`: only pays off once the texture pool exists.
- Whole-track audio decode in `render/audio.rs`: only the test reference path uses it; real exports already stream.
- `src-tauri` (10 Hz tick, disk-space reads) and the release exe were never built here (no MSVC `cl.exe`).
- No before/after CPU or GPU measurements were taken. `verify_edits` could not pass on a synthetic fixture (caption position check), so the 12-scenario hash comparison was the substitute.
