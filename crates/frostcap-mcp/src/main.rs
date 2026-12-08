//! `frostcap-mcp`: an MCP server over stdio. It makes no network connections.
//! Files are limited to the Frostcap folder (`%USERPROFILE%\Videos\Frostcap`, or `FROSTCAP_MCP_ROOT`).
//! Audio capture and window titles are off unless the owner sets `FROSTCAP_MCP_ALLOW_AUDIO=1` /
//! `FROSTCAP_MCP_WINDOW_TITLES=1`.

mod edits;
mod lines;
mod server;

#[cfg(windows)]
mod backend;

/// Longest accepted request line.
#[cfg(windows)]
const MAX_LINE: usize = 8 * 1024 * 1024;

#[cfg(windows)]
fn main() {
    use lines::{LineRead, read_capped_line};
    use std::io::Write;
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::Duration;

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
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        while let Ok(Some(read)) = read_capped_line(&mut stdin, MAX_LINE) {
            if tx.send(read).is_err() {
                break;
            }
        }
    });

    let mut out = std::io::stdout().lock();
    loop {
        let reply = match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(LineRead::Line(line)) if line.trim().is_empty() => continue,
            Ok(LineRead::Line(line)) => server.handle_line(&line),
            Ok(LineRead::TooLong) => Some(server::error(
                serde_json::Value::Null,
                -32700,
                "request too large",
            )),
            Err(RecvTimeoutError::Timeout) => {
                server::Backend::tick(&mut server.backend);
                continue;
            }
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
#[cfg(not(windows))]
fn main() {
    eprintln!("frostcap-mcp needs Windows");
}
