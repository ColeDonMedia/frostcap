//! MCP (JSON-RPC 2.0, newline-delimited over stdio) request handling.
//! Hardware work goes through [`Backend`] so everything else is unit-testable.

use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};

use crate::edits;
use frostcap_project::Project;

/// Capture and export side effects (real implementation in `backend.rs`).
pub trait Backend {
    fn list_sources(&mut self) -> Result<Value, String>;
    fn start_recording(&mut self, root: &Path, args: &Value) -> Result<Value, String>;
    fn stop_recording(&mut self) -> Result<Value, String>;
    fn recording_status(&mut self) -> Value;
    fn export(&mut self, project_dir: &Path, out: &Path, args: &Value) -> Result<Value, String>;
}

pub struct Server<B: Backend> {
    pub backend: B,
    pub root: PathBuf,
}

impl<B: Backend> Server<B> {
    pub fn new(backend: B, root: PathBuf) -> Self {
        Self { backend, root }
    }

    /// Handle one input line; `None` for notifications (no reply).
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let req: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => return Some(error(Value::Null, -32700, "parse error")),
        };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let id = id?; // no id: a notification, no reply
        let reply = match method {
            "initialize" => Ok(json!({
                "protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "frostcap-mcp", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Frostcap screen recorder and editor. Record with start_recording, drive the target app with your own tools, then stop_recording, edit (auto_zoom, add_caption, cut, add_zoom) and export. Files stay under the Frostcap folder."
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_defs() })),
            "tools/call" => Ok(self.call_tool(&req["params"])),
            _ => Err((-32601, "method not found")),
        };
        Some(match reply {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string(),
            Err((code, msg)) => error(id, code, msg),
        })
    }

    fn call_tool(&mut self, params: &Value) -> Value {
        let name = params["name"].as_str().unwrap_or("");
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        match self.run_tool(name, &args) {
            Ok(v) => {
                json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }] })
            }
            Err(e) => json!({ "isError": true, "content": [{ "type": "text", "text": e }] }),
        }
    }

    fn project_dir(&self, args: &Value) -> Result<PathBuf, String> {
        let raw = args["projectDir"]
            .as_str()
            .ok_or("projectDir is required")?;
        let dir = inside_root(&self.root, raw)?;
        if dir.extension().is_none_or(|e| e != "frostcap") {
            return Err("projectDir must be a .frostcap folder".into());
        }
        Ok(dir)
    }

    fn edit(
        &mut self,
        args: &Value,
        f: impl FnOnce(&mut Project) -> Result<(), String>,
    ) -> Result<Value, String> {
        let dir = self.project_dir(args)?;
        let mut p = Project::load(&dir).map_err(|e| e.to_string())?;
        f(&mut p)?;
        p.save(&dir).map_err(|e| e.to_string())?;
        Ok(edits::summary(&p))
    }

    fn run_tool(&mut self, name: &str, a: &Value) -> Result<Value, String> {
        let num = |k: &str| {
            a[k].as_u64()
                .ok_or_else(|| format!("{k} (milliseconds, integer) is required"))
        };
        let flt = |k: &str, d: f64| a[k].as_f64().unwrap_or(d);
        match name {
            "list_sources" => self.backend.list_sources(),
            "start_recording" => self.backend.start_recording(&self.root.clone(), a),
            "stop_recording" => self.backend.stop_recording(),
            "recording_status" => Ok(self.backend.recording_status()),
            "get_project" => {
                let dir = self.project_dir(a)?;
                Ok(edits::summary(
                    &Project::load(&dir).map_err(|e| e.to_string())?,
                ))
            }
            "auto_zoom" => {
                let preset = match a["preset"].as_str().unwrap_or("balanced") {
                    "gentle" => frostcap_core::autozoom::ZoomPreset::Gentle,
                    "balanced" => frostcap_core::autozoom::ZoomPreset::Balanced,
                    "snappy" => frostcap_core::autozoom::ZoomPreset::Snappy,
                    other => {
                        return Err(format!(
                            "unknown preset {other:?} (gentle, balanced, snappy)"
                        ));
                    }
                };
                self.edit(a, |p| {
                    p.edits.zoom_segments =
                        frostcap_core::autozoom::generate_for_project(p, preset);
                    Ok(())
                })
            }
            "add_caption" => {
                let (s, e) = (num("startMs")?, num("endMs")?);
                let text = a["text"].as_str().ok_or("text is required")?.to_owned();
                self.edit(a, |p| edits::add_caption(p, s, e, &text))
            }
            "cut" => {
                let (s, e) = (num("startMs")?, num("endMs")?);
                self.edit(a, |p| edits::cut(p, s, e))
            }
            "add_zoom" => {
                let (s, e) = (num("startMs")?, num("endMs")?);
                let (x, y, sc) = (flt("x", 0.5), flt("y", 0.5), flt("scale", 2.0));
                self.edit(a, |p| edits::add_zoom(p, s, e, x, y, sc))
            }
            "export" => {
                let dir = self.project_dir(a)?;
                let stem = dir.file_stem().and_then(|s| s.to_str()).unwrap_or("export");
                let ext = a["format"].as_str().unwrap_or("mp4");
                if ext != "mp4" && ext != "gif" {
                    return Err("format must be mp4 or gif".into());
                }
                let out = match a["out"].as_str() {
                    Some(o) => inside_root(&self.root, o)?,
                    None => self.root.join("Exports").join(format!("{stem}.{ext}")),
                };
                if out.extension().is_none_or(|e| e != "mp4" && e != "gif") {
                    return Err("out must end in .mp4 or .gif".into());
                }
                self.backend.export(&dir, &out, a)
            }
            other => Err(format!("unknown tool {other:?}")),
        }
    }
}

fn error(id: Value, code: i32, msg: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }).to_string()
}

/// Keep a client-supplied path inside `root`: no `..`, no other drive.
pub fn inside_root(root: &Path, p: &str) -> Result<PathBuf, String> {
    let path = Path::new(p);
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("paths may not contain ..".into());
    }
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    if !full.starts_with(root) {
        return Err(format!("path must be inside {}", root.display()));
    }
    Ok(full)
}

fn tool_defs() -> Value {
    let obj = |props: Value, req: &[&str]| json!({ "type": "object", "properties": props, "required": req });
    let dir = json!({ "type": "string", "description": "Project folder name or path (a .frostcap folder under the Frostcap folder)" });
    json!([
        { "name": "list_sources", "description": "List displays and windows that can be recorded (ids like primary, display:..., window:...).", "inputSchema": obj(json!({}), &[]) },
        { "name": "start_recording", "description": "Start recording. Returns the project folder. Only one recording at a time.", "inputSchema": obj(json!({
            "source": { "type": "string", "description": "Source id from list_sources (default primary)" },
            "fps": { "type": "integer", "description": "Frames per second (default 60)" },
            "mic": { "type": "boolean" }, "systemAudio": { "type": "boolean" }, "cursor": { "type": "boolean", "description": "Bake the cursor into the video" }
        }), &[]) },
        { "name": "stop_recording", "description": "Stop the current recording and return the project folder, duration and warnings.", "inputSchema": obj(json!({}), &[]) },
        { "name": "recording_status", "description": "Whether a recording is running and for how long.", "inputSchema": obj(json!({}), &[]) },
        { "name": "get_project", "description": "Summary of a recorded project (duration, canvas, edit counts).", "inputSchema": obj(json!({ "projectDir": dir }), &["projectDir"]) },
        { "name": "auto_zoom", "description": "Replace zoom segments with automatic zooms that follow clicks and typing.", "inputSchema": obj(json!({ "projectDir": dir, "preset": { "type": "string", "enum": ["gentle", "balanced", "snappy"] } }), &["projectDir"]) },
        { "name": "add_caption", "description": "Add an on-screen caption between two times.", "inputSchema": obj(json!({ "projectDir": dir, "startMs": { "type": "integer" }, "endMs": { "type": "integer" }, "text": { "type": "string" } }), &["projectDir", "startMs", "endMs", "text"]) },
        { "name": "cut", "description": "Remove a time range from the output.", "inputSchema": obj(json!({ "projectDir": dir, "startMs": { "type": "integer" }, "endMs": { "type": "integer" } }), &["projectDir", "startMs", "endMs"]) },
        { "name": "add_zoom", "description": "Zoom into a point (x, y are 0..1 across the screen) between two times.", "inputSchema": obj(json!({ "projectDir": dir, "startMs": { "type": "integer" }, "endMs": { "type": "integer" }, "x": { "type": "number" }, "y": { "type": "number" }, "scale": { "type": "number", "description": "1 to 8, default 2" } }), &["projectDir", "startMs", "endMs"]) },
        { "name": "export", "description": "Render the edited video to mp4 or gif under the Frostcap folder.", "inputSchema": obj(json!({ "projectDir": dir, "format": { "type": "string", "enum": ["mp4", "gif"] }, "out": { "type": "string", "description": "Output path inside the Frostcap folder (default Exports/<name>.<format>)" }, "width": { "type": "integer" }, "height": { "type": "integer" }, "fps": { "type": "integer" } }), &["projectDir"]) }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        started: Vec<Value>,
        exported: Vec<(PathBuf, PathBuf)>,
    }
    impl Backend for Fake {
        fn list_sources(&mut self) -> Result<Value, String> {
            Ok(json!([{ "id": "primary" }]))
        }
        fn start_recording(&mut self, _root: &Path, a: &Value) -> Result<Value, String> {
            self.started.push(a.clone());
            Ok(json!({ "projectDir": "x" }))
        }
        fn stop_recording(&mut self) -> Result<Value, String> {
            Err("not recording".into())
        }
        fn recording_status(&mut self) -> Value {
            json!({ "recording": false })
        }
        fn export(&mut self, d: &Path, o: &Path, _a: &Value) -> Result<Value, String> {
            self.exported.push((d.to_path_buf(), o.to_path_buf()));
            Ok(json!({ "outPath": o }))
        }
    }

    fn root() -> PathBuf {
        let r = std::env::temp_dir().join(format!("frostcap-mcp-test-{}", std::process::id()));
        std::fs::create_dir_all(&r).unwrap();
        r
    }

    fn server() -> Server<Fake> {
        Server::new(Fake::default(), root())
    }

    fn call(s: &mut Server<Fake>, line: &str) -> Value {
        serde_json::from_str(&s.handle_line(line).expect("reply")).unwrap()
    }

    fn tool(s: &mut Server<Fake>, name: &str, args: Value) -> Value {
        let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
        call(s, &req.to_string())
    }

    #[test]
    fn initialize_declares_tools_and_server_info() {
        let mut s = server();
        let r = call(
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
        );
        assert_eq!(r["id"], 1);
        assert_eq!(r["result"]["serverInfo"]["name"], "frostcap-mcp");
        assert!(r["result"]["capabilities"]["tools"].is_object());
        assert!(r["result"]["protocolVersion"].is_string());
    }

    #[test]
    fn notifications_get_no_reply_and_bad_input_gets_errors() {
        let mut s = server();
        assert!(
            s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
                .is_none()
        );
        let r = call(&mut s, "not json");
        assert_eq!(r["error"]["code"], -32700);
        let r = call(&mut s, r#"{"jsonrpc":"2.0","id":2,"method":"nope"}"#);
        assert_eq!(r["error"]["code"], -32601);
        let r = call(&mut s, r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#);
        assert!(r["result"].is_object());
    }

    #[test]
    fn tools_list_has_every_tool_with_a_schema() {
        let mut s = server();
        let r = call(&mut s, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        let names: Vec<&str> = r["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for n in [
            "list_sources",
            "start_recording",
            "stop_recording",
            "recording_status",
            "get_project",
            "auto_zoom",
            "add_caption",
            "cut",
            "add_zoom",
            "export",
        ] {
            assert!(names.contains(&n), "missing tool {n}");
        }
        for t in r["result"]["tools"].as_array().unwrap() {
            assert_eq!(t["inputSchema"]["type"], "object");
        }
    }

    #[test]
    fn unknown_tool_and_backend_errors_are_tool_errors() {
        let mut s = server();
        let r = tool(&mut s, "nope", json!({}));
        assert_eq!(r["result"]["isError"], true);
        let r = tool(&mut s, "stop_recording", json!({}));
        assert_eq!(r["result"]["isError"], true);
        assert!(
            r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("not recording")
        );
    }

    #[test]
    fn paths_must_stay_inside_the_root() {
        let root = root();
        assert!(inside_root(&root, "../evil.frostcap").is_err());
        assert!(inside_root(&root, "a/../../evil").is_err());
        assert!(inside_root(&root, "C:\\Windows\\x.frostcap").is_err());
        assert_eq!(
            inside_root(&root, "Recording 1.frostcap").unwrap(),
            root.join("Recording 1.frostcap")
        );
        let abs = root.join("ok.frostcap");
        assert_eq!(inside_root(&root, abs.to_str().unwrap()).unwrap(), abs);
    }

    #[test]
    fn edit_tools_modify_and_save_the_project() {
        let mut s = server();
        let dir = s.root.join("T.frostcap");
        std::fs::create_dir_all(&dir).unwrap();
        let sample =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/project.sample.json");
        let mut p: Project = serde_json::from_slice(&std::fs::read(sample).unwrap()).unwrap();
        p.duration_ms = 10_000;
        p.edits.captions.clear();
        p.save(&dir).unwrap();
        let r = tool(
            &mut s,
            "add_caption",
            json!({"projectDir":"T.frostcap","startMs":0,"endMs":1000,"text":"Hi"}),
        );
        assert_ne!(r["result"]["isError"], true, "{r}");
        assert_eq!(Project::load(&dir).unwrap().edits.captions.len(), 1);
        let r = tool(
            &mut s,
            "add_caption",
            json!({"projectDir":"../x.frostcap","startMs":0,"endMs":1000,"text":"Hi"}),
        );
        assert_eq!(r["result"]["isError"], true);
        let r = tool(&mut s, "get_project", json!({"projectDir":"T.frostcap"}));
        assert!(
            r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("\"captions\": 1")
        );
    }

    #[test]
    fn export_checks_the_output_path_and_extension() {
        let mut s = server();
        let dir = s.root.join("E.frostcap");
        std::fs::create_dir_all(&dir).unwrap();
        let r = tool(
            &mut s,
            "export",
            json!({"projectDir":"E.frostcap","out":"../x.mp4"}),
        );
        assert_eq!(r["result"]["isError"], true);
        let r = tool(
            &mut s,
            "export",
            json!({"projectDir":"E.frostcap","out":"x.exe"}),
        );
        assert_eq!(r["result"]["isError"], true);
        assert!(s.backend.exported.is_empty());
        let r = tool(
            &mut s,
            "export",
            json!({"projectDir":"E.frostcap","out":"Exports/x.mp4"}),
        );
        assert_ne!(r["result"]["isError"], true, "{r}");
        assert_eq!(s.backend.exported[0].1, s.root.join("Exports/x.mp4"));
    }
}
