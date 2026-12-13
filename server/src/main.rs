//! The Plenty Connect server in Rust: the same protocol, answers and data folder as the Node server in `../src`
//! (`server/docs/DATA.md`, the Plenty Connect Rust outline). It grows a step at a time; until the switch (0.30.0)
//! the Node server is the one people run.
//!
//! ```text
//! plenty-connect check [data folder]   a read-only summary of a data folder (the same as tools/data-summary.mjs)
//! ```

mod check;
mod keys;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => {
            let dir = args
                .get(1)
                .cloned()
                .or_else(|| std::env::var("DATA_DIR").ok())
                .unwrap_or_else(|| "/data".to_string());
            match check::summary(std::path::Path::new(&dir)) {
                Ok(text) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("plenty-connect: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("Say what to do, like: plenty-connect check /data");
            ExitCode::from(2)
        }
    }
}
