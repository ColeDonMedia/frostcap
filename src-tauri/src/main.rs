// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `frostcap.exe --mcp` is the AI connector (stdio, no window), built into this exe.
    if frostcap_lib::wants_mcp(std::env::args_os().skip(1)) {
        frostcap_mcp::run_stdio();
    } else {
        frostcap_lib::run();
    }
}
