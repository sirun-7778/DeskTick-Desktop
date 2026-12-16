// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().skip(1).any(|argument| argument == "--mcp") {
        if let Err(error) = desktick_lib::mcp_bridge::run() {
            eprintln!("DeskTick MCP bridge: {error}");
            std::process::exit(1);
        }
        return;
    }
    desktick_lib::run();
}
