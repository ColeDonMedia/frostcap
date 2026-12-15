//! APNG output: lossless animated PNG. Each frame is encoded by the `png` crate
//! (MIT/Apache) and the chunks are assembled here, so the frame count need not be
//! known up front (the `acTL` chunk is patched at the end). Identical consecutive
//! frames are merged into one longer frame.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::error::{RenderError, Result};

const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// Byte offset of the `acTL` frame count: signature (8) + IHDR chunk (25) + length and type (8).
const ACTL_DATA: u64 = 41;

fn err(e: impl std::fmt::Display) -> RenderError {
    RenderError::Media(format!("apng: {e}"))
}

fn chunk(out: &mut impl Write, kind: &[u8; 4], data: &[u8]) -> Result<()> {
    let mut h = crc32fast::Hasher::new();
    h.update(kind);
    h.update(data);
    out.write_all(&(data.len() as u32).to_be_bytes())
        .map_err(err)?;
    out.write_all(kind).map_err(err)?;
    out.write_all(data).map_err(err)?;
    out.write_all(&h.finalize().to_be_bytes()).map_err(err)
}

/// Streaming APNG writer.
pub struct ApngWriter {
    out: BufWriter<File>,
    path: PathBuf,
    w: u32,
    h: u32,
    /// Frame waiting for its end time (RGBA, start ms).
    pending: Option<(Vec<u8>, f64)>,
    frames: u32,
    seq: u32,
    /// Whole milliseconds already written, so rounding never accumulates.
    emitted: i64,
}

impl ApngWriter {
    /// Create `path` (looping forever).
    pub fn create(path: &Path, w: u32, h: u32) -> Result<Self> {
        let f = File::create(path).map_err(|e| RenderError::io(path, e))?;
        let mut out = BufWriter::new(f);
        out.write_all(&SIG).map_err(err)?;
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
        chunk(&mut out, b"IHDR", &ihdr)?;
        chunk(&mut out, b"acTL", &[0; 8])?; // frame count patched in finish()
        Ok(Self {
            out,
            path: path.to_path_buf(),
            w,
            h,
            pending: None,
            frames: 0,
            seq: 0,
            emitted: 0,
        })
    }

    /// Add an RGBA frame that starts at `t_ms` (output clock). A frame identical to
    /// the previous one only extends it.
    pub fn push(&mut self, rgba: &[u8], t_ms: f64) -> Result<()> {
        if let Some((prev, _)) = &self.pending
            && prev == rgba
        {
            return Ok(());
        }
        if self.pending.is_some() {
            self.flush(t_ms)?;
        }
        self.pending = Some((rgba.to_vec(), t_ms));
        Ok(())
    }

    fn flush(&mut self, end_ms: f64) -> Result<()> {
        let Some((rgba, _)) = self.pending.take() else {
            return Ok(());
        };
        let mut png_bytes = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png_bytes, self.w, self.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.set_compression(png::Compression::Fast);
            let mut wr = e.write_header().map_err(err)?;
            wr.write_image_data(&rgba).map_err(err)?;
            wr.finish().map_err(err)?;
        }
        let mut idat = Vec::new();
        let mut i = SIG.len();
        while i + 12 <= png_bytes.len() {
            let len = u32::from_be_bytes(png_bytes[i..i + 4].try_into().unwrap()) as usize;
            if &png_bytes[i + 4..i + 8] == b"IDAT" {
                idat.extend_from_slice(&png_bytes[i + 8..i + 8 + len]);
            }
            i += 12 + len;
        }
        // Delay fields are u16 ms: a longer still is written as repeats of the
        // same image, so total playing time stays exact.
        let mut left = ((end_ms.round() as i64) - self.emitted).max(1);
        self.emitted += left;
        while left > 0 {
            let delay = left.min(u16::MAX as i64) as u16;
            left -= delay as i64;
            let mut fctl = Vec::with_capacity(26);
            fctl.extend_from_slice(&self.seq.to_be_bytes());
            fctl.extend_from_slice(&self.w.to_be_bytes());
            fctl.extend_from_slice(&self.h.to_be_bytes());
            fctl.extend_from_slice(&[0; 8]); // x and y offset
            fctl.extend_from_slice(&delay.to_be_bytes());
            fctl.extend_from_slice(&1000u16.to_be_bytes());
            fctl.extend_from_slice(&[0, 0]); // dispose none, blend source
            self.seq += 1;
            chunk(&mut self.out, b"fcTL", &fctl)?;
            if self.frames == 0 {
                chunk(&mut self.out, b"IDAT", &idat)?;
            } else {
                let mut fdat = self.seq.to_be_bytes().to_vec();
                fdat.extend_from_slice(&idat);
                self.seq += 1;
                chunk(&mut self.out, b"fdAT", &fdat)?;
            }
            self.frames += 1;
        }
        Ok(())
    }

    /// Write the last frame (ending at `end_ms`) and the trailer.
    pub fn finish(mut self, end_ms: f64) -> Result<()> {
        if let Some((_, start)) = self.pending.as_ref() {
            self.flush(end_ms.max(start + 1.0))?;
        }
        if self.frames == 0 {
            return Err(err("no frames"));
        }
        chunk(&mut self.out, b"IEND", &[])?;
        let mut f = self.out.into_inner().map_err(|e| err(e.error()))?;
        let mut data = [0u8; 8];
        data[..4].copy_from_slice(&self.frames.to_be_bytes()); // num_plays 0 = forever
        let mut h = crc32fast::Hasher::new();
        h.update(b"acTL");
        h.update(&data);
        f.seek(SeekFrom::Start(ACTL_DATA))
            .map_err(|e| RenderError::io(&self.path, e))?;
        f.write_all(&data)
            .map_err(|e| RenderError::io(&self.path, e))?;
        f.write_all(&h.finalize().to_be_bytes())
            .map_err(|e| RenderError::io(&self.path, e))?;
        f.flush().map_err(|e| RenderError::io(&self.path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
        c.iter()
            .copied()
            .cycle()
            .take((w * h * 4) as usize)
            .collect()
    }

    /// (num_frames, num_plays, per-frame (delay_ms, rgba of first pixel))
    fn read(path: &Path) -> (u32, u32, Vec<(u32, [u8; 4])>) {
        let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
        let mut r = dec.read_info().unwrap();
        let ac = r.info().animation_control().copied().expect("acTL");
        let mut frames = Vec::new();
        let mut buf = vec![0u8; r.output_buffer_size().unwrap()];
        for _ in 0..ac.num_frames {
            r.next_frame(&mut buf).unwrap();
            let fc = r.info().frame_control().copied().unwrap();
            let ms = fc.delay_num as u32 * 1000 / fc.delay_den.max(1) as u32;
            frames.push((ms, [buf[0], buf[1], buf[2], buf[3]]));
        }
        (ac.num_frames, ac.num_plays, frames)
    }

    #[test]
    fn writes_frames_with_delays_and_merges_identical_ones() {
        let dir = std::env::temp_dir().join(format!("frostcap-apng-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.apng");
        let (w, h) = (8, 6);
        let mut a = ApngWriter::create(&path, w, h).unwrap();
        a.push(&solid(w, h, [255, 0, 0, 255]), 0.0).unwrap();
        a.push(&solid(w, h, [255, 0, 0, 255]), 100.0).unwrap(); // identical: merged
        a.push(&solid(w, h, [0, 255, 0, 255]), 200.0).unwrap();
        a.push(&solid(w, h, [0, 0, 255, 255]), 300.0).unwrap();
        a.finish(450.0).unwrap();
        let (n, plays, f) = read(&path);
        assert_eq!(n, 3);
        assert_eq!(plays, 0, "loops forever");
        assert_eq!(f[0], (200, [255, 0, 0, 255]));
        assert_eq!(f[1], (100, [0, 255, 0, 255]));
        assert_eq!(f[2], (150, [0, 0, 255, 255]));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_single_frame_is_still_an_animation() {
        let dir = std::env::temp_dir().join(format!("frostcap-apng1-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("one.apng");
        let mut a = ApngWriter::create(&path, 4, 4).unwrap();
        a.push(&solid(4, 4, [1, 2, 3, 255]), 0.0).unwrap();
        a.finish(500.0).unwrap();
        let (n, _, f) = read(&path);
        assert_eq!((n, f[0].0), (1, 500));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_still_longer_than_one_delay_field_is_split_not_shortened() {
        let dir = std::env::temp_dir().join(format!("frostcap-apngL-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("l.apng");
        let mut a = ApngWriter::create(&path, 4, 4).unwrap();
        a.push(&solid(4, 4, [9, 9, 9, 255]), 0.0).unwrap();
        a.push(&solid(4, 4, [1, 1, 1, 255]), 70_000.0).unwrap();
        a.finish(70_100.0).unwrap();
        let (n, _, f) = read(&path);
        assert_eq!(f.iter().map(|x| x.0).sum::<u32>(), 70_100);
        assert!(n >= 3 && f[0].1 == [9, 9, 9, 255] && f[1].1 == [9, 9, 9, 255]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rounding_does_not_drift_over_a_long_clip() {
        let dir = std::env::temp_dir().join(format!("frostcap-apngD-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("d.apng");
        let mut a = ApngWriter::create(&path, 4, 4).unwrap();
        for i in 0..300u32 {
            let c = (i % 250) as u8;
            a.push(&solid(4, 4, [c, 0, 0, 255]), i as f64 * 1000.0 / 30.0)
                .unwrap();
        }
        a.finish(10_000.0).unwrap();
        let (_, _, f) = read(&path);
        assert_eq!(f.iter().map(|x| x.0).sum::<u32>(), 10_000);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn no_frames_is_an_error() {
        let dir = std::env::temp_dir().join(format!("frostcap-apng0-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = ApngWriter::create(&dir.join("z.apng"), 4, 4).unwrap();
        assert!(a.finish(100.0).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
