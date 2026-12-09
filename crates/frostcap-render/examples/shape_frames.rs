//! Export a project and save frames of the result as PNG, so drawn shapes can be looked at.
//!
//! `cargo run --release -p frostcap-render --example shape_frames -- <project-dir> <out-dir> <ms>...`
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
}

#[cfg(windows)]
fn main() {
    win::run();
}

#[cfg(windows)]
mod win {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;

    use frostcap_project::Project;
    use frostcap_render::{
        Aspect, ExportOptions, ExportPreset, OutputFormat, RenderProject, export_project, mf,
    };

    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
        out.extend((body.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend(body);
        out.extend(&c);
        out.extend(crc32(&c).to_be_bytes());
    }

    /// An uncompressed RGB PNG (stored deflate blocks): big, but needs no dependency.
    fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut raw = Vec::new();
        for y in 0..h as usize {
            raw.push(0);
            for x in 0..w as usize {
                let o = (y * w as usize + x) * 4;
                raw.extend(&rgba[o..o + 3]);
            }
        }
        let mut z = vec![0x78, 0x01];
        let mut chunks = raw.chunks(65_535).peekable();
        while let Some(c) = chunks.next() {
            z.push(u8::from(chunks.peek().is_none()));
            z.extend((c.len() as u16).to_le_bytes());
            z.extend((!(c.len() as u16)).to_le_bytes());
            z.extend(c);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &v in &raw {
            a = (a + u32::from(v)) % 65_521;
            b = (b + a) % 65_521;
        }
        z.extend(((b << 16) | a).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend(w.to_be_bytes());
        ihdr.extend(h.to_be_bytes());
        ihdr.extend([8, 2, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    pub fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.len() < 3 {
            eprintln!("usage: shape_frames <project-dir> <out-dir> <ms>...");
            std::process::exit(2);
        }
        let (dir, out) = (PathBuf::from(&args[0]), PathBuf::from(&args[1]));
        std::fs::create_dir_all(&out).unwrap();
        let _g = mf::MfGuard::new().unwrap();
        let p = Project::load(&dir).expect("load");
        let rp = RenderProject::from_project(&dir, &p).expect("model");
        let mp4 = out.join("frames.mp4");
        let preset = ExportPreset {
            aspect: Aspect::Landscape,
            width: 1280,
            height: 720,
            fps: 30,
            format: OutputFormat::Mp4,
        };
        export_project(
            &rp,
            &preset,
            &mp4,
            &ExportOptions::default(),
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
        .expect("export");
        for t in &args[2..] {
            let ms: f64 = t.parse().expect("ms");
            let (w, h, rgba) = mf::decode_frame_rgba_nv12(Path::new(&mp4), ms).expect("frame");
            let file = out.join(format!("t{t}.png"));
            std::fs::write(&file, png(w, h, &rgba)).unwrap();
            println!("{}", file.display());
        }
    }
}
