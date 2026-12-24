//! Person segmentation: MediaPipe's selfie model (landscape) run on the CPU.
//! Finds which webcam pixels are the person, so the background can be replaced
//! without a green screen. Nothing leaves the PC.

use std::sync::OnceLock;

/// Model input width in pixels.
pub const WIDTH: usize = 256;
/// Model input height in pixels.
pub const HEIGHT: usize = 144;

const MODEL: &[u8] = include_bytes!("../models/selfie_landscape.fcseg");

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Conv,
    Depthwise,
    Upconv,
    Relu,
    HardSwish,
    Logistic,
    Mean,
    Mul,
    Add,
    Resize,
}

const KINDS: [Kind; 10] = [
    Kind::Conv,
    Kind::Depthwise,
    Kind::Upconv,
    Kind::Relu,
    Kind::HardSwish,
    Kind::Logistic,
    Kind::Mean,
    Kind::Mul,
    Kind::Add,
    Kind::Resize,
];

/// One step of the network (format written by `scripts/convert-selfie-model.py`).
struct Op {
    kind: Kind,
    stride: usize,
    valid: bool,
    kernel: usize,
    a: usize,
    b: usize,
    shape: [usize; 3],
    weights: Vec<f32>,
}

/// An image-like value: rows, columns, channels.
struct Value {
    h: usize,
    w: usize,
    c: usize,
    data: Vec<f32>,
}

fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((bits >> 10) & 0x1f);
    let frac = f32::from(bits & 0x3ff);
    sign * if exp == 0 {
        frac * 2.0f32.powi(-24)
    } else {
        (1.0 + frac / 1024.0) * 2.0f32.powi(exp - 15)
    }
}

/// Parse the embedded model; it is part of the program, so a bad one is a build bug.
fn parse() -> Vec<Op> {
    let mut at = 4;
    let mut take = |n: usize| {
        at += n;
        &MODEL[at - n..at]
    };
    let u16_of = |b: &[u8]| usize::from(u16::from_le_bytes([b[0], b[1]]));
    let count = u32::from_le_bytes(take(4).try_into().unwrap_or_default());
    (0..count)
        .map(|_| {
            let head = take(4);
            let (kind, stride, valid, kernel) = (
                KINDS[usize::from(head[0])],
                usize::from(head[1]),
                head[2] == 1,
                usize::from(head[3]),
            );
            let n: [usize; 7] = std::array::from_fn(|_| u16_of(take(2)));
            let weights = take((n[5] << 16 | n[6]) * 2)
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| half(u16::from_le_bytes([b[0], b[1]])))
                .collect();
            Op {
                kind,
                stride,
                valid,
                kernel,
                a: n[0],
                b: n[1],
                shape: [n[2], n[3], n[4]],
                weights,
            }
        })
        .collect()
}

/// Leading padding of TensorFlow's SAME rule (the extra row or column goes last).
fn pad_before(op: &Op, input: usize, output: usize) -> usize {
    if op.valid {
        0
    } else {
        ((output - 1) * op.stride + op.kernel).saturating_sub(input) / 2
    }
}

fn convolve(op: &Op, x: &Value, out: &mut Value) {
    let (k, depthwise) = (op.kernel, op.kind == Kind::Depthwise);
    let (top, left) = (pad_before(op, x.h, out.h), pad_before(op, x.w, out.w));
    let bias = &op.weights[op.weights.len() - out.c..];
    for (i, px) in out.data.chunks_exact_mut(out.c).enumerate() {
        let (y, col) = (i / out.w, i % out.w);
        px.copy_from_slice(bias);
        for ky in 0..k {
            let Some(sy) = (y * op.stride + ky).checked_sub(top) else {
                continue;
            };
            if sy >= x.h {
                continue;
            }
            for kx in 0..k {
                let Some(sx) = (col * op.stride + kx).checked_sub(left) else {
                    continue;
                };
                if sx >= x.w {
                    continue;
                }
                let src = &x.data[(sy * x.w + sx) * x.c..][..x.c];
                if depthwise {
                    let w = &op.weights[(ky * k + kx) * x.c..][..x.c];
                    for ((o, s), w) in px.iter_mut().zip(src).zip(w) {
                        *o += s * w;
                    }
                } else {
                    for (oc, o) in px.iter_mut().enumerate() {
                        let w = &op.weights[((oc * k + ky) * k + kx) * x.c..][..x.c];
                        *o += src.iter().zip(w).map(|(s, w)| s * w).sum::<f32>();
                    }
                }
            }
        }
    }
}

/// 2x2 transposed convolution with stride 2: each input pixel paints its own 2x2 block.
fn upconvolve(op: &Op, x: &Value, out: &mut Value) {
    for (i, px) in out.data.iter_mut().enumerate() {
        let (y, col) = (i / out.w, i % out.w);
        let src = &x.data[((y / 2) * x.w + col / 2) * x.c..][..x.c];
        let w = &op.weights[((y % 2) * 2 + col % 2) * x.c..][..x.c];
        *px = op.weights[op.weights.len() - 1] + src.iter().zip(w).map(|(s, w)| s * w).sum::<f32>();
    }
}

/// Bilinear resize with half-pixel centres.
fn resize(x: &Value, out: &mut Value) {
    let axis = |d: usize, from: usize, to: usize| {
        let s = ((d as f32 + 0.5) * from as f32 / to as f32 - 0.5).max(0.0);
        let lo = s as usize;
        (lo, (lo + 1).min(from - 1), s - lo as f32)
    };
    for (i, px) in out.data.chunks_exact_mut(out.c).enumerate() {
        let (y0, y1, fy) = axis(i / out.w, x.h, out.h);
        let (x0, x1, fx) = axis(i % out.w, x.w, out.w);
        for (c, o) in px.iter_mut().enumerate() {
            let at = |y: usize, col: usize| x.data[(y * x.w + col) * x.c + c];
            let upper = at(y0, x0) + (at(y0, x1) - at(y0, x0)) * fx;
            let lower = at(y1, x0) + (at(y1, x1) - at(y1, x0)) * fx;
            *o = upper + (lower - upper) * fy;
        }
    }
}

fn apply(op: &Op, values: &[Value]) -> Value {
    let x = &values[op.a];
    let [h, w, c] = op.shape;
    let mut out = Value {
        h,
        w,
        c,
        data: vec![0.0; h * w * c],
    };
    let map = |out: &mut Value, f: fn(f32) -> f32| {
        for (o, v) in out.data.iter_mut().zip(&x.data) {
            *o = f(*v);
        }
    };
    match op.kind {
        Kind::Conv | Kind::Depthwise => convolve(op, x, &mut out),
        Kind::Upconv => upconvolve(op, x, &mut out),
        Kind::Resize => resize(x, &mut out),
        Kind::Relu => map(&mut out, |v| v.max(0.0)),
        Kind::HardSwish => map(&mut out, |v| v * (v + 3.0).clamp(0.0, 6.0) / 6.0),
        Kind::Logistic => map(&mut out, |v| 1.0 / (1.0 + (-v).exp())),
        Kind::Mean => {
            for (i, v) in x.data.iter().enumerate() {
                out.data[i % c] += v / (x.h * x.w) as f32;
            }
        }
        // The second operand is the same shape or one value per channel.
        Kind::Mul | Kind::Add => {
            let y = &values[op.b].data;
            for (i, o) in out.data.iter_mut().enumerate() {
                *o = if op.kind == Kind::Mul {
                    x.data[i] * y[i % y.len()]
                } else {
                    x.data[i] + y[i % y.len()]
                };
            }
        }
    }
    out
}

/// Person probability (0..=1) per pixel of a tight `WIDTH` x `HEIGHT` RGB picture.
pub fn person_mask(rgb: &[u8]) -> Vec<f32> {
    static OPS: OnceLock<Vec<Op>> = OnceLock::new();
    let mut values = vec![Value {
        h: HEIGHT,
        w: WIDTH,
        c: 3,
        data: rgb.iter().map(|&v| f32::from(v) / 255.0).collect(),
    }];
    for op in OPS.get_or_init(parse) {
        let next = apply(op, &values);
        values.push(next);
    }
    values.pop().map(|v| v.data).unwrap_or_default()
}

/// The model's input from a decoded NV12 camera frame: the whole frame shrunk
/// to `WIDTH x HEIGHT` RGB (averaging up to 4x4 samples per output pixel).
pub fn rgb_from_nv12(
    y: &[u8],
    uv: &[u8],
    pitch: usize,
    w: usize,
    h: usize,
    bt709: bool,
    full: bool,
) -> Vec<u8> {
    const TAPS: usize = 4;
    let (kr, kb) = if bt709 {
        (0.2126, 0.0722)
    } else {
        (0.299, 0.114)
    };
    let kg = 1.0 - kr - kb;
    let (luma0, luma_scale, chroma_scale) = if full {
        (0.0, 1.0, 1.0)
    } else {
        (16.0, 255.0 / 219.0, 255.0 / 224.0)
    };
    let at = |out: usize, tap: usize, n: usize, len: usize| {
        ((out * TAPS + tap) * len / (n * TAPS) + len / (n * TAPS * 2)).min(len - 1)
    };
    let mut rgb = Vec::with_capacity(WIDTH * HEIGHT * 3);
    for oy in 0..HEIGHT {
        for ox in 0..WIDTH {
            let (mut l, mut cb, mut cr) = (0u32, 0u32, 0u32);
            for ty in 0..TAPS {
                let sy = at(oy, ty, HEIGHT, h);
                for tx in 0..TAPS {
                    let sx = at(ox, tx, WIDTH, w);
                    l += u32::from(y[sy * pitch + sx]);
                    let c = sy / 2 * pitch + (sx & !1);
                    cb += u32::from(uv[c]);
                    cr += u32::from(uv[c + 1]);
                }
            }
            let n = (TAPS * TAPS) as f32;
            let l = (l as f32 / n - luma0) * luma_scale;
            let cb = (cb as f32 / n - 128.0) * chroma_scale;
            let cr = (cr as f32 / n - 128.0) * chroma_scale;
            let r = l + 2.0 * (1.0 - kr) * cr;
            let b = l + 2.0 * (1.0 - kb) * cb;
            let g = (l - kr * r - kb * b) / kg;
            rgb.extend([r, g, b].map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
    }
    rgb
}

/// The person mask of a decoded NV12 camera frame, one byte per model pixel
/// (255 = person).
pub fn mask_from_nv12(
    y: &[u8],
    uv: &[u8],
    pitch: usize,
    w: usize,
    h: usize,
    bt709: bool,
    full: bool,
) -> Vec<u8> {
    mask_bytes(&rgb_from_nv12(y, uv, pitch, w, h, bt709, full))
}

/// The person mask of an RGB picture from the editor preview, or `None` unless
/// it is exactly `WIDTH x HEIGHT`.
pub fn mask_from_rgb(rgb: &[u8]) -> Option<Vec<u8>> {
    (rgb.len() == WIDTH * HEIGHT * 3).then(|| mask_bytes(rgb))
}

fn mask_bytes(rgb: &[u8]) -> Vec<u8> {
    person_mask(rgb)
        .iter()
        .map(|&v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_the_wrong_size_is_refused() {
        assert!(mask_from_rgb(&[0; 12]).is_none());
        assert!(mask_from_rgb(&[0; WIDTH * HEIGHT * 3 + 3]).is_none());
        let mask = mask_from_rgb(INPUT).expect("a full picture");
        assert_eq!(mask.len(), WIDTH * HEIGHT);
        assert!(mask.contains(&255) && mask.contains(&0));
    }

    const INPUT: &[u8] = include_bytes!("../tests/fixtures/selfie_input.rgb");
    /// What Google's own runtime (LiteRT) answers for `INPUT`.
    const EXPECTED: &[u8] = include_bytes!("../tests/fixtures/selfie_mask.u8");

    #[test]
    fn a_decoded_camera_frame_becomes_the_model_input() {
        // 640x480 limited-range BT.601 NV12: left half black, right half red.
        let (w, h, pitch) = (640usize, 480usize, 656usize);
        let mut y = vec![16u8; pitch * h];
        let mut uv = vec![128u8; pitch * h / 2];
        for row in 0..h {
            y[row * pitch + w / 2..row * pitch + w].fill(81);
        }
        for row in 0..h / 2 {
            for px in uv[row * pitch + w / 2..row * pitch + w]
                .as_chunks_mut::<2>()
                .0
            {
                px.copy_from_slice(&[90, 240]);
            }
        }
        let rgb = rgb_from_nv12(&y, &uv, pitch, w, h, false, false);
        assert_eq!(rgb.len(), WIDTH * HEIGHT * 3);
        let at = |x: usize| &rgb[(HEIGHT / 2 * WIDTH + x) * 3..][..3];
        assert!(at(20).iter().all(|&c| c < 4), "{:?}", at(20));
        let r = at(230);
        assert!(r[0] > 250 && r[1] < 5 && r[2] < 5, "{r:?}");
    }

    #[test]
    fn matches_litert_on_a_drawn_figure() {
        let mask = person_mask(INPUT);
        assert_eq!(mask.len(), WIDTH * HEIGHT);
        let (mut worst, mut total) = (0.0f32, 0.0f32);
        for (got, want) in mask.iter().zip(EXPECTED) {
            let diff = (got - f32::from(*want) / 255.0).abs();
            worst = worst.max(diff);
            total += diff;
        }
        let mean = total / mask.len() as f32;
        assert!(worst < 0.02 && mean < 0.003, "worst {worst}, mean {mean}");
    }
}
