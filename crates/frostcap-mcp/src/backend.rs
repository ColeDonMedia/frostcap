//! The real capture and export backend (Windows only).

use crate::server::Backend;
use frostcap_core::recorder::{RecordOptions, RecordingSession, new_project_dir};
use frostcap_core::sources::{CaptureSource, list_sources};
use frostcap_export::{ExportRequest, OutputFormat, OutputPreset, export_with};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

#[derive(Default)]
pub struct Live {
    session: Option<(RecordingSession, Instant)>,
}

impl Backend for Live {
    fn list_sources(&mut self) -> Result<Value, String> {
        let list = list_sources(false).map_err(|e| e.to_string())?;
        serde_json::to_value(list).map_err(|e| e.to_string())
    }

    fn start_recording(&mut self, root: &Path, a: &Value) -> Result<Value, String> {
        if self.session.is_some() {
            return Err("already recording; call stop_recording first".into());
        }
        let source = CaptureSource::from_id(a["source"].as_str().unwrap_or("primary"))
            .map_err(|e| e.to_string())?;
        let mut opts = RecordOptions::new(source);
        if let Some(f) = a["fps"].as_u64() {
            opts.fps = f.clamp(1, 120) as u32;
        }
        opts.mic = a["mic"].as_bool().unwrap_or(false);
        opts.system_audio = a["systemAudio"].as_bool().unwrap_or(false);
        opts.cursor = a["cursor"].as_bool().unwrap_or(false);
        let dir = new_project_dir(root).map_err(|e| e.to_string())?;
        let session = RecordingSession::start(opts, &dir).map_err(|e| e.to_string())?;
        self.session = Some((session, Instant::now()));
        Ok(json!({ "projectDir": dir, "recording": true }))
    }

    fn stop_recording(&mut self) -> Result<Value, String> {
        let (mut session, _) = self.session.take().ok_or("not recording")?;
        let r = session.stop().map_err(|e| e.to_string())?;
        Ok(
            json!({ "projectDir": r.project_dir, "durationMs": r.duration_ms, "frames": r.frames, "warnings": r.warnings }),
        )
    }

    fn recording_status(&mut self) -> Value {
        match &self.session {
            Some((_, t)) => {
                json!({ "recording": true, "elapsedMs": t.elapsed().as_millis() as u64 })
            }
            None => json!({ "recording": false }),
        }
    }

    fn export(&mut self, project_dir: &Path, out: &Path, a: &Value) -> Result<Value, String> {
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut preset = OutputPreset::default();
        if out.extension().is_some_and(|e| e == "gif") {
            preset.format = OutputFormat::Gif;
        }
        if let Some(w) = a["width"].as_u64() {
            preset.width = w.min(7680) as u32 & !1;
        }
        if let Some(h) = a["height"].as_u64() {
            preset.height = h.min(4320) as u32 & !1;
        }
        if let Some(f) = a["fps"].as_u64() {
            preset.fps = f.clamp(1, 120) as u32;
        }
        let cancel = AtomicBool::new(false);
        let r = export_with(
            project_dir,
            &ExportRequest::Output(preset),
            out,
            &cancel,
            |_, _| {},
        )
        .map_err(|e| e.to_string())?;
        Ok(json!({ "outPath": r.out_path, "bytes": r.bytes }))
    }
}
