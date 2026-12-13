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
    /// PLENTY_TRUST_PROXY: "cloudflare", on, or off.
    trust_proxy: TrustProxy,
    /// PLENTY_TRUSTED_PROXIES (or the default).
    proxies: crate::net::Proxies,
    /// The brakes on wrong tries (in memory, as Node's).
    pub brakes: Mutex<crate::web::Brakes>,
    /// The last phone told its app is off, per app (`apps.ask`; until the next start).
    pub wanted: Mutex<std::collections::BTreeMap<String, (String, i64)>>,
}

/// Which forwarded addresses are believed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TrustProxy {
    Off,
    On,
    Cloudflare,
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
            trust_proxy: {
                let t = env
                    .get("PLENTY_TRUST_PROXY")
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if t == "cloudflare" {
                    TrustProxy::Cloudflare
                } else if matches!(t.as_str(), "1" | "true" | "yes") {
                    TrustProxy::On
                } else {
                    TrustProxy::Off
                }
            },
            proxies: crate::net::Proxies::parse(
                env.get("PLENTY_TRUSTED_PROXIES")
                    .unwrap_or(crate::net::DEFAULT_PROXIES),
            ),
            brakes: Mutex::new(crate::web::Brakes::default()),
            wanted: Mutex::new(std::collections::BTreeMap::new()),
            store: Mutex::new(store),
            env,
            clock,
        };
        if !app.proxies.bad.is_empty() {
            crate::log::line(&format!("plenty-connect: PLENTY_TRUSTED_PROXIES has things that aren't addresses or ranges, left out: {}", app.proxies.bad.join(", ")));
        }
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

    fn via_proxy(&self, direct: &str) -> bool {
        self.trust_proxy != TrustProxy::Off && self.proxies.check(direct)
    }

    /// Who is asking (`clientIp`): the connection's address, or a trusted proxy's word for it.
    pub fn client_ip(&self, req: &crate::api::Request<'_>, headers: &[(String, String)]) -> String {
        let h = |n: &str| headers.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
        let d = req.direct.clone();
        if !self.via_proxy(&d) {
            return d;
        }
        if self.trust_proxy == TrustProxy::Cloudflare {
            if let Some(cf) = h("cf-connecting-ip").filter(|v| !v.is_empty()) {
                return cf.trim().to_string();
            }
        }
        let xff: Vec<String> = h("x-forwarded-for")
            .unwrap_or_default()
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect();
        xff.last().cloned().unwrap_or(d)
    }

    /// Is this request from home (`atHome`)? One through a proxy the server doesn't trust never is.
    pub fn at_home(
        &self,
        req: &crate::api::Request<'_>,
        headers: &[(String, String)],
        ip: &str,
    ) -> bool {
        let has = |n: &str| headers.iter().any(|(k, v)| k == n && !v.is_empty());
        let forwarded = has("x-forwarded-for")
            || has("cf-connecting-ip")
            || has("x-real-ip")
            || has("forwarded");
        let via = self.via_proxy(&req.direct);
        if forwarded && !via {
            if let Ok(mut b) = self.brakes.lock() {
                if !b.warned {
                    b.warned = true;
                    let why = if self.trust_proxy != TrustProxy::Off {
                        "not one in PLENTY_TRUSTED_PROXIES"
                    } else {
                        "PLENTY_TRUST_PROXY isn't set"
                    };
                    crate::log::line(&format!("plenty-connect: a request came through a proxy ({why}), so it's treated as from away. Set PLENTY_TRUST_PROXY (and PLENTY_TRUSTED_PROXIES) to say which proxy is yours: see docs/configuration.md."));
                }
            }
        }
        crate::web::at_home(forwarded, via, ip)
    }

    /// Notes that a phone asked for an app that's off (`apps.ask`).
    pub fn ask(&self, app: &str, name: &str) {
        if let (Some(e), Ok(mut w)) = (crate::apps::entry_for(app), self.wanted.lock()) {
            w.insert(e.key.to_string(), (name.to_string(), self.clock.now()));
        }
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
