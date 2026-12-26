#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use esploro_core::{mcp::stdio, AppError};
    use std::{collections::HashMap, env, sync::Arc};

    assert!(env::args().skip(1).eq(["mcp", "--stdio"]));
    let directory = env::var_os("ESPLORO_STDIO_FIXTURE_DIRECTORY").unwrap();
    let passwords: HashMap<String, String> =
        serde_json::from_str(&env::var("ESPLORO_STDIO_FIXTURE_PASSWORDS").unwrap()).unwrap();
    let lookup = move |id: &str| {
        passwords
            .get(id)
            .cloned()
            .ok_or_else(|| AppError::Connection("Fixture password unavailable".into()))
    };
    match stdio::run_fixture(directory.into(), Arc::new(lookup)) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    panic!("The MCP stdio fixture requires macOS");
}
