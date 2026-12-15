//! The real capture and export backend (Windows only).

use crate::server::Backend;
use frostcap_core::input::KeyCapture;
use frostcap_core::recorder::{RecordOptions, RecordingSession, new_project_dir};
use frostcap_core::sources::{CaptureSource, list_sources};
use frostcap_export::{ExportRequest, OutputFormat, OutputPreset, export_with};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const DEFAULT_MAX_SECONDS: u64 = 1800;
const LIMIT_MAX_SECONDS: u64 = 7200;

/// Why a recording should be ended now, if it should: a fatal capture fault (disk full,
/// source gone, encoder failure) or the time limit the client set when it started.
fn stop_reason(elapsed: Duration, max: Duration, fault: Option<String>) -> Option<String> {
    if let Some(f) = fault {
        return Some(format!("stopped automatically: {f}"));
    }
    (elapsed >= max).then(|| {
        format!(
            "stopped automatically: reached the {} s time limit",
            max.as_secs()
        )
    })
}

#[derive(Default)]
pub struct Live {
    session: Option<(RecordingSession, Instant, Duration)>,
    /// Result of an automatic stop, handed to the client's next stop/status call.
    auto_stopped: Option<Value>,
}

/// End the recording if it is past its limit or has hit a fault; keep the result for the client.
fn enforce(session: &mut Option<(RecordingSession, Instant, Duration)>, auto: &mut Option<Value>) {
    let Some((s, started, max)) = session else {
        return;
    };
    let fault = s.health().error.map(|e| e.message);
    let Some(reason) = stop_reason(started.elapsed(), *max, fault) else {
        return;
    };
    let (mut s, _, _) = session.take().expect("checked above");
    let mut done = match Live::finish(&mut s) {
        Ok(v) => v,
        Err(e) => json!({ "error": e }),
    };
    done["reason"] = json!(reason);
    *auto = Some(done);
}

impl Live {
    fn finish(session: &mut RecordingSession) -> Result<Value, String> {
        let dir = session.project_dir().to_path_buf();
        let r = finish_with(&dir, session.stop().map_err(|e| e.to_string()))?;
        Ok(
            json!({ "projectDir": r.project_dir, "durationMs": r.duration_ms, "frames": r.frames, "warnings": r.warnings }),
        )
    }
}

/// Erase key names from the saved project whatever way the recording ended: the recorder
/// writes project.json (with key names) before it reports "no frames", so an error result
/// still leaves them on disk. A scrub that fails on a finished recording is an error, not a warning.
fn finish_with<T>(dir: &Path, stopped: Result<T, String>) -> Result<T, String> {
    let scrubbed = scrub_saved_keys(dir);
    match (stopped, scrubbed) {
        (Ok(v), Ok(())) => Ok(v),
        (Ok(_), Err(e)) => Err(format!(
            "could not remove key names from the saved project: {e}"
        )),
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(s)) if dir.join("project.json").exists() => Err(format!(
            "{e}; also could not remove key names from the saved project: {s}"
        )),
        (Err(e), Err(_)) => Err(e),
    }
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
        opts.keys = key_capture(a);
        let max = a["maxSeconds"]
            .as_u64()
            .unwrap_or(DEFAULT_MAX_SECONDS)
            .clamp(1, LIMIT_MAX_SECONDS);
        let dir = new_project_dir(root).map_err(|e| e.to_string())?;
        let session = match RecordingSession::start(opts, &dir) {
            Ok(s) => s,
            Err(e) => {
                frostcap_core::recorder::remove_session_files(&dir);
                return Err(e.to_string());
            }
        };
        self.auto_stopped = None;
        self.session = Some((session, Instant::now(), Duration::from_secs(max)));
        Ok(json!({ "projectDir": dir, "recording": true, "maxSeconds": max }))
    }

    fn stop_recording(&mut self) -> Result<Value, String> {
        match self.session.take() {
            Some((mut session, _, _)) => Self::finish(&mut session),
            None => self
                .auto_stopped
                .take()
                .ok_or_else(|| "not recording".to_owned()),
        }
    }

    fn recording_status(&mut self) -> Value {
        match (&self.session, &self.auto_stopped) {
            (Some((_, t, max)), _) => json!({
                "recording": true,
                "elapsedMs": t.elapsed().as_millis() as u64,
                "maxSeconds": max.as_secs(),
            }),
            (None, Some(done)) => json!({ "recording": false, "autoStopped": done }),
            (None, None) => json!({ "recording": false }),
        }
    }

    fn tick(&mut self) {
        enforce(&mut self.session, &mut self.auto_stopped);
    }

    fn shutdown(&mut self) {
        if let Some((mut session, _, _)) = self.session.take() {
            let _ = Self::finish(&mut session);
        }
    }

    fn export(&mut self, project_dir: &Path, out: &Path, a: &Value) -> Result<Value, String> {
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut preset = OutputPreset::default();
        let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext.eq_ignore_ascii_case("gif") {
            preset.format = OutputFormat::Gif;
        } else if ext.eq_ignore_ascii_case("apng") {
            preset.format = OutputFormat::Apng;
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
        let mut last_check = Instant::now();
        let r = export_with(
            project_dir,
            &ExportRequest::Output(preset),
            out,
            &cancel,
            // A long export must not hide a recording that is past its limit or low on disk.
            |_, _| {
                if last_check.elapsed() >= Duration::from_secs(1) {
                    enforce(&mut self.session, &mut self.auto_stopped);
                    last_check = Instant::now();
                }
            },
        )
        .map_err(|e| e.to_string())?;
        Ok(json!({ "outPath": r.out_path, "bytes": r.bytes }))
    }
}

/// Keep only when keys were pressed: typing zoom needs the timing, and a saved key name
/// could be part of a password typed during the recording.
fn scrub_keys(keys: &mut [frostcap_project::KeyEvent]) {
    for k in keys {
        k.vk = 0;
        k.label.clear();
        k.modifiers = frostcap_project::Modifiers::default();
    }
}

fn scrub_saved_keys(dir: &Path) -> Result<(), String> {
    let mut p = frostcap_project::Project::load(dir).map_err(|e| e.to_string())?;
    if p.tracks.keys.is_empty() {
        return Ok(());
    }
    scrub_keys(&mut p.tracks.keys);
    p.save(dir).map_err(|e| e.to_string())
}

/// Key-down timing (no text) is what lets auto-zoom follow typing; on unless `typing:false`.
fn key_capture(a: &Value) -> KeyCapture {
    if a["typing"].as_bool().unwrap_or(true) {
        KeyCapture::All
    } else {
        KeyCapture::Off
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: Duration = Duration::from_secs(60);

    #[test]
    fn a_recording_inside_its_limit_with_no_fault_keeps_going() {
        assert_eq!(stop_reason(Duration::from_secs(59), MAX, None), None);
    }

    #[test]
    fn the_time_limit_ends_a_recording() {
        let r = stop_reason(MAX, MAX, None).unwrap();
        assert!(r.contains("60 s time limit"), "{r}");
    }

    #[test]
    fn a_capture_fault_ends_it_at_once_and_is_named() {
        let r = stop_reason(Duration::from_secs(1), MAX, Some("disk is full".into())).unwrap();
        assert!(r.contains("disk is full"), "{r}");
    }

    #[test]
    fn typing_is_followed_by_default_and_can_be_turned_off() {
        use frostcap_core::input::KeyCapture;
        assert_eq!(key_capture(&json!({})), KeyCapture::All);
        assert_eq!(key_capture(&json!({"typing": true})), KeyCapture::All);
        assert_eq!(key_capture(&json!({"typing": false})), KeyCapture::Off);
    }

    #[test]
    fn scrubbed_keys_keep_their_timing_but_not_which_key_was_pressed() {
        use frostcap_project::{KeyEvent, Modifiers};
        let mut keys = vec![
            KeyEvent {
                t_ms: 100,
                vk: 0x50,
                label: "P".into(),
                modifiers: Modifiers::default(),
            },
            KeyEvent {
                t_ms: 250,
                vk: 0x0D,
                label: "Enter".into(),
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            },
        ];
        scrub_keys(&mut keys);
        assert_eq!(keys.iter().map(|k| k.t_ms).collect::<Vec<_>>(), [100, 250]);
        assert!(
            keys.iter()
                .all(|k| k.vk == 0 && k.label.is_empty() && k.modifiers == Modifiers::default())
        );
    }

    fn project_dir_with_typed_keys(tag: &str) -> std::path::PathBuf {
        use frostcap_project::{KeyEvent, Modifiers};
        let dir = std::env::temp_dir().join(format!("frostcap-mcp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/project.sample.json");
        let mut p: frostcap_project::Project =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        p.tracks.keys = vec![KeyEvent {
            t_ms: 100,
            vk: 0x50,
            label: "P".into(),
            modifiers: Modifiers::default(),
        }];
        p.save(&dir).unwrap();
        dir
    }

    #[test]
    fn key_names_are_erased_even_when_the_recording_ends_with_an_error() {
        // The recorder saves project.json (with key names) before it reports "no frames".
        let dir = project_dir_with_typed_keys("noframes");
        let out: Result<(), String> =
            finish_with(&dir, Err("no video frames were captured".into()));
        assert_eq!(out.unwrap_err(), "no video frames were captured");
        let p = frostcap_project::Project::load(&dir).unwrap();
        assert_eq!(p.tracks.keys.len(), 1, "timing is kept");
        assert!(
            p.tracks
                .keys
                .iter()
                .all(|k| k.vk == 0 && k.label.is_empty())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_stop_before_any_project_was_saved_reports_the_stop_error() {
        let dir = std::env::temp_dir().join(format!("frostcap-mcp-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let out: Result<(), String> = finish_with(&dir, Err("capture failed".into()));
        assert_eq!(out.unwrap_err(), "capture failed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_whose_keys_cannot_be_erased_is_an_error_not_a_warning() {
        let dir = project_dir_with_typed_keys("unreadable");
        // Make the saved project unreadable so the scrub cannot rewrite it.
        std::fs::write(dir.join("project.json"), b"{ not json").unwrap();
        let out: Result<(), String> = finish_with(&dir, Ok(()));
        let e = out.unwrap_err();
        assert!(e.contains("key names"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
