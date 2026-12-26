fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("mcp") {
        if args.next().as_deref() != Some("--stdio") || args.next().is_some() {
            eprintln!("Usage: esploro mcp --stdio");
            std::process::exit(2);
        }
        if let Err(message) = esploro_app::serve_mcp() {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return;
    }
    esploro_app::start();
}
