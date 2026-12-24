//! Drawing tools: shapes, lines, composites (callout, badge) and animated entrances.
//!
//! Animation is built from ordinary annotations: a motion becomes a short run of
//! back-to-back annotations (each one a step of the move), so the project file, the
//! editor and the exporter need no new concepts and the result stays editable.

use crate::edits::check_range;
use frostcap_project::{Annotation, AnnotationKind as K, Project, Rgba, limits};
use serde::Deserialize;

/// The renderer draws at most this many annotations in one frame.
const MAX_AT_ONCE: usize = 8;
/// Shortest move or period that is still visible.
const MIN_MOTION_MS: u64 = 100;
/// Most annotations one call may add (keeps a blink over an hour from filling the project).
const MAX_NEW: usize = 240;
const DARK: [u8; 4] = [0x0b, 0x12, 0x20, 255];
const SNOW: [u8; 4] = [0xfc, 0xfd, 0xfc, 255];

/// What the client asks for: a shape over the screen between two times. Geometry is
/// 0..1 across the screen content. Every optional field keeps the editor default.
#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AnnotationSpec {
    pub kind: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub x2: f64,
    pub y2: f64,
    pub text: String,
    pub color: Option<String>,
    pub stroke_width: Option<f64>,
    pub fill: Option<bool>,
    pub opacity: Option<f64>,
    pub corner_radius: Option<f64>,
    pub font_size: Option<f64>,
    pub strength: Option<f64>,
    pub dim: Option<f64>,
    pub fade_ms: Option<u64>,
    pub motion: Option<String>,
    pub motion_ms: Option<u64>,
}

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?, 255])
}

fn ranged(name: &str, v: Option<f64>, lo: f64, hi: f64) -> Result<Option<f64>, String> {
    match v {
        Some(x) if !(lo..=hi).contains(&x) => {
            Err(format!("{name} must be a number from {lo} to {hi}"))
        }
        other => Ok(other),
    }
}

fn is_segment(k: K) -> bool {
    matches!(k, K::Arrow | K::Line)
}

/// Out-cubic: fast start, gentle landing.
fn ease(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}

/// Out-back: overshoots 1 a little, then settles.
fn back(t: f64) -> f64 {
    let (c1, c3) = (1.70158, 2.70158);
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Scale a part about its centre by `s`, staying on the screen.
fn scale_about_centre(a: &mut Annotation, s: f64) {
    if is_segment(a.kind) {
        let (cx, cy) = ((a.x + a.x2) / 2.0, (a.y + a.y2) / 2.0);
        a.x = (cx + (a.x - cx) * s).clamp(0.0, 1.0);
        a.y = (cy + (a.y - cy) * s).clamp(0.0, 1.0);
        a.x2 = (cx + (a.x2 - cx) * s).clamp(0.0, 1.0);
        a.y2 = (cy + (a.y2 - cy) * s).clamp(0.0, 1.0);
        return;
    }
    let (cx, cy) = (a.x + a.w / 2.0, a.y + a.h / 2.0);
    let (w, h) = (a.w * s, a.h * s);
    a.x = (cx - w / 2.0).max(0.0);
    a.y = (cy - h / 2.0).max(0.0);
    a.w = w.min(1.0 - a.x);
    a.h = h.min(1.0 - a.y);
    if a.kind == K::Text {
        a.font_size = (a.font_size * s).clamp(8.0, 200.0);
    }
}

/// One part of a motion at progress `p` (0..1); `p >= 1` is the finished part.
fn step_part(full: &Annotation, motion: &str, p: f64) -> Annotation {
    if p >= 1.0 {
        return full.clone();
    }
    let mut a = full.clone();
    match motion {
        "grow" if is_segment(a.kind) => draw_tip(&mut a, p),
        "grow" => scale_about_centre(&mut a, p),
        "draw" if is_segment(a.kind) => draw_tip(&mut a, p),
        "draw" => a.w *= p,
        "slide" => {
            let dy = (1.0 - p) * 0.06;
            if is_segment(a.kind) {
                a.y = (a.y + dy).min(1.0);
                a.y2 = (a.y2 + dy).min(1.0);
            } else {
                a.y = (a.y + dy).min(1.0 - a.h);
            }
            a.opacity *= p;
        }
        "pop" => {
            scale_about_centre(&mut a, back(p));
            a.opacity *= (p * 2.0).min(1.0);
        }
        "fade" => a.opacity *= p,
        _ => {}
    }
    a
}

fn draw_tip(a: &mut Annotation, p: f64) {
    a.x2 = a.x + (a.x2 - a.x) * p;
    a.y2 = a.y + (a.y2 - a.y) * p;
}

/// The full-size parts that make up one requested shape.
fn parts(s: &AnnotationSpec, proto: &Annotation) -> Result<Vec<Annotation>, String> {
    let part = |kind: K, color: Option<[u8; 4]>, fill: Option<bool>| {
        let mut a = proto.clone();
        a.kind = kind;
        a.x = s.x;
        a.y = s.y;
        a.w = s.w;
        a.h = s.h;
        a.x2 = s.x2;
        a.y2 = s.y2;
        if let Some(c) = color {
            a.color = Rgba(c);
        }
        if let Some(f) = fill {
            a.fill = f;
        }
        a
    };
    let text = |a: Annotation| Annotation {
        text: s.text.trim().to_owned(),
        ..a
    };
    let radius = |mut a: Annotation, default: f64| {
        if s.corner_radius.is_none() {
            a.corner_radius = default;
        }
        a
    };
    Ok(match s.kind.as_str() {
        "arrow" => vec![part(K::Arrow, None, None)],
        "line" => vec![part(K::Line, None, None)],
        "text" => vec![text(part(K::Text, None, None))],
        "rect" => vec![part(K::Rect, None, None)],
        "ellipse" => vec![part(K::Ellipse, None, None)],
        "highlight" => vec![part(K::Highlight, None, None)],
        "spotlight" => vec![part(K::Spotlight, None, None)],
        "blur" => vec![part(K::Blur, None, None)],
        "pixelate" => vec![part(K::Pixelate, None, None)],
        "underline" => {
            let mut a = part(K::Line, None, None);
            a.y = (s.y + s.h).min(1.0);
            a.x2 = (s.x + s.w).min(1.0);
            a.y2 = a.y;
            vec![a]
        }
        "callout" => vec![
            radius(part(K::Rect, Some(DARK), Some(true)), 12.0),
            radius(part(K::Rect, None, Some(false)), 12.0),
            text(part(K::Text, Some(SNOW), None)),
        ],
        "badge" => vec![
            part(K::Ellipse, Some(DARK), Some(true)),
            part(K::Ellipse, None, Some(false)),
            text(part(K::Text, Some(SNOW), None)),
        ],
        other => {
            return Err(format!(
                "unknown shape {other:?} (arrow, line, text, rect, ellipse, highlight, spotlight, blur, pixelate, underline, callout, badge, pulse)"
            ));
        }
    })
}

fn at(a: &Annotation, start: u64, end: u64) -> Annotation {
    Annotation {
        start_ms: start,
        end_ms: end,
        ..a.clone()
    }
}

/// A run of rings that grow from the point and fade, one after another.
fn pulse(
    p: &Project,
    s: &AnnotationSpec,
    proto: &Annotation,
    period: u64,
) -> Result<Vec<Annotation>, String> {
    let aspect = f64::from(p.canvas.width) / f64::from(p.canvas.height);
    let h = s.w * aspect;
    if s.x - s.w / 2.0 < 0.0 || s.x + s.w / 2.0 > 1.0 || s.y - h / 2.0 < 0.0 || s.y + h / 2.0 > 1.0
    {
        return Err(
            "a pulse of that size would leave the screen: move x, y inward or reduce w".into(),
        );
    }
    const STEPS: u64 = 6;
    let mut out = Vec::new();
    let rings = (s.end_ms - s.start_ms) / period;
    for r in 0..rings {
        let t0 = s.start_ms + r * period;
        for i in 0..STEPS {
            let q = (i as f64 + 1.0) / (STEPS as f64 + 1.0);
            let w = s.w * (0.3 + 0.7 * ease(q));
            let (a0, a1) = (t0 + period * i / STEPS, t0 + period * (i + 1) / STEPS);
            let mut a = at(proto, a0, a1);
            a.kind = K::Ellipse;
            a.fill = false;
            a.w = w;
            a.h = w * aspect;
            a.x = s.x - w / 2.0;
            a.y = s.y - a.h / 2.0;
            a.opacity = proto.opacity * (1.0 - q);
            out.push(a);
        }
    }
    Ok(out)
}

/// Add a shape, a composite (callout, badge, underline) or an animated entrance between
/// two times. Everything is added or nothing is.
pub fn add_annotation(p: &mut Project, s: &AnnotationSpec) -> Result<(), String> {
    check_range(p, s.start_ms, s.end_ms)?;
    for (name, v) in [
        ("x", s.x),
        ("y", s.y),
        ("w", s.w),
        ("h", s.h),
        ("x2", s.x2),
        ("y2", s.y2),
    ] {
        if !(0.0..=1.0).contains(&v) {
            return Err(format!("{name} must be a number from 0 to 1"));
        }
    }
    let stroke = ranged("strokeWidth", s.stroke_width, 1.0, 40.0)?;
    let font = ranged("fontSize", s.font_size, 8.0, 200.0)?;
    let opacity = ranged("opacity", s.opacity, 0.0, 1.0)?;
    let strength = ranged("strength", s.strength, 0.0, 1.0)?;
    let dim = ranged("dim", s.dim, 0.0, 1.0)?;
    let radius = ranged("cornerRadius", s.corner_radius, 0.0, 200.0)?;
    if s.fade_ms.is_some_and(|f| f > 2_000) {
        return Err("fadeMs must be a number from 0 to 2000".into());
    }
    let motion = s.motion.as_deref();
    if let Some(m) = motion
        && !["grow", "draw", "slide", "pop", "fade", "blink"].contains(&m)
    {
        return Err(format!(
            "unknown motion {m:?} (grow, draw, slide, pop, fade, blink)"
        ));
    }
    if motion.is_some() && s.fade_ms.is_some() {
        return Err("fadeMs and motion both ramp opacity: use one of them".into());
    }
    let duration = s.end_ms - s.start_ms;
    let motion_ms = s.motion_ms.unwrap_or(if s.kind == "pulse" {
        800
    } else {
        600.min(duration / 2)
    });
    if (motion.is_some() || s.kind == "pulse") && !(MIN_MOTION_MS..=duration).contains(&motion_ms) {
        return Err(format!(
            "motionMs must be from {MIN_MOTION_MS} to the shape's length ({duration} ms)"
        ));
    }

    if s.text.chars().count() > limits::MAX_ANNOTATION_TEXT {
        return Err(format!(
            "text may be at most {} characters",
            limits::MAX_ANNOTATION_TEXT
        ));
    }
    // Count before building: a long blink or pulse must not allocate what it will then refuse.
    let planned = if s.kind == "pulse" {
        (duration / motion_ms.max(1)).saturating_mul(6)
    } else if motion == Some("blink") {
        duration.div_ceil(motion_ms.max(1)).saturating_mul(
            if matches!(s.kind.as_str(), "callout" | "badge") {
                3
            } else {
                2
            },
        )
    } else {
        0
    };
    if planned > MAX_NEW as u64 {
        return Err(format!(
            "that would add about {planned} annotations; one call may add at most {MAX_NEW} (use a longer motionMs)"
        ));
    }

    let mut proto = Annotation::default();
    if let Some(c) = &s.color {
        proto.color = Rgba(parse_hex(c).ok_or_else(|| "color must look like #RRGGBB".to_owned())?);
    }
    proto.start_ms = s.start_ms;
    proto.end_ms = s.end_ms;
    proto.stroke_width = stroke.unwrap_or(proto.stroke_width);
    proto.font_size = font.unwrap_or(proto.font_size);
    proto.opacity = opacity.unwrap_or(proto.opacity);
    proto.strength = strength.unwrap_or(proto.strength);
    proto.dim = dim.unwrap_or(proto.dim);
    proto.corner_radius = radius.unwrap_or(proto.corner_radius);
    proto.fill = s.fill.unwrap_or(proto.fill);
    proto.fade_ms = if motion.is_some() {
        0
    } else {
        s.fade_ms.unwrap_or(proto.fade_ms)
    };

    let mut list = if s.kind == "pulse" {
        if s.w <= 0.0 {
            return Err("a pulse needs w (its largest ring's width)".into());
        }
        if motion.is_some() {
            return Err("a pulse animates itself: use motionMs for the ring period".into());
        }
        proto.fade_ms = 0;
        pulse(p, s, &proto, motion_ms)?
    } else {
        let full = parts(s, &proto)?;
        let needs_text = matches!(s.kind.as_str(), "text" | "callout" | "badge");
        if needs_text && s.text.trim().is_empty() {
            return Err(format!("a {} needs text", s.kind));
        }
        let segment = full.iter().all(|a| is_segment(a.kind));
        if segment && s.kind != "underline" && (s.x, s.y) == (s.x2, s.y2) {
            return Err("a line or arrow needs two different ends (x, y and x2, y2)".into());
        }
        if !segment && (s.w <= 0.0 || (s.h <= 0.0 && s.kind != "underline")) {
            return Err(format!("a {} needs a size: w and h above 0", s.kind));
        }
        if motion == Some("draw")
            && !full.iter().all(|a| {
                is_segment(a.kind) || matches!(a.kind, K::Rect | K::Ellipse | K::Highlight)
            })
        {
            return Err("draw works on lines, arrows, boxes, ellipses and highlights; use grow or fade for the rest".into());
        }
        match motion {
            None => full.iter().map(|a| at(a, s.start_ms, s.end_ms)).collect(),
            Some("blink") => {
                let mut out = Vec::new();
                for c in 0..duration.div_ceil(motion_ms) {
                    let on = s.start_ms + c * motion_ms;
                    let off = (on + motion_ms / 2).min(s.end_ms);
                    out.extend(full.iter().map(|a| at(a, on, off)));
                }
                out
            }
            Some(m) => {
                let n = (motion_ms / 50).clamp(3, 24);
                let hold = s.start_ms + motion_ms < s.end_ms;
                let mut out = Vec::new();
                for i in 0..n {
                    let (a0, a1) = (
                        s.start_ms + motion_ms * i / n,
                        s.start_ms + motion_ms * (i + 1) / n,
                    );
                    let prog = if !hold && i + 1 == n {
                        1.0
                    } else {
                        ease((i as f64 + 1.0) / (n as f64 + 1.0))
                    };
                    out.extend(full.iter().map(|a| at(&step_part(a, m, prog), a0, a1)));
                }
                if hold {
                    out.extend(full.iter().map(|a| at(a, s.start_ms + motion_ms, s.end_ms)));
                }
                out
            }
        }
    };

    if list.len() > MAX_NEW {
        return Err(format!(
            "that would add {} annotations; one call may add at most {MAX_NEW} (use a longer motionMs)",
            list.len()
        ));
    }
    if p.edits.annotations.len() + list.len() > limits::MAX_ANNOTATIONS {
        return Err(format!(
            "that would pass the project's {} annotation limit",
            limits::MAX_ANNOTATIONS
        ));
    }
    let next = p
        .edits
        .annotations
        .iter()
        .filter_map(|a| a.id.strip_prefix("mcp-")?.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    for (i, a) in list.iter_mut().enumerate() {
        a.id = format!("mcp-{}", next + i as u64);
    }
    let before = p.edits.annotations.len();
    p.edits.annotations.extend(list);
    let (old, new) = p.edits.annotations.split_at(before);
    let crowded = old.iter().chain(new).map(|a| a.start_ms).any(|t| {
        new.iter().any(|n| n.start_ms <= t && t < n.end_ms)
            && p.edits
                .annotations
                .iter()
                .filter(|a| a.start_ms <= t && t < a.end_ms)
                .count()
                > MAX_AT_ONCE
    });
    let verdict = if crowded {
        Err(format!(
            "more than {MAX_AT_ONCE} shapes would be on screen at once (the renderer draws {MAX_AT_ONCE}): stagger the times or use fewer shapes"
        ))
    } else {
        p.validate().map_err(|e| e.to_string())
    };
    if verdict.is_err() {
        p.edits.annotations.truncate(before);
    }
    verdict
}

#[cfg(test)]
mod tests {
    use super::*;
    use frostcap_project::{Annotation, AnnotationKind as K, Project};

    fn sample() -> Project {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/project.sample.json");
        let mut p: Project = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        p.duration_ms = 10_000;
        p.edits.annotations.clear();
        p
    }

    fn spec(kind: &str) -> AnnotationSpec {
        AnnotationSpec {
            kind: kind.into(),
            start_ms: 1_000,
            end_ms: 4_000,
            x: 0.2,
            y: 0.3,
            w: 0.3,
            h: 0.1,
            x2: 0.6,
            y2: 0.5,
            ..AnnotationSpec::default()
        }
    }

    fn with_motion(kind: &str, motion: &str) -> AnnotationSpec {
        let mut s = spec(kind);
        s.motion = Some(motion.into());
        s.motion_ms = Some(600);
        if kind == "text" || kind == "callout" || kind == "badge" {
            s.text = "Click here".into();
        }
        s
    }

    /// Everything a run of steps must satisfy: back to back, nothing overlapping,
    /// first starts and last ends exactly where the request said.
    fn assert_contiguous(list: &[Annotation], start: u64, end: u64) {
        assert!(list.len() >= 3, "a move needs several steps");
        assert_eq!(list[0].start_ms, start);
        assert_eq!(list.last().unwrap().end_ms, end);
        for w in list.windows(2) {
            assert_eq!(w[0].end_ms, w[1].start_ms, "steps abut");
            assert!(w[0].end_ms > w[0].start_ms, "every step lasts");
        }
    }

    #[test]
    fn styles_are_applied_and_range_checked() {
        let mut p = sample();
        let mut s = spec("rect");
        s.stroke_width = Some(12.0);
        s.fill = Some(true);
        s.opacity = Some(0.5);
        s.corner_radius = Some(30.0);
        s.fade_ms = Some(300);
        add_annotation(&mut p, &s).unwrap();
        let a = &p.edits.annotations[0];
        assert_eq!(
            (
                a.stroke_width,
                a.fill,
                a.opacity,
                a.corner_radius,
                a.fade_ms
            ),
            (12.0, true, 0.5, 30.0, 300)
        );
        let mut t = spec("text");
        t.text = "Hi".into();
        t.font_size = Some(96.0);
        add_annotation(&mut p, &t).unwrap();
        assert_eq!(p.edits.annotations[1].font_size, 96.0);
        let mut b = spec("blur");
        b.strength = Some(0.9);
        add_annotation(&mut p, &b).unwrap();
        let mut d = spec("spotlight");
        d.dim = Some(0.8);
        add_annotation(&mut p, &d).unwrap();
        assert_eq!(p.edits.annotations[3].dim, 0.8);

        for (name, bad) in [
            ("strokeWidth", {
                let mut s = spec("rect");
                s.stroke_width = Some(41.0);
                s
            }),
            ("fontSize", {
                let mut s = spec("text");
                s.text = "x".into();
                s.font_size = Some(7.0);
                s
            }),
            ("opacity", {
                let mut s = spec("rect");
                s.opacity = Some(1.5);
                s
            }),
            ("strength", {
                let mut s = spec("blur");
                s.strength = Some(-0.1);
                s
            }),
            ("dim", {
                let mut s = spec("spotlight");
                s.dim = Some(f64::NAN);
                s
            }),
            ("cornerRadius", {
                let mut s = spec("rect");
                s.corner_radius = Some(201.0);
                s
            }),
            ("fadeMs", {
                let mut s = spec("rect");
                s.fade_ms = Some(2_001);
                s
            }),
        ] {
            let before = p.edits.annotations.len();
            let e = add_annotation(&mut p, &bad).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
            assert_eq!(p.edits.annotations.len(), before, "{name} saved nothing");
        }
    }

    #[test]
    fn ids_stay_unique_after_one_is_removed() {
        let mut p = sample();
        for _ in 0..3 {
            add_annotation(&mut p, &spec("rect")).unwrap();
        }
        p.edits.annotations.remove(0);
        add_annotation(&mut p, &spec("rect")).unwrap();
        let mut ids: Vec<_> = p.edits.annotations.iter().map(|a| a.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn an_underline_is_a_line_under_the_box() {
        let mut p = sample();
        add_annotation(&mut p, &spec("underline")).unwrap();
        let a = &p.edits.annotations[0];
        assert_eq!(a.kind, K::Line);
        assert!(a.y >= 0.3 && (a.y - a.y2).abs() < 1e-9, "level, under y");
    }

    #[test]
    fn a_line_is_a_line_with_both_ends_and_a_degenerate_one_is_refused() {
        let mut p = sample();
        add_annotation(&mut p, &spec("line")).unwrap();
        let a = &p.edits.annotations[0];
        assert_eq!(a.kind, K::Line);
        assert_eq!((a.x, a.y, a.x2, a.y2), (0.2, 0.3, 0.6, 0.5));
        let mut s = spec("line");
        s.x2 = s.x;
        s.y2 = s.y;
        assert!(add_annotation(&mut p, &s).is_err());
        let mut s = spec("rect");
        s.w = 0.0;
        assert!(add_annotation(&mut p, &s).is_err(), "a box needs a size");
        assert_eq!(p.edits.annotations.len(), 1);
    }

    #[test]
    fn a_callout_is_panel_outline_and_text_in_that_order() {
        let mut p = sample();
        assert!(
            add_annotation(&mut p, &spec("callout")).is_err(),
            "needs text"
        );
        let mut s = spec("callout");
        s.text = "Step one".into();
        add_annotation(&mut p, &s).unwrap();
        let k: Vec<_> = p.edits.annotations.iter().map(|a| a.kind).collect();
        assert_eq!(k, [K::Rect, K::Rect, K::Text]);
        assert!(p.edits.annotations[0].fill && !p.edits.annotations[1].fill);
        assert!(
            p.edits
                .annotations
                .iter()
                .all(|a| (a.start_ms, a.end_ms) == (1_000, 4_000))
        );
        p.validate().unwrap();
    }

    #[test]
    fn a_badge_is_a_disc_ring_and_number() {
        let mut p = sample();
        let mut s = spec("badge");
        s.text = "1".into();
        s.w = 0.06;
        s.h = 0.1;
        add_annotation(&mut p, &s).unwrap();
        let k: Vec<_> = p.edits.annotations.iter().map(|a| a.kind).collect();
        assert_eq!(k, [K::Ellipse, K::Ellipse, K::Text]);
        p.validate().unwrap();
    }

    #[test]
    fn grow_steps_get_bigger_and_end_at_the_full_size() {
        let mut p = sample();
        add_annotation(&mut p, &with_motion("rect", "grow")).unwrap();
        let l = &p.edits.annotations;
        assert_contiguous(l, 1_000, 4_000);
        assert!(
            l.windows(2).all(|w| w[0].w < w[1].w + 1e-12),
            "widths never shrink"
        );
        assert!(l[0].w < l.last().unwrap().w * 0.5, "starts small");
        let last = l.last().unwrap();
        assert_eq!((last.x, last.y, last.w, last.h), (0.2, 0.3, 0.3, 0.1));
        // Grows from its centre by default: the centre never moves.
        for a in l {
            assert!((a.x + a.w / 2.0 - 0.35).abs() < 1e-9, "centre x stays");
        }
        p.validate().unwrap();
    }

    #[test]
    fn a_line_draws_itself_from_its_start() {
        let mut p = sample();
        add_annotation(&mut p, &with_motion("line", "draw")).unwrap();
        let l = &p.edits.annotations;
        assert_contiguous(l, 1_000, 4_000);
        for a in l {
            assert_eq!((a.x, a.y), (0.2, 0.3), "the start stays put");
        }
        assert!(l.windows(2).all(|w| w[0].x2 <= w[1].x2 + 1e-12));
        let last = l.last().unwrap();
        assert_eq!((last.x2, last.y2), (0.6, 0.5));
        assert!(l[0].x2 < 0.4, "the tip starts near the start");
    }

    #[test]
    fn slide_rises_into_place_while_fading_in() {
        let mut p = sample();
        add_annotation(&mut p, &with_motion("callout", "slide")).unwrap();
        // Group of three per step: look at the text of each step.
        let texts: Vec<_> = p
            .edits
            .annotations
            .iter()
            .filter(|a| a.kind == K::Text)
            .collect();
        assert!(texts.len() >= 3);
        assert!(
            texts.windows(2).all(|w| w[0].y >= w[1].y - 1e-12),
            "moving up"
        );
        assert!(
            texts
                .windows(2)
                .all(|w| w[0].opacity <= w[1].opacity + 1e-12),
            "fading in"
        );
        let last = texts.last().unwrap();
        assert_eq!((last.y, last.opacity), (0.3, 1.0));
        assert_eq!(last.end_ms, 4_000);
        assert!(texts[0].opacity < 1.0 && texts[0].y > 0.3);
        p.validate().unwrap();
    }

    #[test]
    fn pop_overshoots_a_little_then_settles_and_text_grows_with_it() {
        let mut p = sample();
        add_annotation(&mut p, &with_motion("text", "pop")).unwrap();
        let l = &p.edits.annotations;
        assert_contiguous(l, 1_000, 4_000);
        assert!(l[0].font_size < l.last().unwrap().font_size);
        assert_eq!(l.last().unwrap().font_size, 40.0);
        assert!(l.iter().all(|a| a.font_size >= 8.0 && a.font_size <= 200.0));
        p.validate().unwrap();
    }

    #[test]
    fn fade_ramps_opacity_and_blink_leaves_gaps() {
        let mut p = sample();
        add_annotation(&mut p, &with_motion("rect", "fade")).unwrap();
        let l = &p.edits.annotations;
        assert_contiguous(l, 1_000, 4_000);
        assert!(l.windows(2).all(|w| w[0].opacity <= w[1].opacity + 1e-12));
        assert_eq!(l.last().unwrap().opacity, 1.0);

        let mut p = sample();
        let mut s = with_motion("rect", "blink");
        s.motion_ms = Some(500);
        add_annotation(&mut p, &s).unwrap();
        let l = &p.edits.annotations;
        assert!(l.len() >= 3);
        for w in l.windows(2) {
            assert!(w[1].start_ms > w[0].end_ms, "an off period between");
        }
        assert!(l.last().unwrap().end_ms <= 4_000);
    }

    #[test]
    fn a_pulse_sends_out_fading_rings_that_stay_on_screen() {
        let mut p = sample();
        let mut s = spec("pulse");
        s.x = 0.5;
        s.y = 0.5;
        s.w = 0.08;
        s.motion_ms = Some(800);
        add_annotation(&mut p, &s).unwrap();
        let l = &p.edits.annotations;
        assert!(l.iter().all(|a| a.kind == K::Ellipse && !a.fill));
        assert!(l.len() >= 6, "several steps over several rings");
        assert!(
            l.iter()
                .all(|a| a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= 1.0 && a.y + a.h <= 1.0)
        );
        assert!(l.last().unwrap().end_ms <= 4_000);
        // The first ring: opacity falls and the ring grows.
        let ring: Vec<_> = l.iter().take_while(|a| a.start_ms < 1_800).collect();
        assert!(
            ring.windows(2)
                .all(|w| w[0].opacity >= w[1].opacity - 1e-12)
        );
        assert!(ring.windows(2).all(|w| w[0].w <= w[1].w + 1e-12));
        // Circles stay round: height follows width by the screen's aspect ratio.
        let aspect = f64::from(p.canvas.width) / f64::from(p.canvas.height);
        for a in l.iter().filter(|a| a.y > 0.01 && a.y + a.h < 0.99) {
            assert!((a.h - a.w * aspect).abs() < 1e-9);
        }
        p.validate().unwrap();
    }

    #[test]
    fn bad_motion_requests_are_refused_and_nothing_is_saved() {
        let mut p = sample();
        for (why, s) in [
            ("unknown motion", with_motion("rect", "typewriter")),
            ("fade with motion", {
                let mut s = with_motion("rect", "grow");
                s.fade_ms = Some(200);
                s
            }),
            ("motion longer than the shape", {
                let mut s = with_motion("rect", "grow");
                s.motion_ms = Some(9_000);
                s
            }),
            ("motion too short to see", {
                let mut s = with_motion("rect", "grow");
                s.motion_ms = Some(10);
                s
            }),
            ("a flood of blinks", {
                let mut s = with_motion("rect", "blink");
                s.start_ms = 0;
                s.end_ms = 10_000;
                s.motion_ms = Some(60);
                s
            }),
        ] {
            assert!(add_annotation(&mut p, &s).is_err(), "{why}");
        }
        assert!(p.edits.annotations.is_empty());
    }

    #[test]
    fn no_more_than_eight_shapes_may_show_at_once() {
        let mut p = sample();
        let mut s = spec("callout");
        s.text = "a".into();
        add_annotation(&mut p, &s).unwrap();
        add_annotation(&mut p, &s).unwrap();
        let e = add_annotation(&mut p, &s).unwrap_err();
        assert!(e.contains("at once"), "{e}");
        assert_eq!(
            p.edits.annotations.len(),
            6,
            "the refused call saved nothing"
        );
        // Back to back is fine: the first one is gone when the next appears.
        let mut later = s.clone();
        later.start_ms = 4_000;
        later.end_ms = 6_000;
        add_annotation(&mut p, &later).unwrap();
    }

    #[test]
    fn oversized_text_is_refused_before_anything_is_built() {
        let mut p = sample();
        let mut s = with_motion("text", "blink");
        s.motion_ms = Some(MIN_MOTION_MS);
        s.text = "x".repeat(limits::MAX_ANNOTATION_TEXT + 1);
        let e = add_annotation(&mut p, &s).unwrap_err();
        assert!(e.contains("text"), "{e}");
    }

    #[test]
    fn a_blink_that_would_make_too_many_parts_is_refused_up_front() {
        let mut p = sample();
        p.duration_ms = 7_200_000;
        let mut s = with_motion("callout", "blink");
        s.start_ms = 0;
        s.end_ms = 7_200_000;
        s.motion_ms = Some(MIN_MOTION_MS);
        let e = add_annotation(&mut p, &s).unwrap_err();
        assert!(e.contains("one call may add at most"), "{e}");
    }

    #[test]
    fn a_pulse_that_would_make_too_many_rings_is_refused_up_front() {
        let mut p = sample();
        p.duration_ms = 7_200_000;
        let mut s = spec("pulse");
        s.start_ms = 0;
        s.end_ms = 7_200_000;
        s.motion_ms = Some(MIN_MOTION_MS);
        let e = add_annotation(&mut p, &s).unwrap_err();
        assert!(e.contains("one call may add at most"), "{e}");
    }
}
