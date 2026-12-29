//! Export orchestration: decode -> composite -> encode, with progress, cancel and
//! atomic output (unique temp file in the destination folder, renamed over the
//! target on success, deleted on error/cancel).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::apngenc::ApngWriter;
use crate::error::{RenderError, Result};
use crate::gifenc::GifWriter;
use crate::gpu::{Compositor, Gpu, Readback};
use crate::mf::{DecodedFrame, MfGuard, Mp4Writer, PixelFormat, VideoReader};
use crate::model::RenderProject;
use crate::text::{Overlay, TextRenderer};
use crate::{
    ExportOptions, ExportPreset, ExportStats, OutputFormat, Resolved, Stage, audio, math, scene,
};

/// Deletes the temp file unless committed.
struct TempOut {
    path: PathBuf,
    keep: bool,
}

impl Drop for TempOut {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn temp_path(out: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let stem = out
        .file_stem()
        .map_or_else(|| "export".into(), |s| s.to_string_lossy().into_owned());
    let ext = out
        .extension()
        .map_or_else(|| "mp4".into(), |s| s.to_string_lossy().into_owned());
    out.with_file_name(format!(
        ".{stem}.{}-{nanos}.partial.{ext}",
        std::process::id()
    ))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Refuse to write over any input of the project.
fn check_out_path(p: &RenderProject, out: &Path) -> Result<()> {
    let mut inputs = vec![p.screen.clone(), p.dir.join("project.json")];
    inputs.extend(p.webcam.clone());
    inputs.extend(p.mic.as_ref().map(|a| a.path.clone()));
    inputs.extend(p.system.as_ref().map(|a| a.path.clone()));
    if inputs.iter().any(|i| same_file(i, out)) {
        return Err(RenderError::Settings(format!(
            "output {} would overwrite a project input",
            out.display()
        )));
    }
    if out.is_dir() {
        return Err(RenderError::Settings(format!(
            "output {} is a folder",
            out.display()
        )));
    }
    Ok(())
}

/// Sequential frame source with look-ahead and seeking.
struct Stream {
    reader: VideoReader,
    cur: Option<DecodedFrame>,
    next: Option<DecodedFrame>,
    eof: bool,
    started: bool,
}

const TOL: i64 = 5_000; // 0.5 ms
const FAR: i64 = 20_000_000; // 2 s: seek instead of decoding through

impl Stream {
    fn new(reader: VideoReader) -> Self {
        Self {
            reader,
            cur: None,
            next: None,
            eof: false,
            started: false,
        }
    }

    fn pull(&mut self) -> Result<()> {
        self.next = if self.eof { None } else { self.reader.read()? };
        if self.next.is_none() {
            self.eof = true;
        }
        Ok(())
    }

    /// Make `cur` the frame shown at `t` (100 ns). Returns true if it changed.
    fn advance(&mut self, t: i64) -> Result<bool> {
        if !self.started {
            self.started = true;
            self.pull()?;
        }
        let before = self.cur.as_ref().map(|f| f.pts);
        if let Some(c) = &self.cur {
            // No next frame means the track ended: seeking forward past the
            // end is an error in Media Foundation, so hold the last frame.
            let next_far = self.next.as_ref().is_some_and(|n| t > n.pts + FAR);
            if t + TOL < c.pts || (t > c.pts + FAR && next_far) {
                self.reader.seek(t)?;
                self.cur = None;
                self.eof = false;
                self.pull()?;
            }
        }
        while self.next.as_ref().is_some_and(|n| n.pts <= t + TOL) {
            self.cur = self.next.take();
            self.pull()?;
        }
        if self.cur.is_none() {
            self.cur = self.next.take();
            self.pull()?;
        }
        Ok(self.cur.as_ref().map(|f| f.pts) != before)
    }

    /// Copy the current frame into a tight NV12 buffer (rows of `pitch` bytes).
    /// `spare` is a finished frame handed back for reuse (no allocation then).
    fn copy_tight(&self, spare: Option<Nv12>) -> Result<Option<Nv12>> {
        let Some(f) = &self.cur else { return Ok(None) };
        let (w, h) = (self.reader.width as usize, self.reader.height as usize);
        let packed = self.reader.with_planes(f, |pl| {
            if let Some(mut buf) = spare {
                pack_nv12_into(pl.plane0, pl.plane1, pl.pitch, w, h, &mut buf).then_some(buf)
            } else {
                pack_nv12(pl.plane0, pl.plane1, pl.pitch, w, h)
            }
        })?;
        packed.map(Some).ok_or_else(|| {
            RenderError::Media("decoded NV12 planes are shorter than the frame".into())
        })
    }
}

/// Copy NV12 planes (rows `src_pitch` apart) into a tight frame whose rows are
/// `ceil(w/2)*2` bytes. `None` if any row would fall outside the planes.
fn pack_nv12(y_src: &[u8], uv_src: &[u8], src_pitch: usize, w: usize, h: usize) -> Option<Nv12> {
    let mut n = Nv12::default();
    pack_nv12_into(y_src, uv_src, src_pitch, w, h, &mut n).then_some(n)
}

/// [`pack_nv12`] into an existing frame, reusing its allocations. The result is
/// byte-identical to a fresh pack (the odd-width padding column is re-zeroed).
/// On `false` the contents of `dst` are unspecified.
fn pack_nv12_into(
    y_src: &[u8],
    uv_src: &[u8],
    src_pitch: usize,
    w: usize,
    h: usize,
    dst: &mut Nv12,
) -> bool {
    let pitch = w.div_ceil(2) * 2;
    if src_pitch < w || w == 0 || h == 0 {
        return false;
    }
    let uv_rows = h.div_ceil(2);
    // Every byte that is not overwritten below is padding and must read 0.
    if dst.y.len() != pitch * h {
        dst.y.clear();
        dst.y.resize(pitch * h, 0);
    }
    if dst.uv.len() != pitch * uv_rows {
        dst.uv.clear();
        dst.uv.resize(pitch * uv_rows, 0);
    }
    dst.pitch = pitch;
    for r in 0..h {
        let Some(s) = y_src.get(r * src_pitch..r * src_pitch + w) else {
            return false;
        };
        let row = &mut dst.y[r * pitch..(r + 1) * pitch];
        row[..w].copy_from_slice(s);
        row[w..].fill(0);
    }
    for r in 0..uv_rows {
        let Some(s) = uv_src.get(r * src_pitch..r * src_pitch + pitch) else {
            return false;
        };
        dst.uv[r * pitch..(r + 1) * pitch].copy_from_slice(s);
    }
    true
}

/// Bring `items` (last frame's text annotations) up to date with this frame's
/// scene in place: unchanged items cost no allocation and a changed text
/// reuses its string's buffer. Returns whether the list changed.
fn sync_text_items(
    items: &mut Vec<crate::text::TextItem>,
    s: &scene::Scene,
    p: &RenderProject,
    unit: f64,
) -> bool {
    let mut changed = false;
    let mut n = 0;
    for a in s
        .annotations
        .iter()
        .filter(|a| a.kind == crate::model::AnnKind::Text)
    {
        let src = &p.annotations[a.index];
        let color = [a.color[0] as f32, a.color[1] as f32, a.color[2] as f32];
        let alpha = a.alpha as f32;
        let font_px = (src.font * unit) as f32;
        let rect = [
            a.geom[0] as f32,
            a.geom[1] as f32,
            a.geom[2] as f32,
            a.geom[3] as f32,
        ];
        if let Some(it) = items.get_mut(n) {
            if it.text != src.text {
                it.text.clone_from(&src.text);
                changed = true;
            }
            if (it.color, it.alpha, it.font_px, it.rect) != (color, alpha, font_px, rect) {
                (it.color, it.alpha, it.font_px, it.rect) = (color, alpha, font_px, rect);
                changed = true;
            }
        } else {
            items.push(crate::text::TextItem {
                text: src.text.clone(),
                color,
                alpha,
                font_px,
                rect,
            });
            changed = true;
        }
        n += 1;
    }
    if items.len() > n {
        items.truncate(n);
        changed = true;
    }
    changed
}

/// Per-output-frame times (100 ns) on a stream whose t = 0 sits at
/// `offset_ms` on the video clock. Deterministic: depends only on the project.
fn frame_times(p: &RenderProject, fps: u32, n: u64, offset_ms: f64) -> Vec<i64> {
    (0..n)
        .map(|i| {
            ((p.source_time(i as f64 * 1000.0 / fps as f64) - offset_ms) * 10_000.0).round() as i64
        })
        .collect()
}

/// A decoded frame copied out of Media Foundation.
#[derive(Default)]
struct Nv12 {
    y: Vec<u8>,
    uv: Vec<u8>,
    pitch: usize,
}

/// Stream properties reported by the decoder thread.
#[derive(Clone, Copy)]
struct StreamInfo {
    width: u32,
    height: u32,
    bt709: bool,
    full_range: bool,
    hardware: bool,
}

enum Msg {
    Info(StreamInfo),
    /// One per output frame; `None` = same picture as before.
    Frame(Option<Nv12>),
    Err(RenderError),
}

/// Decoder worker thread: owns COM/MF and the source reader, walks the frame
/// schedule ahead of the compositor (bounded queue) and hands over tight NV12.
struct Decoder {
    rx: Option<std::sync::mpsc::Receiver<Msg>>,
    /// Finished frames going back to the decoder thread for reuse.
    back: std::sync::mpsc::SyncSender<Nv12>,
    stop: std::sync::Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Decoder {
    fn spawn(path: PathBuf, hardware: bool, times: Vec<i64>) -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Msg>(6);
        let (back, spare_rx) = std::sync::mpsc::sync_channel::<Nv12>(8);
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let join = std::thread::spawn(move || {
            let run = || -> Result<()> {
                let _mf = MfGuard::new()?;
                let reader = VideoReader::open(&path, PixelFormat::Nv12, hardware)?;
                let info = StreamInfo {
                    width: reader.width,
                    height: reader.height,
                    bt709: reader.bt709,
                    full_range: reader.full_range,
                    hardware: reader.hardware,
                };
                if tx.send(Msg::Info(info)).is_err() {
                    return Ok(());
                }
                let mut s = Stream::new(reader);
                for t in times {
                    if stop2.load(Ordering::Relaxed) {
                        break;
                    }
                    let changed = s.advance(t)?;
                    if (s.reader.width, s.reader.height) != (info.width, info.height) {
                        return Err(RenderError::Media(format!(
                            "video size changed mid-stream ({}x{} -> {}x{}); not supported",
                            info.width, info.height, s.reader.width, s.reader.height
                        )));
                    }
                    let f = if changed {
                        s.copy_tight(spare_rx.try_recv().ok())?
                    } else {
                        None
                    };
                    if tx.send(Msg::Frame(f)).is_err() {
                        break;
                    }
                }
                Ok(())
            };
            if let Err(e) = run() {
                let _ = tx.send(Msg::Err(e));
            }
        });
        Self {
            rx: Some(rx),
            back,
            stop,
            join: Some(join),
        }
    }

    /// Hand a frame that was fully used back for reuse (dropped if the pool is full).
    fn recycle(&self, f: Option<Nv12>) {
        if let Some(f) = f {
            let _ = self.back.try_send(f);
        }
    }

    fn recv(&mut self) -> Result<Msg> {
        match self.rx.as_ref().map(|r| r.recv()) {
            Some(Ok(Msg::Err(e))) => Err(e),
            Some(Ok(m)) => Ok(m),
            _ => Err(RenderError::Media("decoder thread ended early".into())),
        }
    }

    fn info(&mut self) -> Result<StreamInfo> {
        match self.recv()? {
            Msg::Info(i) => Ok(i),
            _ => Err(RenderError::Media("decoder protocol".into())),
        }
    }

    fn next(&mut self) -> Result<Option<Nv12>> {
        match self.recv()? {
            Msg::Frame(f) => Ok(f),
            _ => Err(RenderError::Media("decoder protocol".into())),
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.rx = None; // unblocks a pending send
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

enum Sink {
    Mp4(Mp4Writer),
    Gif(GifWriter),
    Apng(ApngWriter),
}

enum EncMsg {
    Frame(u64, Vec<u8>),
    /// Everything was sent: finalize the container. Without it (error/cancel)
    /// the writer is dropped unfinalized and the temp file deleted.
    Finish,
}

/// Encoder worker thread: owns COM/MF and the sink writer (or the GIF writer),
/// interleaves audio ~0.5 s ahead of video.
struct Encoder {
    tx: Option<std::sync::mpsc::SyncSender<EncMsg>>,
    ready: std::sync::mpsc::Receiver<Result<bool>>,
    /// Frame buffers the worker has finished with, for reuse by the compositor.
    back: std::sync::mpsc::Receiver<Vec<u8>>,
    join: Option<std::thread::JoinHandle<Result<()>>>,
}

impl Encoder {
    fn spawn(
        path: PathBuf,
        r: Resolved,
        mut audio_in: Option<crate::mixer::AudioStream>,
        hardware: bool,
        out_ms: f64,
    ) -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel::<EncMsg>(4);
        let (rtx, ready) = std::sync::mpsc::channel::<Result<bool>>();
        let (btx, back) = std::sync::mpsc::sync_channel::<Vec<u8>>(8);
        let join = std::thread::spawn(move || -> Result<()> {
            let _mf = match MfGuard::new() {
                Ok(g) => g,
                Err(e) => {
                    let _ = rtx.send(Err(e));
                    return Ok(());
                }
            };
            let created = match r.format {
                OutputFormat::Mp4 | OutputFormat::Av1 => Mp4Writer::create_codec(
                    &path,
                    r.width,
                    r.height,
                    r.fps,
                    r.bitrate,
                    audio_in.is_some(),
                    hardware,
                    if r.format == OutputFormat::Av1 {
                        crate::mf::VideoCodec::Av1
                    } else {
                        crate::mf::VideoCodec::H264
                    },
                )
                .map(Sink::Mp4),
                OutputFormat::Gif => GifWriter::create(&path, r.width, r.height).map(Sink::Gif),
                OutputFormat::Apng => ApngWriter::create(&path, r.width, r.height).map(Sink::Apng),
            };
            let mut sink = match created {
                Ok(s) => s,
                Err(e) => {
                    let _ = rtx.send(Err(e));
                    return Ok(());
                }
            };
            let _ = rtx.send(Ok(matches!(&sink, Sink::Mp4(m) if m.hardware)));
            let total_audio = audio_in.as_ref().map_or(0, |a| a.total_frames());
            let fps = r.fps as u64;
            let mut finished = false;
            for msg in rx {
                let (tag, data) = match msg {
                    EncMsg::Frame(t, d) => (t, d),
                    EncMsg::Finish => {
                        finished = true;
                        break;
                    }
                };
                match &mut sink {
                    Sink::Mp4(m) => {
                        m.write_video(&data)?;
                        // Audio is pulled on demand, ~0.5 s ahead of the video clock.
                        if let Some(a) = audio_in.as_mut() {
                            let rate = audio::RATE as u64;
                            let want = ((tag + 1) * rate / fps + rate / 2).min(total_audio);
                            let have = m.audio_frames();
                            if want > have {
                                let chunk = a.take((want - have) as usize)?;
                                m.write_audio(&chunk)?;
                            }
                        }
                    }
                    Sink::Gif(g) => g.push(&data, tag as f64 * 1000.0 / r.fps as f64)?,
                    Sink::Apng(g) => g.push(&data, tag as f64 * 1000.0 / r.fps as f64)?,
                }
                let _ = btx.try_send(data);
            }
            if !finished {
                return Err(RenderError::Cancelled);
            }
            match sink {
                Sink::Mp4(mut m) => {
                    if let Some(a) = audio_in.as_mut() {
                        while m.audio_frames() < total_audio {
                            let chunk = a.take(1 << 16)?;
                            if chunk.is_empty() {
                                break;
                            }
                            m.write_audio(&chunk)?;
                        }
                    }
                    m.finish()
                }
                Sink::Gif(g) => g.finish(out_ms),
                Sink::Apng(g) => g.finish(out_ms),
            }
        });
        Self {
            tx: Some(tx),
            ready,
            back,
            join: Some(join),
        }
    }

    /// Error of the worker after it stopped.
    fn worker_error(&mut self) -> RenderError {
        self.tx = None;
        match self.join.take().map(|j| j.join()) {
            Some(Ok(Err(e))) => e,
            Some(Err(_)) => RenderError::Media("encoder thread panicked".into()),
            _ => RenderError::Media("encoder thread stopped".into()),
        }
    }

    /// Wait until the writer exists; returns whether a hardware encoder is used.
    fn ready(&mut self) -> Result<bool> {
        match self.ready.recv() {
            Ok(r) => r,
            Err(_) => Err(self.worker_error()),
        }
    }

    /// Buffers the worker has finished with (non-blocking).
    fn reclaim(&self) -> impl Iterator<Item = Vec<u8>> + '_ {
        self.back.try_iter()
    }

    fn send(&mut self, tag: u64, data: Vec<u8>) -> Result<()> {
        let ok = self
            .tx
            .as_ref()
            .is_some_and(|tx| tx.send(EncMsg::Frame(tag, data)).is_ok());
        if ok { Ok(()) } else { Err(self.worker_error()) }
    }

    /// Finalize the file and wait for the worker.
    fn finish(mut self) -> Result<()> {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(EncMsg::Finish);
        }
        match self.join.take().map(|j| j.join()) {
            Some(Ok(r)) => r,
            _ => Err(RenderError::Media("encoder thread panicked".into())),
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        self.tx = None; // no Finish: the worker drops the writer unfinalized
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// One output of a batch: a preset and where to write it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchJob {
    /// Output preset.
    pub preset: ExportPreset,
    /// Destination file (`.mp4` / `.gif` / `.apng`), written atomically.
    pub out_path: PathBuf,
}

/// Progress callback: `(job index, 0..=1, stage)`.
pub type BatchProgress<'a> = dyn FnMut(usize, f64, Stage) + 'a;

/// Export a project folder. See [`export_project`].
pub fn export(
    project_dir: &Path,
    preset: &ExportPreset,
    out_path: &Path,
    opts: &ExportOptions,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64, Stage),
) -> Result<ExportStats> {
    let p = RenderProject::load(project_dir)?;
    export_project(&p, preset, out_path, opts, cancel, progress)
}

/// Bake `p` into `out_path` (MP4 or GIF per `preset.format`).
///
/// A panic inside the pipeline is turned into an error (in unwinding builds;
/// release builds use `panic = "abort"`, where the code relies on checked
/// slicing instead).
pub fn export_project(
    p: &RenderProject,
    preset: &ExportPreset,
    out_path: &Path,
    opts: &ExportOptions,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f64, Stage),
) -> Result<ExportStats> {
    let jobs = [BatchJob {
        preset: *preset,
        out_path: out_path.to_path_buf(),
    }];
    export_batch(p, &jobs, opts, cancel, &mut |_, f, s| progress(f, s))
        .pop()
        .unwrap_or_else(|| Err(RenderError::Settings("no output requested".into())))
}

/// Export one project to several outputs in one call.
///
/// What is shared: the project is read once; the source duration, the mixed
/// audio and the decoded background images are computed once; the wgpu device,
/// shader module and pipelines come from the process-wide cache; and outputs
/// with the same frame rate share **one decoder pass** (every source frame is
/// decoded once and composited for each output size). Each output has its own
/// encoder, writes to a unique temp file and is renamed over its target only
/// when it finished, so a failed or cancelled output never leaves a partial
/// file. Results are in job order; one failing group does not stop the others.
/// Outputs are validated up front: duplicate targets, targets that would
/// overwrite a project input and folders are rejected for the whole batch
/// before any file is created.
pub fn export_batch(
    p: &RenderProject,
    jobs: &[BatchJob],
    opts: &ExportOptions,
    cancel: &AtomicBool,
    progress: &mut BatchProgress<'_>,
) -> Vec<Result<ExportStats>> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let fail_all = |e: RenderError| -> Vec<Result<ExportStats>> {
        let msg = e.to_string();
        jobs.iter()
            .map(|_| {
                Err(match &e {
                    RenderError::Cancelled => RenderError::Cancelled,
                    _ => RenderError::Settings(msg.clone()),
                })
            })
            .collect()
    };
    if let Err(e) = check_batch_outputs(p, jobs) {
        return fail_all(e);
    }
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        batch_inner(p, jobs, opts, cancel, progress)
    }));
    match run {
        Ok(r) => r,
        Err(panic) => {
            let msg = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            jobs.iter()
                .map(|_| {
                    Err(RenderError::Media(format!(
                        "internal error during export: {msg}"
                    )))
                })
                .collect()
        }
    }
}

fn check_batch_outputs(p: &RenderProject, jobs: &[BatchJob]) -> Result<()> {
    for (i, j) in jobs.iter().enumerate() {
        check_out_path(p, &j.out_path)?;
        for k in &jobs[..i] {
            if k.out_path == j.out_path || same_file(&k.out_path, &j.out_path) {
                return Err(RenderError::Settings(format!(
                    "two outputs target {}",
                    j.out_path.display()
                )));
            }
        }
    }
    Ok(())
}

/// Job indices grouped by resolved fps (first-seen order); jobs in a group
/// share one decoder pass.
fn group_by_fps(jobs: &[BatchJob], canvas: (u32, u32)) -> Vec<(u32, Vec<usize>)> {
    let mut groups: Vec<(u32, Vec<usize>)> = Vec::new();
    for (i, j) in jobs.iter().enumerate() {
        let fps = j.preset.resolve(canvas).fps;
        match groups.iter_mut().find(|g| g.0 == fps) {
            Some(g) => g.1.push(i),
            None => groups.push((fps, vec![i])),
        }
    }
    groups
}

/// Real duration (ms) of the first video stream, or 0 when it cannot be read.
fn source_duration_ms(path: &Path) -> f64 {
    let mf = MfGuard::new().ok().and_then(|_g| {
        VideoReader::open(path, PixelFormat::Nv12, false)
            .ok()
            .map(|r| r.duration as f64 / 10_000.0)
    });
    // Fragmented recordings carry no duration in the moov: sum the fragments.
    mf.filter(|d| *d > 0.0)
        .or_else(|| crate::mp4info::stream_duration_ms(path))
        .unwrap_or(0.0)
}

/// Decoded project images shared by every output of a batch.
struct Images {
    background: Option<crate::background::RgbaImage>,
    webcam_bg: Option<crate::background::RgbaImage>,
}

fn load_images(p: &RenderProject) -> Result<Images> {
    let background = match &p.style.background_image {
        Some(b) => Some(crate::image::decode_image(&b.path)?),
        None => None,
    };
    let webcam_bg = match &p.style.webcam_bg {
        crate::model::WebcamBg::Image(path)
            if p.style.webcam_key.is_some() || p.style.webcam_person =>
        {
            Some(crate::image::decode_image(path)?)
        }
        _ => None,
    };
    Ok(Images {
        background,
        webcam_bg,
    })
}

fn batch_inner(
    p: &RenderProject,
    jobs: &[BatchJob],
    opts: &ExportOptions,
    cancel: &AtomicBool,
    progress: &mut BatchProgress<'_>,
) -> Vec<Result<ExportStats>> {
    let started = Instant::now();
    let trace_on = std::env::var_os("FROSTCAP_EXPORT_TRACE").is_some();
    let trace = |what: &str| {
        if trace_on {
            eprintln!("[export] {:>7.3}s {what}", started.elapsed().as_secs_f64());
        }
    };
    let mut results: Vec<Option<Result<ExportStats>>> = (0..jobs.len()).map(|_| None).collect();
    let all_err = |results: &mut Vec<Option<Result<ExportStats>>>, e: &RenderError| {
        for r in results.iter_mut().filter(|r| r.is_none()) {
            *r = Some(Err(match e {
                RenderError::Cancelled => RenderError::Cancelled,
                other => RenderError::Media(other.to_string()),
            }));
        }
    };
    for i in 0..jobs.len() {
        progress(i, 0.0, Stage::Preparing);
    }
    if cancel.load(Ordering::Relaxed) {
        all_err(&mut results, &RenderError::Cancelled);
        return finish(results);
    }
    if !p.screen.is_file() {
        let e = RenderError::Project(format!("missing {}", p.screen.display()));
        all_err(&mut results, &e);
        return finish(results);
    }
    // The decoder's real duration is the ground truth: never size frame lists or
    // audio buffers from an overstated `durationMs`.
    let real_ms = source_duration_ms(&p.screen);
    trace(&format!(
        "source duration {real_ms:.1} ms (project claims {:.1})",
        p.duration_ms
    ));
    let mut clamped = p.clone();
    clamped.clamp_to_source(real_ms);
    let p = &clamped;
    if p.output_ms() <= 0.0 {
        let e = RenderError::Project("nothing to export (empty timeline)".into());
        all_err(&mut results, &e);
        return finish(results);
    }
    let images = match load_images(p) {
        Ok(i) => i,
        Err(e) => {
            all_err(&mut results, &e);
            return finish(results);
        }
    };
    // One measuring pass (loudness) for the whole batch; every MP4 output then
    // pulls its own streaming mix (bounded memory, any duration).
    let warnings: Vec<String> = Vec::new();
    let plan = if jobs.iter().any(|j| j.preset.format.is_mp4_container()) {
        for (i, j) in jobs.iter().enumerate() {
            if j.preset.format.is_mp4_container() {
                progress(i, 0.01, Stage::Audio);
            }
        }
        match crate::mixer::MixPlan::new(p) {
            Ok(a) => a,
            Err(e) => {
                all_err(&mut results, &e);
                return finish(results);
            }
        }
    } else {
        None
    };
    trace("audio mixed");
    for (fps, idxs) in group_by_fps(jobs, p.view_size()) {
        let group: Vec<(usize, &BatchJob)> = idxs.iter().map(|&i| (i, &jobs[i])).collect();
        let r = run_group(
            p, &group, fps, opts, cancel, progress, &images, &plan, &warnings, &trace,
        );
        match r {
            Ok(stats) => {
                for (i, s) in idxs.iter().zip(stats) {
                    results[*i] = Some(Ok(s));
                }
            }
            Err(e) => {
                for i in &idxs {
                    results[*i] = Some(Err(match &e {
                        RenderError::Cancelled => RenderError::Cancelled,
                        other => RenderError::Media(other.to_string()),
                    }));
                }
            }
        }
        if cancel.load(Ordering::Relaxed) {
            all_err(&mut results, &RenderError::Cancelled);
            break;
        }
    }
    finish(results)
}

fn finish(results: Vec<Option<Result<ExportStats>>>) -> Vec<Result<ExportStats>> {
    results
        .into_iter()
        .map(|r| r.unwrap_or(Err(RenderError::Cancelled)))
        .collect()
}

/// Everything that belongs to one output while a group renders.
struct Out {
    idx: usize,
    out_path: PathBuf,
    r: Resolved,
    tmp: TempOut,
    enc: Encoder,
    comp: Compositor,
    hardware_encode: bool,
    cur_caption: Option<usize>,
    caption_overlay: Option<Overlay>,
    cur_keys: String,
    ann_items: Vec<crate::text::TextItem>,
}

#[allow(clippy::too_many_arguments)]
fn run_group(
    p: &RenderProject,
    group: &[(usize, &BatchJob)],
    fps: u32,
    opts: &ExportOptions,
    cancel: &AtomicBool,
    progress: &mut BatchProgress<'_>,
    images: &Images,
    plan: &Option<std::sync::Arc<crate::mixer::MixPlan>>,
    warnings: &[String],
    trace: &dyn Fn(&str),
) -> Result<Vec<ExportStats>> {
    let started = Instant::now();
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err(RenderError::Cancelled)
        } else {
            Ok(())
        }
    };
    let out_ms = p.output_ms();
    let n_frames = ((out_ms * fps as f64 / 1000.0).ceil() as u64).max(1);
    for (_, j) in group {
        if let Some(parent) = j.out_path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| RenderError::io(parent, e))?;
        }
        if j.preset.format == OutputFormat::Av1 && !crate::mf::encoder_caps().av1 {
            return Err(RenderError::Settings(
                "this PC has no AV1 encoder (Media Foundation); pick MP4 (H.264)".into(),
            ));
        }
    }
    // Decoders open on their own threads while the GPU device is fetched.
    let mut screen = Decoder::spawn(
        p.screen.clone(),
        opts.hardware_codecs,
        frame_times(p, fps, n_frames, 0.0),
    );
    let mut cam = match &p.webcam {
        Some(path) if p.style.webcam_enabled && path.is_file() => Some(Decoder::spawn(
            path.clone(),
            opts.hardware_codecs,
            frame_times(p, fps, n_frames, p.webcam_offset_ms),
        )),
        _ => None,
    };
    let allow_sw = opts.allow_software_gpu;
    let gpu_job = std::thread::spawn(move || Gpu::shared(allow_sw, false));
    // Encoders (the slow MFT creation) start while the GPU / decoders finish opening.
    let mut pending: Vec<(usize, &BatchJob, Resolved, TempOut, Encoder)> = Vec::new();
    for &(idx, j) in group {
        let r = p.resolve(&j.preset);
        let tmp = TempOut {
            path: temp_path(&j.out_path),
            keep: false,
        };
        let out_audio = match plan {
            Some(pl) if r.format.is_mp4_container() => Some(pl.stream()?),
            _ => None,
        };
        let enc = Encoder::spawn(tmp.path.clone(), r, out_audio, opts.hardware_codecs, out_ms);
        pending.push((idx, j, r, tmp, enc));
    }
    let screen_info = screen.info()?;
    let cam_info = match cam.as_mut() {
        Some(c) => Some(c.info()?),
        None => None,
    };
    let hardware_decode = screen_info.hardware;
    let src = (screen_info.width, screen_info.height);
    trace("decoder opened");
    let gpu = gpu_job
        .join()
        .map_err(|_| RenderError::Gpu("GPU setup thread panicked".into()))??;
    trace("gpu device (cached or new)");
    let needs_text = (p.style.captions_enabled && !p.captions.is_empty())
        || (p.style.show_keys && !p.keys.is_empty())
        || p.annotations
            .iter()
            .any(|a| a.kind == crate::model::AnnKind::Text);
    let text = if needs_text {
        TextRenderer::load_system()
    } else {
        None
    };
    let mut outs: Vec<Out> = Vec::with_capacity(group.len());
    for (idx, j, r, tmp, mut enc) in pending {
        check()?;
        let (w, h) = (r.width, r.height);
        let lay = math::layout(w as f64, h as f64, src.0 as f64, src.1 as f64, p);
        let levels = screen_levels(p, &lay, src.0);
        let readback = if matches!(r.format, OutputFormat::Gif | OutputFormat::Apng) {
            Readback::Rgba
        } else {
            Readback::Nv12
        };
        let mut comp = Compositor::new(
            gpu.clone(),
            w,
            h,
            src,
            levels,
            cam_info.map(|c| (c.width, c.height)),
            readback,
        )?;
        if let (Some(img), Some(b)) = (&images.background, &p.style.background_image) {
            let sigma = crate::background::blur_sigma_px(b.blur, h);
            let fit = b.fit;
            let buf = crate::background::try_compose(img, w, h, fit, sigma).ok_or_else(|| {
                RenderError::Media("out of memory preparing the background".into())
            })?;
            comp.set_background(Some(&buf));
        }
        if let Some(img) = &images.webcam_bg {
            let side = ((p.style.webcam_size * h as f64).round() as u32).clamp(8, 2048);
            let buf = crate::background::compose(img, side, side, crate::model::BgFit::Cover, 0.0);
            comp.set_webcam_background(Some((&buf, side)));
        }
        let hardware_encode = enc.ready()?;
        outs.push(Out {
            idx,
            out_path: j.out_path.clone(),
            r,
            tmp,
            enc,
            comp,
            hardware_encode,
            cur_caption: None,
            caption_overlay: None,
            cur_keys: String::new(),
            ann_items: Vec::new(),
        });
    }
    let setup_s = started.elapsed().as_secs_f64();
    trace(&format!("outputs ready (group setup {setup_s:.3}s)"));
    let (mut t_dec, mut t_gpu, mut t_enc) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..n_frames {
        check()?;
        let lap = Instant::now();
        let t_out = i as f64 * 1000.0 / fps as f64;
        let t_src = p.source_time(t_out);
        let sframe = screen.next()?;
        let cframe = match (cam.as_mut(), cam_info) {
            (Some(c), Some(_)) => c.next()?,
            _ => None,
        };
        t_dec += lap.elapsed().as_secs_f64();
        // Once per camera frame, shared by every output. A frame that did not
        // change keeps the mask already uploaded.
        let mask: Option<Vec<u8>> = match (&cframe, cam_info) {
            (Some(f), Some(ci)) if p.style.webcam_person => Some(crate::segment::mask_from_nv12(
                &f.y,
                &f.uv,
                f.pitch,
                ci.width as usize,
                ci.height as usize,
                ci.bt709,
                ci.full_range,
            )),
            _ => None,
        };
        for o in &mut outs {
            let lap = Instant::now();
            let (w, h) = (o.r.width, o.r.height);
            if let Some(f) = &sframe {
                let si = &screen_info;
                o.comp
                    .upload_screen_nv12(&f.y, &f.uv, f.pitch, si.bt709, si.full_range);
            }
            let mut cam_uv = [0.0f32, 0.0, 1.0, 1.0];
            let mut cam_lod = 0.0f32;
            if let Some(ci) = cam_info.filter(|_| cam.is_some()) {
                if let Some(f) = &cframe {
                    o.comp
                        .upload_webcam_nv12(&f.y, &f.uv, f.pitch, ci.bt709, ci.full_range);
                }
                if let Some(m) = &mask {
                    o.comp.set_webcam_mask(m);
                }
                // Cover-fit the camera into the square bubble.
                let (cw, ch) = (ci.width as f32, ci.height as f32);
                let a = cw / ch.max(1.0);
                if a >= 1.0 {
                    let u0 = (1.0 - 1.0 / a) / 2.0;
                    cam_uv = [u0, 0.0, 1.0 - u0, 1.0];
                } else {
                    let v0 = (1.0 - a) / 2.0;
                    cam_uv = [0.0, v0, 1.0, 1.0 - v0];
                }
                let bubble = (p.style.webcam_size * h as f64) as f32;
                cam_lod = (ch.min(cw) / bubble.max(1.0)).log2().max(0.0);
            }
            let s = scene::build(p, w as f64, h as f64, t_src, cam.is_some());
            if let Some(t) = &text {
                if s.caption != o.cur_caption {
                    o.cur_caption = s.caption;
                    o.caption_overlay = s.caption.and_then(|ci| {
                        let st = &p.style;
                        t.caption(
                            &p.captions[ci].text,
                            w as f64,
                            h as f64,
                            st.caption_font,
                            st.caption_top,
                            st.caption_bg,
                        )
                    });
                    o.comp.set_caption(o.caption_overlay.as_ref());
                }
                let key_text = s.keys.as_ref().map_or("", |k| k.text.as_str());
                if key_text != o.cur_keys {
                    o.cur_keys = key_text.to_owned();
                    let unit = h as f64 / 1080.0;
                    let mut bottom = h as f64 - 48.0 * unit;
                    if let Some(c) = o.caption_overlay.as_ref().filter(|_| !p.style.caption_top) {
                        bottom = bottom.min(c.y as f64 - 4.0 * unit);
                    }
                    let ov = (!o.cur_keys.is_empty())
                        .then(|| t.keys(&o.cur_keys, w as f64, h as f64, bottom))
                        .flatten();
                    o.comp.set_keys(ov.as_ref());
                }
                // Text annotations: one output-sized layer, rebuilt when it changes.
                let unit = h as f64 / 1080.0;
                if sync_text_items(&mut o.ann_items, &s, p, unit) {
                    let layer = t.annotation_layer(&o.ann_items, w as usize, h as usize);
                    o.comp.set_annotation_text(layer.as_deref());
                }
            }
            let keys_alpha = s.keys.as_ref().map_or(0.0, |k| k.alpha);
            for b in o.enc.reclaim() {
                o.comp.recycle(b);
            }
            let done = o.comp.submit(&s, i, keys_alpha, cam_uv, cam_lod)?;
            t_gpu += lap.elapsed().as_secs_f64();
            let lap = Instant::now();
            for (tag, data) in done {
                o.enc.send(tag, data)?;
            }
            t_enc += lap.elapsed().as_secs_f64();
        }
        if i % 4 == 0 || i + 1 == n_frames {
            let f = 0.03 + 0.95 * (i + 1) as f64 / n_frames as f64;
            for o in &outs {
                progress(o.idx, f, Stage::Rendering);
            }
        }
        // Every output has used the frames; hand the buffers back to the decoders.
        screen.recycle(sframe);
        if let Some(c) = cam.as_ref() {
            c.recycle(cframe);
        }
    }
    for o in &mut outs {
        for (tag, data) in o.comp.flush()? {
            o.enc.send(tag, data)?;
        }
    }
    check()?;
    trace(&format!(
        "frames submitted: decode wait {t_dec:.2}s, gpu submit/wait {t_gpu:.2}s, encoder queue wait {t_enc:.2}s"
    ));
    for o in &outs {
        progress(o.idx, 0.985, Stage::Finalizing);
    }
    drop(screen);
    drop(cam);
    let mut stats = Vec::with_capacity(outs.len());
    let has_audio = plan.is_some();
    // Finalize every encoder first, then commit (rename) all outputs.
    let mut finished = Vec::with_capacity(outs.len());
    for o in outs {
        let Out {
            idx,
            out_path,
            r,
            tmp,
            enc,
            comp,
            hardware_encode,
            ..
        } = o;
        enc.finish()?;
        let adapter = comp.adapter().to_owned();
        let software_gpu = comp.software();
        drop(comp);
        finished.push((
            idx,
            out_path,
            r,
            tmp,
            hardware_encode,
            adapter,
            software_gpu,
        ));
    }
    for (idx, out_path, r, mut tmp, hardware_encode, adapter, software_gpu) in finished {
        std::fs::rename(&tmp.path, &out_path).map_err(|e| RenderError::io(&out_path, e))?;
        tmp.keep = true;
        let bytes = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        let elapsed_s = started.elapsed().as_secs_f64();
        progress(idx, 1.0, Stage::Done);
        stats.push(ExportStats {
            out_path,
            bytes,
            frames: n_frames,
            duration_ms: out_ms,
            elapsed_s,
            warnings: warnings.to_vec(),
            setup_s,
            realtime_factor: (out_ms / 1000.0) / elapsed_s.max(1e-6),
            adapter,
            software_gpu,
            hardware_decode,
            hardware_encode,
            audio: has_audio && r.format.is_mp4_container(),
            width: r.width,
            height: r.height,
            fps: r.fps,
            format: r.format,
        });
    }
    Ok(stats)
}

/// Mip levels of the screen texture: enough to minify the picture into `lay`, plus
/// what the strongest blur or pixelate annotation samples above that (too few levels
/// would silently weaken it and leave what it hides readable).
pub(crate) fn screen_levels(p: &RenderProject, lay: &math::Layout, src_w: u32) -> u32 {
    use crate::model::AnnKind;
    let max_lod = (f64::from(src_w) / lay.content.w.max(1.0)).log2().max(0.0);
    let zoom = p.zooms.iter().fold(1.0, |m: f64, z| m.max(z.scale));
    let view = p.view();
    let crop = view.w.max(view.h); // the crop enlarges the picture by 1 / this
    // Blur starts at the level of the whole (uncropped) picture.
    let whole_lod = (f64::from(src_w) / (lay.content.w * crop).max(1.0))
        .log2()
        .max(0.0);
    // Mirrors the blur and pixelate levels of detail in shaders.wgsl.
    let extra = p.annotations.iter().fold(1.0, |m: f64, a| {
        let k = a.strength.clamp(0.0, 1.0);
        m.max(match a.kind {
            AnnKind::Blur => whole_lod - max_lod + 1.0 + 5.0 * k,
            AnnKind::Pixelate => ((3.0 + 37.0 * k) * lay.unit * zoom / crop).log2(),
            _ => 0.0,
        })
    });
    (max_lod + extra).ceil() as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_picture_is_loaded_for_the_person_finder_too() {
        let mut p = RenderProject::empty_for_tests();
        p.style.webcam_bg = crate::model::WebcamBg::Image("no-such-picture.png".into());
        assert!(
            load_images(&p).unwrap().webcam_bg.is_none(),
            "no mask, no load"
        );
        p.style.webcam_person = true;
        assert!(load_images(&p).is_err(), "the missing file is now opened");
    }

    #[test]
    fn blur_and_pixelate_get_the_mip_levels_they_ask_for() {
        use crate::model::{Ann, AnnKind};
        let mut p = RenderProject::empty_for_tests();
        p.style.padding = 0.0;
        let lay = math::layout(1920.0, 1080.0, 1920.0, 1080.0, &p);
        let plain = screen_levels(&p, &lay, 1920);
        let ann = |kind| Ann {
            id: "a".into(),
            kind,
            start: 0.0,
            end: 1.0,
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            x2: 1.0,
            y2: 1.0,
            color: [0.0; 3],
            stroke: 0.0,
            fill: false,
            text: String::new(),
            font: 40.0,
            opacity: 1.0,
            strength: 1.0,
            dim: 0.0,
            radius: 0.0,
            fade: 0.0,
        };
        p.annotations = vec![ann(AnnKind::Rect)];
        assert_eq!(
            screen_levels(&p, &lay, 1920),
            plain,
            "other shapes need none"
        );
        // Highest level used: video lod + 1 + 5 for blur, + log2(40 px block) for pixelate.
        let lod = (1920.0 / lay.content.w).log2().max(0.0);
        p.annotations = vec![ann(AnnKind::Blur)];
        assert!(f64::from(screen_levels(&p, &lay, 1920) - 1) >= lod + 6.0);
        p.annotations = vec![ann(AnnKind::Pixelate)];
        let block = (40.0 * lay.unit).log2();
        assert!(f64::from(screen_levels(&p, &lay, 1920) - 1) >= lod + block);
        // A half-size crop shows the picture twice as large, so the blocks double too.
        p.crop = Some(frostcap_project::CropRect {
            x: 0.25,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        });
        let lay = math::layout(1920.0, 1080.0, 1920.0, 1080.0, &p);
        let lod = (1920.0 / lay.content.w).log2().max(0.0);
        assert!(f64::from(screen_levels(&p, &lay, 1920) - 1) >= lod + block + 1.0);
        // A cropped blur reaches the same source level as an uncropped one (4K source, 720p out).
        let full = math::layout(1280.0, 720.0, 3840.0, 2160.0, &{
            let mut q = RenderProject::empty_for_tests();
            q.style.padding = 0.0;
            q
        });
        let uncropped = (3840.0 / full.content.w).log2();
        let lay = math::layout(1280.0, 720.0, 3840.0, 2160.0, &p);
        p.annotations = vec![ann(AnnKind::Blur)];
        assert!(f64::from(screen_levels(&p, &lay, 3840) - 1) >= uncropped + 6.0);
    }
    use crate::model::Piece;

    fn scratch(name: &str) -> PathBuf {
        let base = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        let d = base
            .join("test-tmp")
            .join(format!("render-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn fake_project(dir: &Path) -> RenderProject {
        std::fs::write(dir.join("screen.mp4"), b"not an mp4").unwrap();
        RenderProject {
            dir: dir.to_path_buf(),
            screen: dir.join("screen.mp4"),
            ..RenderProject::empty_for_tests()
        }
    }

    /// A webcam track can end long before the screen does (its window was
    /// closed): the last frame stays, and the export must not fail.
    #[test]
    #[ignore = "needs Media Foundation"]
    fn a_track_that_ended_early_holds_its_last_frame() {
        let d = scratch("short-track");
        let path = d.join("short.mp4");
        let _mf = MfGuard::new().unwrap();
        let (w, h) = (320u32, 240u32);
        let mut wr = Mp4Writer::create_codec(
            &path,
            w,
            h,
            30,
            2_000_000,
            false,
            false,
            crate::mf::VideoCodec::H264,
        )
        .unwrap();
        for _ in 0..30 {
            wr.write_video(&vec![128u8; wr.nv12_len()]).unwrap();
        }
        wr.finish().unwrap();
        let reader = VideoReader::open(&path, PixelFormat::Nv12, false).unwrap();
        let mut s = Stream::new(reader);
        s.advance(0).unwrap();
        s.advance(5_000_000).unwrap();
        // Jumping from the middle to long after the end lands on the last frame.
        assert!(s.advance(50_000_000).unwrap());
        let last = s.cur.as_ref().map(|f| f.pts);
        assert!(last > Some(9_500_000), "the final frame, got {last:?}");
        assert!(!s.advance(90_000_000).unwrap(), "nothing new after the end");
        assert_eq!(s.cur.as_ref().map(|f| f.pts), last);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn refuses_to_overwrite_inputs() {
        let d = scratch("inputs");
        let p = fake_project(&d);
        let never = AtomicBool::new(false);
        let r = export_project(
            &p,
            &ExportPreset::default(),
            &p.screen,
            &ExportOptions::default(),
            &never,
            &mut |_, _| {},
        );
        assert!(matches!(r, Err(RenderError::Settings(_))), "{r:?}");
        assert_eq!(std::fs::read(&p.screen).unwrap(), b"not an mp4");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cancel_leaves_no_files() {
        let d = scratch("cancel");
        let p = fake_project(&d);
        let out = d.join("out").join("x.mp4");
        let cancel = AtomicBool::new(true);
        let r = export_project(
            &p,
            &ExportPreset::default(),
            &out,
            &ExportOptions::default(),
            &cancel,
            &mut |_, _| {},
        );
        assert!(matches!(r, Err(RenderError::Cancelled)), "{r:?}");
        let left: Vec<_> = std::fs::read_dir(d.join("out"))
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn pack_nv12_copies_rows_and_rejects_short_planes() {
        // 3x2 picture, source pitch 5: Y rows "abc..", "def.."; UV row "uvUV.".
        let y = b"abc..def";
        let uv = b"uvUV";
        let n = pack_nv12(y, uv, 5, 3, 2).unwrap();
        assert_eq!(n.pitch, 4);
        assert_eq!(&n.y, b"abc\0def\0");
        assert_eq!(&n.uv, b"uvUV");
        assert!(pack_nv12(&y[..7], uv, 5, 3, 2).is_none()); // last Y row cut short
        assert!(pack_nv12(y, &uv[..3], 5, 3, 2).is_none()); // UV row cut short
        assert!(pack_nv12(y, uv, 2, 3, 2).is_none()); // pitch below width
    }

    /// Reusing a buffer must give the bytes a fresh allocation gives, including
    /// the zero padding column of an odd-width frame, and must not reallocate.
    #[test]
    fn pack_nv12_into_reuses_buffers_and_matches_a_fresh_pack() {
        let y1 = b"abc..def";
        let uv1 = b"uvUV";
        let y2 = b"XYZ..123";
        let uv2 = b"wxWX";
        let mut buf = Nv12::default();
        assert!(pack_nv12_into(y1, uv1, 5, 3, 2, &mut buf));
        let (yp, uvp) = (buf.y.as_ptr(), buf.uv.as_ptr());
        // Dirty the padding like a stale frame would leave it.
        buf.y[3] = 0xFF;
        buf.y[7] = 0xFF;
        assert!(pack_nv12_into(y2, uv2, 5, 3, 2, &mut buf));
        let fresh = pack_nv12(y2, uv2, 5, 3, 2).unwrap();
        assert_eq!(
            (&buf.y, &buf.uv, buf.pitch),
            (&fresh.y, &fresh.uv, fresh.pitch)
        );
        assert_eq!(&buf.y, b"XYZ\x00123\x00");
        assert_eq!((buf.y.as_ptr(), buf.uv.as_ptr()), (yp, uvp));
        // A differently sized frame resizes the same buffer correctly.
        let big_y = vec![7u8; 8 * 4];
        let big_uv = vec![9u8; 8 * 2];
        assert!(pack_nv12_into(&big_y, &big_uv, 8, 8, 4, &mut buf));
        let fresh = pack_nv12(&big_y, &big_uv, 8, 8, 4).unwrap();
        assert_eq!(
            (&buf.y, &buf.uv, buf.pitch),
            (&fresh.y, &fresh.uv, fresh.pitch)
        );
        // Failure is reported, as before.
        assert!(!pack_nv12_into(&y1[..7], uv1, 5, 3, 2, &mut buf));
    }

    fn text_ann(text: &str, start: f64, end: f64) -> crate::model::Ann {
        crate::model::Ann {
            id: "t".into(),
            kind: crate::model::AnnKind::Text,
            start,
            end,
            x: 0.1,
            y: 0.2,
            w: 0.3,
            h: 0.2,
            x2: 0.0,
            y2: 0.0,
            color: [1.0, 0.5, 0.0],
            stroke: 4.0,
            fill: false,
            text: text.into(),
            font: 54.0,
            opacity: 1.0,
            strength: 0.0,
            dim: 0.0,
            radius: 0.0,
            fade: 0.0,
        }
    }

    /// The per-frame text item list is updated in place: same content as a
    /// rebuilt list, "changed" only when it really changed, and an unchanged
    /// frame touches no allocation.
    #[test]
    fn sync_text_items_updates_in_place_and_reports_changes() {
        let mut p = RenderProject::empty_for_tests();
        let mut rect = text_ann("", 0.0, 1000.0);
        rect.kind = crate::model::AnnKind::Rect;
        p.annotations = vec![
            text_ann("Alpha", 0.0, 1000.0),
            rect,
            text_ann("Beta", 500.0, 1500.0),
        ];
        let (w, h) = (1920.0, 1080.0);
        let at = |t: f64| scene::build(&p, w, h, t, false);
        let mut items = Vec::new();

        let s = at(100.0);
        assert!(sync_text_items(&mut items, &s, &p, h / 1080.0));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "Alpha");
        assert_eq!(items[0].font_px, 54.0);
        assert_eq!(items[0].color, [1.0, 0.5, 0.0]);
        let (tp, cap) = (items[0].text.as_ptr(), items[0].text.capacity());
        assert!(!sync_text_items(&mut items, &s, &p, h / 1080.0));
        assert_eq!(
            items[0].text.as_ptr(),
            tp,
            "unchanged frame must not realloc"
        );
        assert_eq!(items[0].text.capacity(), cap);

        let s = at(700.0);
        assert!(sync_text_items(&mut items, &s, &p, h / 1080.0));
        let names: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(names, ["Alpha", "Beta"]);

        let s = at(1200.0);
        assert!(sync_text_items(&mut items, &s, &p, h / 1080.0));
        let names: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(names, ["Beta"]);

        let s = at(2000.0);
        assert!(sync_text_items(&mut items, &s, &p, h / 1080.0));
        assert!(items.is_empty());
        assert!(!sync_text_items(&mut items, &s, &p, h / 1080.0));

        // Fading changes the alpha only: reported as a change, text kept.
        let mut p2 = p.clone();
        p2.annotations[0].fade = 400.0;
        let s = scene::build(&p2, w, h, 100.0, false);
        let mut items = Vec::new();
        assert!(sync_text_items(&mut items, &s, &p2, h / 1080.0));
        let a0 = items[0].alpha;
        let s = scene::build(&p2, w, h, 200.0, false);
        assert!(sync_text_items(&mut items, &s, &p2, h / 1080.0));
        assert!(items[0].alpha > a0);
    }

    #[test]
    fn frame_schedule_follows_cuts_speed_and_offset() {
        let mut p = RenderProject::empty_for_tests();
        p.pieces = vec![
            Piece {
                src_start: 1000.0,
                src_end: 1100.0,
                speed: 1.0,
            },
            Piece {
                src_start: 0.0,
                src_end: 100.0,
                speed: 2.0,
            },
        ];
        // 150 ms of output at 20 fps = 3 frames.
        let t = frame_times(&p, 20, 3, 0.0);
        assert_eq!(t, vec![10_000_000, 10_500_000, 0]);
        // Webcam offset shifts the clock (webcam starts 250 ms after video t=0).
        assert_eq!(frame_times(&p, 20, 1, 250.0), vec![7_500_000]);
    }

    fn job(path: &Path, fps: u32, format: OutputFormat) -> BatchJob {
        BatchJob {
            preset: ExportPreset {
                fps,
                format,
                ..ExportPreset::default()
            },
            out_path: path.to_path_buf(),
        }
    }

    #[test]
    fn batch_groups_jobs_by_resolved_fps_in_order() {
        let jobs = [
            job(Path::new("a.mp4"), 60, OutputFormat::Mp4),
            job(Path::new("b.gif"), 60, OutputFormat::Gif), // GIF caps at 30 fps
            job(Path::new("c.mp4"), 30, OutputFormat::Mp4),
            job(Path::new("d.mp4"), 60, OutputFormat::Mp4),
        ];
        let groups = group_by_fps(&jobs, (1920, 1080));
        assert_eq!(groups, vec![(60, vec![0, 3]), (30, vec![1, 2])]);
    }

    #[test]
    fn batch_validates_outputs_before_any_work_and_reports_per_job() {
        let d = scratch("batch-bad");
        let p = fake_project(&d);
        let never = AtomicBool::new(false);
        let out = d.join("o").join("x.mp4");
        let jobs = [
            job(&out, 30, OutputFormat::Mp4),
            job(&out, 30, OutputFormat::Mp4), // duplicate target
            job(&p.screen, 30, OutputFormat::Mp4), // overwrites an input
        ];
        let mut seen = Vec::new();
        let r = export_batch(
            &p,
            &jobs,
            &ExportOptions::default(),
            &never,
            &mut |i, _, _| seen.push(i),
        );
        assert_eq!(r.len(), 3);
        assert!(
            r.iter().all(|x| matches!(x, Err(RenderError::Settings(_)))),
            "{r:?}"
        );
        assert_eq!(std::fs::read(&p.screen).unwrap(), b"not an mp4");
        assert!(!d.join("o").exists(), "nothing was created");
        // An empty batch is a no-op.
        assert!(
            export_batch(
                &p,
                &[],
                &ExportOptions::default(),
                &never,
                &mut |_, _, _| {}
            )
            .is_empty()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn batch_cancel_reports_cancelled_for_every_job_and_leaves_no_files() {
        let d = scratch("batch-cancel");
        let p = fake_project(&d);
        let cancel = AtomicBool::new(true);
        let jobs = [
            job(&d.join("o").join("a.mp4"), 30, OutputFormat::Mp4),
            job(&d.join("o").join("b.mp4"), 60, OutputFormat::Mp4),
        ];
        let r = export_batch(
            &p,
            &jobs,
            &ExportOptions::default(),
            &cancel,
            &mut |_, _, _| {},
        );
        assert!(
            r.iter().all(|x| matches!(x, Err(RenderError::Cancelled))),
            "{r:?}"
        );
        let left: Vec<_> = std::fs::read_dir(d.join("o"))
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
