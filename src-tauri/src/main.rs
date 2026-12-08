// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|arg| arg == "mcp") {
        if args.next().is_none_or(|arg| arg != "--stdio") || args.next().is_some() {
            eprintln!("Usage: esploro mcp --stdio");
            std::process::exit(2);
        }
        #[cfg(target_os = "macos")]
        let result = esploro_lib::mcp::stdio::run();
        #[cfg(not(target_os = "macos"))]
        let result: Result<(), &str> = Err("Local MCP launch requires macOS");
        if let Err(message) = result {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return;
    }
    esploro_lib::run()
}
