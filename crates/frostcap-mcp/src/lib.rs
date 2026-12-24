//! `frostcap-mcp`: an MCP server over stdio. It makes no network connections.
//! Files are limited to the Frostcap folder (`%USERPROFILE%\Videos\Frostcap`, or `FROSTCAP_MCP_ROOT`).
//! Audio capture and window titles are off unless the owner sets `FROSTCAP_MCP_ALLOW_AUDIO=1` /
//! `FROSTCAP_MCP_WINDOW_TITLES=1`.
//!
//! [`run_stdio`] is shared by the `frostcap-mcp` binary and by `frostcap.exe --mcp`.

mod edits;
mod lines;
mod server;
mod shapes;

/// Shapes and motions, shared with the editor so both build them the same way.
pub use shapes::{AnnotationSpec, add_annotation};

#[cfg(windows)]
mod backend;

/// Longest accepted request line.
#[cfg(windows)]
const MAX_LINE: usize = 8 * 1024 * 1024;

/// Serve MCP over stdin/stdout until the client closes the pipe.
#[cfg(windows)]
pub fn run_stdio() {
    use lines::{LineRead, read_capped_line};
    use std::io::Write;
    use std::sync::mpsc::{RecvTimeoutError, sync_channel};
    use std::time::Duration;
    use std::time::Instant;

    let root = std::env::var_os("FROSTCAP_MCP_ROOT")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|h| std::path::PathBuf::from(h).join("Videos").join("Frostcap"))
        })
        .expect("USERPROFILE is not set");
    let mut server = server::Server::new(backend::Live::default(), root);
    server.policy = server::Policy::from_env();

    // Reading on its own thread lets the loop below enforce recording limits while idle.
    let (tx, rx) = sync_channel(1); // bounded: a flood backs up into the pipe
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        while let Ok(Some(read)) = read_capped_line(&mut stdin, MAX_LINE) {
            if tx.send(read).is_err() {
                break;
            }
        }
    });

    let mut out = std::io::stdout().lock();
    let mut last_tick = Instant::now();
    loop {
        // Limits are checked at least once a second even while requests keep arriving.
        if last_tick.elapsed() >= Duration::from_secs(1) {
            server::Backend::tick(&mut server.backend);
            last_tick = Instant::now();
        }
        let reply = match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(LineRead::Line(line)) if line.trim().is_empty() => continue,
            Ok(LineRead::Line(line)) => server.handle_line(&line),
            Ok(LineRead::TooLong) => Some(server::error(
                serde_json::Value::Null,
                -32700,
                "request too large",
            )),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(reply) = reply
            && writeln!(out, "{reply}").and_then(|()| out.flush()).is_err()
        {
            break;
        }
    }
    server::Backend::shutdown(&mut server.backend);
    let _ = out.flush();
}

/// Serve MCP over stdin/stdout until the client closes the pipe.
#[cfg(not(windows))]
pub fn run_stdio() {
    eprintln!("frostcap-mcp needs Windows");
}
