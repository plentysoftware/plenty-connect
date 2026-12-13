//! The running server: its data folder, settings, routes and clock (`server.mjs` `makeServer`).

use crate::api::Routes;
use crate::auth::PhoneAuth;
use crate::clock::Clock;
use crate::config::Env;
use crate::error::{server_error, HttpError};
use crate::store::{Store, StoreError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// The server.
pub struct App {
    store: Mutex<Store>,
    /// Phones' signatures.
    pub auth: PhoneAuth,
    /// Every route.
    pub routes: Routes,
    /// The settings it started with.
    pub env: Env,
    /// What time it is.
    pub clock: Clock,
    /// PLENTY_REQUIRE_ENCRYPTION (on unless 0).
    pub require_box: bool,
    /// The web page's files.
    pub public: PathBuf,
}

impl App {
    /// Opens the data folder and gets ready (`makeServer`).
    pub fn start(dir: &Path, env: Env, clock: Clock) -> Result<App, StoreError> {
        let store = Store::open(dir, &env, clock.clone())?;
        let app = App {
            auth: PhoneAuth::new(env.flag("PLENTY_ALLOW_OLD_SIGNATURES", true)),
            require_box: env.flag("PLENTY_REQUIRE_ENCRYPTION", true),
            routes: Routes::new(),
            public: public_dir(),
            store: Mutex::new(store),
            env,
            clock,
        };
        {
            let s = app.store.lock().map_err(|_| StoreError::BoxKey)?;
            if s.house()?.is_none() {
                crate::log::line(&format!(
                    "plenty-connect: not set up yet. Open the web page and use this setup code: {}",
                    s.setup_code()?
                ));
            }
        }
        Ok(app)
    }

    /// The store, for a short piece of work (never held across a wait, so requests take turns as in Node).
    pub fn store(&self) -> Result<MutexGuard<'_, Store>, HttpError> {
        self.store.lock().map_err(|_| server_error())
    }
}

/// Where `public/` is: beside the program (the Docker image), or the repo's own (`cargo run` in `server/`).
fn public_dir() -> PathBuf {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    for up in ["public", "../public", "../../public", "../../../public"] {
        let p = exe.join(up);
        if p.join("index.html").exists() {
            return p.canonicalize().unwrap_or(p);
        }
    }
    exe.join("public")
}
