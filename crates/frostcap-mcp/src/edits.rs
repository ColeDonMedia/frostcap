//! Pure edit operations on a [`Project`]; the MCP tools load, call one of these, and save.

use frostcap_project::{
    Annotation, AnnotationKind, CaptionCue, Easing, NormPoint, Project, SegmentOrigin, TrimRange,
    ZoomSegment,
};
use serde_json::{Value, json};

fn check_range(p: &Project, start_ms: u64, end_ms: u64) -> Result<(), String> {
    if end_ms <= start_ms {
        return Err(format!(
            "endMs ({end_ms}) must be greater than startMs ({start_ms})"
        ));
    }
    if end_ms > p.duration_ms {
        return Err(format!(
            "endMs ({end_ms}) is past the end of the recording ({} ms)",
            p.duration_ms
        ));
    }
    Ok(())
}

/// Add a caption cue.
pub fn add_caption(p: &mut Project, start_ms: u64, end_ms: u64, text: &str) -> Result<(), String> {
    check_range(p, start_ms, end_ms)?;
    let text = text.trim();
    if text.is_empty() {
        return Err("caption text is empty".into());
    }
    p.edits.captions.push(CaptionCue {
        start_ms,
        end_ms,
        text: text.to_owned(),
    });
    p.edits.captions.sort_by_key(|c| c.start_ms);
    Ok(())
}

/// Cut `[start_ms, end_ms)` out of the output.
pub fn cut(p: &mut Project, start_ms: u64, end_ms: u64) -> Result<(), String> {
    check_range(p, start_ms, end_ms)?;
    p.edits.trims.push(TrimRange { start_ms, end_ms });
    p.edits.trims.sort_by_key(|t| t.start_ms);
    Ok(())
}

/// Add a manual zoom centred on `(x, y)` (normalized 0..1).
pub fn add_zoom(
    p: &mut Project,
    start_ms: u64,
    end_ms: u64,
    x: f64,
    y: f64,
    scale: f64,
) -> Result<(), String> {
    check_range(p, start_ms, end_ms)?;
    if !(x.is_finite() && y.is_finite() && scale.is_finite()) {
        return Err("x, y and scale must be finite numbers".into());
    }
    if p.edits
        .zoom_segments
        .iter()
        .any(|z| start_ms < z.end_ms && z.start_ms < end_ms)
    {
        return Err("overlaps an existing zoom segment".into());
    }
    let scale = scale.clamp(1.0, 8.0);
    let half = 0.5 / scale;
    let center = NormPoint {
        x: x.clamp(half, 1.0 - half),
        y: y.clamp(half, 1.0 - half),
    };
    p.edits.zoom_segments.push(ZoomSegment {
        start_ms,
        end_ms,
        center,
        scale,
        easing: Easing::default(),
        transition_ms: ((end_ms - start_ms) / 3).min(400),
        origin: SegmentOrigin::Manual,
    });
    p.edits.zoom_segments.sort_by_key(|z| z.start_ms);
    Ok(())
}

/// What the client asks for: a shape over the screen between two times. Geometry is
/// 0..1 across the screen content.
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
}

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?, 255])
}

/// Add an arrow, text, box, highlight, spotlight or blur between two times.
pub fn add_annotation(p: &mut Project, a: &AnnotationSpec) -> Result<(), String> {
    check_range(p, a.start_ms, a.end_ms)?;
    let kind = match a.kind.as_str() {
        "arrow" => AnnotationKind::Arrow,
        "text" => AnnotationKind::Text,
        "rect" => AnnotationKind::Rect,
        "ellipse" => AnnotationKind::Ellipse,
        "highlight" => AnnotationKind::Highlight,
        "spotlight" => AnnotationKind::Spotlight,
        "blur" => AnnotationKind::Blur,
        "pixelate" => AnnotationKind::Pixelate,
        other => {
            return Err(format!(
                "unknown shape {other:?} (arrow, text, rect, ellipse, highlight, spotlight, blur, pixelate)"
            ));
        }
    };
    for (name, v) in [
        ("x", a.x),
        ("y", a.y),
        ("w", a.w),
        ("h", a.h),
        ("x2", a.x2),
        ("y2", a.y2),
    ] {
        if !(0.0..=1.0).contains(&v) {
            return Err(format!("{name} must be a number from 0 to 1"));
        }
    }
    let text = a.text.trim();
    if kind == AnnotationKind::Text && text.is_empty() {
        return Err("a text annotation needs text".into());
    }
    let mut ann = Annotation {
        id: format!("mcp-{}", p.edits.annotations.len() + 1),
        kind,
        start_ms: a.start_ms,
        end_ms: a.end_ms,
        x: a.x,
        y: a.y,
        w: a.w,
        h: a.h,
        x2: a.x2,
        y2: a.y2,
        text: text.to_owned(),
        ..Annotation::default()
    };
    if let Some(c) = &a.color {
        ann.color = frostcap_project::Rgba(
            parse_hex(c).ok_or_else(|| "color must look like #RRGGBB".to_owned())?,
        );
    }
    // Keep it only if the project's own rules accept it.
    p.edits.annotations.push(ann);
    if let Err(e) = p.validate() {
        p.edits.annotations.pop();
        return Err(e.to_string());
    }
    Ok(())
}

/// Short description of the project for the client.
pub fn summary(p: &Project) -> Value {
    json!({
        "name": p.name,
        "durationMs": p.duration_ms,
        "canvas": { "width": p.canvas.width, "height": p.canvas.height },
        "fps": p.fps,
        "zoomSegments": p.edits.zoom_segments.len(),
        "cuts": p.edits.trims.len(),
        "captions": p.edits.captions.len(),
        "annotations": p.edits.annotations.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Project {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/project.sample.json");
        let mut p: Project = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        p.duration_ms = 10_000;
        p.edits.captions.clear();
        p.edits.trims.clear();
        p.edits.zoom_segments.clear();
        p
    }

    #[test]
    fn caption_is_added_and_validated() {
        let mut p = sample();
        add_caption(&mut p, 500, 2_000, "Click Log In").unwrap();
        assert_eq!(p.edits.captions.len(), 1);
        assert_eq!(p.edits.captions[0].text, "Click Log In");
        assert!(
            add_caption(&mut p, 2_000, 2_000, "x").is_err(),
            "empty range"
        );
        assert!(add_caption(&mut p, 0, 20_000, "x").is_err(), "past the end");
        assert!(add_caption(&mut p, 0, 100, "  ").is_err(), "blank text");
        p.validate().unwrap();
    }

    #[test]
    fn cut_is_added_and_validated() {
        let mut p = sample();
        cut(&mut p, 1_000, 3_000).unwrap();
        assert_eq!(p.edits.trims.len(), 1);
        assert!(cut(&mut p, 3_000, 1_000).is_err());
        assert!(cut(&mut p, 0, 99_999).is_err());
        p.validate().unwrap();
    }

    #[test]
    fn zoom_is_clamped_manual_and_keeps_segments_sorted() {
        let mut p = sample();
        add_zoom(&mut p, 5_000, 6_000, 0.5, 0.5, 2.0).unwrap();
        add_zoom(&mut p, 1_000, 2_000, 0.0, 1.0, 100.0).unwrap();
        let z = &p.edits.zoom_segments;
        assert_eq!(z.len(), 2);
        assert!(z[0].start_ms < z[1].start_ms);
        assert_eq!(z[0].scale, 8.0, "scale clamped to 8");
        assert!(
            z[0].center.x >= 0.5 / 8.0 - 1e-9,
            "viewport stays inside the canvas"
        );
        assert_eq!(z[0].origin, frostcap_project::SegmentOrigin::Manual);
        assert!(
            add_zoom(&mut p, 1_500, 2_500, 0.5, 0.5, 2.0).is_err(),
            "overlap rejected"
        );
        p.validate().unwrap();
    }

    #[test]
    fn summary_reports_counts() {
        let mut p = sample();
        add_caption(&mut p, 0, 100, "a").unwrap();
        let s = summary(&p);
        assert_eq!(s["captions"], 1);
        assert_eq!(s["durationMs"], 10_000);
    }

    fn spec(kind: &str) -> AnnotationSpec {
        AnnotationSpec {
            kind: kind.into(),
            start_ms: 1_000,
            end_ms: 3_000,
            x: 0.2,
            y: 0.3,
            w: 0.3,
            h: 0.1,
            x2: 0.6,
            y2: 0.5,
            text: String::new(),
            color: None,
        }
    }

    #[test]
    fn every_shape_can_be_added_and_the_project_stays_valid() {
        for k in [
            "arrow",
            "rect",
            "ellipse",
            "highlight",
            "spotlight",
            "blur",
            "pixelate",
        ] {
            let mut p = sample();
            add_annotation(&mut p, &spec(k)).unwrap_or_else(|e| panic!("{k}: {e}"));
            assert_eq!(p.edits.annotations.len(), 1, "{k}");
            p.validate().unwrap_or_else(|e| panic!("{k}: {e}"));
        }
        let mut p = sample();
        let mut s = spec("text");
        s.text = "  Click Search  ".into();
        add_annotation(&mut p, &s).unwrap();
        assert_eq!(p.edits.annotations[0].text, "Click Search");
        p.validate().unwrap();
    }

    #[test]
    fn bad_annotations_are_refused_not_saved() {
        let mut p = sample();
        assert!(
            add_annotation(&mut p, &spec("squiggle")).is_err(),
            "unknown shape"
        );
        assert!(
            add_annotation(&mut p, &spec("text")).is_err(),
            "text needs words"
        );
        let mut s = spec("arrow");
        s.end_ms = 20_000;
        assert!(add_annotation(&mut p, &s).is_err(), "past the end");
        let mut s = spec("rect");
        s.x = 1.5;
        assert!(add_annotation(&mut p, &s).is_err(), "off screen");
        let mut s = spec("rect");
        s.w = f64::NAN;
        assert!(add_annotation(&mut p, &s).is_err(), "not finite");
        let mut s = spec("rect");
        s.color = Some("red".into());
        assert!(
            add_annotation(&mut p, &s).is_err(),
            "colour must be #RRGGBB"
        );
        assert!(p.edits.annotations.is_empty());
    }

    #[test]
    fn a_colour_is_read_as_hex() {
        let mut p = sample();
        let mut s = spec("rect");
        s.color = Some("#FF8800".into());
        add_annotation(&mut p, &s).unwrap();
        assert_eq!(p.edits.annotations[0].color.0, [0xff, 0x88, 0x00, 255]);
    }
}
