//! `frostcap-mcp`: an MCP server over stdio. It makes no network connections.
//! Files are limited to the Frostcap folder (`%USERPROFILE%\Videos\Frostcap`, or `FROSTCAP_MCP_ROOT`).

mod edits;
mod server;

#[cfg(windows)]
mod backend;

#[cfg(windows)]
fn main() {
    use std::io::{BufRead, Write};
    let root = std::env::var_os("FROSTCAP_MCP_ROOT")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|h| std::path::PathBuf::from(h).join("Videos").join("Frostcap"))
        })
        .expect("USERPROFILE is not set");
    let mut server = server::Server::new(backend::Live::default(), root);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = server.handle_line(&line)
            && writeln!(out, "{reply}").and_then(|()| out.flush()).is_err()
        {
            break;
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("frostcap-mcp needs Windows");
}
