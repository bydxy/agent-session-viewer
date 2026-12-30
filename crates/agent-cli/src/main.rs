use std::env;

use agent_core::model::AppDiagnostics;

fn print_help() {
    println!("Agent Session Viewer");
    println!("Usage: agent [--help|--version]");
}

fn main() {
    let diagnostics = AppDiagnostics {
        codex_home_display: None,
        index_db_ready: false,
        indexed_sessions: 0,
        indexed_events: 0,
        parse_errors: 0,
        unknown_events: 0,
        last_error: None,
        parser_version: env!("CARGO_PKG_VERSION").to_owned(),
    };

    match env::args().nth(1).as_deref() {
        Some("--version") | Some("-V") => println!("agent {}", diagnostics.parser_version),
        Some("--help") | Some("-h") | None => print_help(),
        Some(argument) => {
            eprintln!("unknown argument: {argument}");
            print_help();
        }
    }
}
