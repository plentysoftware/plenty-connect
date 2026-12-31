//! The Plenty Connect server in Rust: the same protocol, answers and data folder as the Node server in `../src`
//! (`server/docs/DATA.md`, the Plenty Connect Rust outline). It grows a step at a time; until the switch (0.30.0)
//! the Node server is the one people run.
//!
//! ```text
//! plenty-connect                       the server (PORT, DATA_DIR and the rest, as docs/configuration.md says)
//! plenty-connect health                the image's health check: exit 0 when the server here answers
//! plenty-connect check [data folder]   a read-only summary of a data folder (the same as tools/data-summary.mjs)
//! plenty-connect test-server [port]    the black-box tests' server (PLENTY_TEST_FIXTURES=1; never in production)
//! ```

// Some pieces are used only by the routes still to come (the outline's steps 3 to 13).
#![allow(dead_code)]
// Rows read from SQLite are tuples in the order of their SELECT, so they read beside the Node code
#![allow(clippy::type_complexity)]

mod activity;
mod addr;
mod api;
mod app;
mod apps;
mod auth;
mod away;
mod awaycert;
mod backups;
mod bookmarks;
mod brake;
mod budget;
mod cardlinks;
mod check;
mod clock;
mod config;
mod countrynames;
mod dav;
mod devtidy;
mod download;
mod emergency;
mod error;
mod fetchable;
mod files;
mod find;
mod fixtures;
mod friend;
mod guests;
mod ha;
mod health;
mod history;
mod household;
mod http;
mod invites;
mod join;
mod jsdate;
mod json;
mod jsstr;
mod keys;
mod letter;
mod links;
mod live;
mod log;
mod logonly;
mod mail;
mod maps;
mod maptiles;
mod merge;
mod messages;
mod music;
mod mycard;
mod names;
mod net;
mod news;
mod nightly;
mod offsite;
mod oidc;
mod outside;
mod pack;
mod parcels;
mod pass;
mod passkeys;
mod people;
mod photos;
mod plants;
mod publiclinks;
mod push;
mod records;
mod refuel;
mod repeat;
mod requests;
mod restock;
mod restore;
mod roles;
mod safety;
mod seen;
mod sheet;
mod signin;
mod storage;
mod store;
mod stream;
mod switching;
mod sync;
mod testrestore;
mod update;
mod web;
mod webdelete;
mod webitems;
mod weblists;
mod webmisc;
mod webpeople;

use std::process::ExitCode;
use std::sync::Arc;

/// The server's version: always the one in server/Cargo.toml, read when it is built, so it can never be left behind
/// (0.33.0 and 0.34.0 went out still calling themselves 0.32.0, so the web page kept offering an update).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A SHA-256 in base64url (43 characters), as the server checks X-Content-SHA256.
pub fn is_sha256(s: &str) -> bool {
    s.len() == 43
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The web page's script and styles carry the server's version (`/app.js"` becomes `/app.js?v=0.22.0"`).
pub fn page_versions(html: &str, version: &str) -> String {
    let mut out = html.to_string();
    for f in ["/app.js\"", "/app.css\"", "/link.js\"", "/link.css\""] {
        let file = f.trim_end_matches('"');
        out = out.replace(f, &format!("{file}?v={version}\""));
    }
    out
}

/// `GET /api/v1/health` on this machine, within 5 seconds: whether it answered 200.
fn health(port: u16) -> bool {
    use std::io::{Read, Write};
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(5))
    else {
        return false;
    };
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(5)));
    if s.write_all(b"GET /api/v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut first = [0u8; 12];
    s.read_exact(&mut first).is_ok() && first.starts_with(b"HTTP/1.1 200")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = config::Env::from_process();
    match args.first().map(String::as_str) {
        Some("check") => {
            let dir = args
                .get(1)
                .cloned()
                .or_else(|| env.get("DATA_DIR").map(str::to_string))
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
        // the Docker image's health check: is the server here answering? (no Node needed for it)
        Some("health") => {
            let port: u16 = env
                .get("PORT")
                .and_then(|p| p.trim().parse().ok())
                .unwrap_or(8787);
            if health(port) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Some("test-server") => test_server(&env, &args),
        None | Some("serve") => {
            // the real server never offers the test switch
            if matches!(
                env.get("PLENTY_TEST_FIXTURES")
                    .map(|s| s.trim().to_ascii_lowercase())
                    .as_deref(),
                Some("1" | "true" | "yes")
            ) {
                eprintln!(
                    "{}",
                    config::test_fixtures_refusal(&env).unwrap_or("PLENTY_TEST_FIXTURES is for tests only: the server itself never uses it. Remove it, or start plenty-connect test-server.")
                );
                return ExitCode::from(78);
            }
            // everything the server writes is its own user's alone (0.20.0)
            rustix::process::umask(rustix::fs::Mode::from_bits_truncate(0o077));
            let port: u16 = env
                .get("PORT")
                .and_then(|p| p.trim().parse().ok())
                .unwrap_or(8787);
            let dir = env.get("DATA_DIR").unwrap_or("/data").to_string();
            let app = match app::App::start(
                std::path::Path::new(&dir),
                env.clone(),
                clock::Clock::default(),
            ) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("plenty-connect: {e}");
                    return ExitCode::FAILURE;
                }
            };
            log::line(&format!(
                "Plenty Connect {VERSION} on port {port}, data in {dir}, running as uid {}",
                store::my_uid()
            ));
            run(
                fixtures::Holder::real(app),
                ([0, 0, 0, 0], port).into(),
                false,
            )
        }
        Some(_) => {
            eprintln!("Say what to do, like: plenty-connect check /data");
            ExitCode::from(2)
        }
    }
}

/// `plenty-connect test-server <port>`: the black-box tests' server, only in a build with the `test-fixtures`
/// feature (CI's; never the release image).
#[cfg(feature = "test-fixtures")]
fn test_server(env: &config::Env, args: &[String]) -> ExitCode {
    if !matches!(
        env.get("PLENTY_TEST_FIXTURES")
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref(),
        Some("1" | "true" | "yes")
    ) {
        eprintln!("Start this with PLENTY_TEST_FIXTURES=1: it is the black-box tests' server, never a real one.");
        return ExitCode::from(78);
    }
    if let Some(why) = config::test_fixtures_refusal(env) {
        eprintln!("{why}");
        return ExitCode::from(78);
    }
    let port: u16 = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(0);
    let holder = match fixtures::Holder::test() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("plenty-connect: {e}");
            return ExitCode::FAILURE;
        }
    };
    run(holder, ([127, 0, 0, 1], port).into(), true)
}

/// The release image has no test server (PLENTY-04): it says so and stops.
#[cfg(not(feature = "test-fixtures"))]
fn test_server(_env: &config::Env, _args: &[String]) -> ExitCode {
    eprintln!("This build has no test server: it is for real use.");
    ExitCode::from(78)
}

fn run(holder: fixtures::Holder, addr: std::net::SocketAddr, announce: bool) -> ExitCode {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("plenty-connect: {e}");
            return ExitCode::FAILURE;
        }
    };
    rt.block_on(async move {
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("plenty-connect: can't listen on {addr}: {e}");
                return ExitCode::FAILURE;
            }
        };
        if announce {
            if let Ok(a) = listener.local_addr() {
                println!("listening http://{a}");
            }
        }
        let holder = Arc::new(holder);
        if !announce {
            // every minute: the recovery code, the nightly backup and the clean-ups (the tests run it with /__test/work)
            let h = Arc::clone(&holder);
            tokio::spawn(async move {
                let mut t = tokio::time::interval(std::time::Duration::from_secs(60));
                t.tick().await;
                loop {
                    t.tick().await;
                    if let Some(app) = h.app() {
                        let _ = tokio::task::spawn_blocking(move || app.work()).await;
                    }
                }
            });
        }
        // Docker stops the server with SIGTERM: Restock inside is closed first (its last changes written), as Node does
        let Ok(mut terminate) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) else {
            eprintln!("plenty-connect: can't listen for SIGTERM");
            return ExitCode::FAILURE;
        };
        loop {
            tokio::select! {
                acc = listener.accept() => {
                    let Ok((stream, peer)) = acc else { continue };
                    let holder = Arc::clone(&holder);
                    tokio::spawn(async move {
                        let svc = hyper::service::service_fn(move |req| http::serve(Arc::clone(&holder), req, peer));
                        let conn = hyper::server::conn::http1::Builder::new()
                            .timer(hyper_util::rt::TokioTimer::new())
                            .header_read_timeout(std::time::Duration::from_secs(120))
                            .serve_connection(hyper_util::rt::TokioIo::new(stream), svc);
                        let _ = conn.await;
                    });
                }
                _ = tokio::signal::ctrl_c() => {
                    stop_restock(&holder).await;
                    return ExitCode::SUCCESS;
                }
                _ = terminate.recv() => {
                    stop_restock(&holder).await;
                    return ExitCode::SUCCESS;
                }
            }
        }
    })
}

/// Closes the Restock inside before the server goes.
async fn stop_restock(holder: &Arc<fixtures::Holder>) {
    // 0.32.0: waiting live polls answer now, so they don't hold the stop up
    live::stop();
    if let Some(app) = holder.app() {
        let _ = tokio::task::spawn_blocking(move || restock::close(&app)).await;
    }
}
