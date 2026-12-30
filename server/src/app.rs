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
    /// PLENTY_STORAGE_PER_PERSON_GB in bytes (0: no limit).
    pub storage_limit: i64,
    /// PLENTY_MIN_FREE_MB in bytes (0: off).
    pub min_free: i64,
    /// The free space last seen on the data disk, and when (`diskRoom`'s 30 seconds).
    free: Mutex<(i64, f64)>,
    /// Sign-ins waiting for a phone's yes, and sign-in QR codes (in memory, as Node's).
    pub signins: Mutex<crate::signin::SignIns>,
    /// PLENTY_DOWNLOAD_MAX_GB in bytes (2 GB unless set).
    pub download_max: f64,
    /// What each person did recently, for `perPerson` (`used`).
    pub used: Mutex<std::collections::HashMap<String, Vec<i64>>>,
    /// Public links' requests by address and link (`hits`): how many, since when.
    pub hits: Mutex<std::collections::HashMap<String, (u32, i64)>>,
    /// What Music keeps in memory (MusicBrainz's pace, Odesli's answers).
    pub music: Mutex<crate::music::Mem>,
    /// The Restock inside (a helper program while it's turned on).
    pub restock: crate::restock::Restock,
    /// Whether a Home Assistant sync is running (`running`).
    pub ha_running: std::sync::atomic::AtomicBool,
    /// The newest release's version and when it was asked (`latestCache`).
    pub latest: Mutex<(i64, Option<String>)>,
    /// Where requests to the world go (the tests' pretend web, in the test server).
    pub web: crate::outside::Web,
    /// Whether putting a backup back restarts the process (the real server: Docker starts it again).
    pub exits_to_restore: bool,
    /// The recovery code waiting (its hash, and when it runs out).
    pub recovery: Mutex<Option<(Vec<u8>, i64)>>,
    /// The last phone told its app is off, per app (`apps.ask`; until the next start).
    pub wanted: Mutex<std::collections::BTreeMap<String, (String, i64)>>,
    /// Each phone's last sync (0.35.3, hello's `sync-report`; until the next start, as `wanted`).
    pub reports: Mutex<std::collections::HashMap<String, crate::sync::Report>>,
    /// When this process started (ms, the machine's own clock): health's `started`, which changes with every restart,
    /// so the web page and the app know an update finished without comparing version strings.
    pub started: i64,
}

/// The machine's own time in ms (not the tests' clock, which can stand still across a restart), and never the same
/// twice in one process (the test server restarts within a millisecond or two).
fn started_ms() -> i64 {
    use std::sync::atomic::{AtomicI64, Ordering};
    static LAST: AtomicI64 = AtomicI64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let mut prev = LAST.load(Ordering::SeqCst);
    loop {
        let next = now.max(prev.saturating_add(1));
        match LAST.compare_exchange(prev, next, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return next,
            Err(p) => prev = p,
        }
    }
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
        Self::start_with(dir, env, clock, crate::outside::Web::Real, true)
    }

    /// The same, with where requests to the world go and whether a restore exits.
    pub fn start_with(
        dir: &Path,
        env: Env,
        clock: Clock,
        web: crate::outside::Web,
        exits_to_restore: bool,
    ) -> Result<App, StoreError> {
        // 0.36.3 (K3): a copy brought back from a friend's server goes in whole, keys included, first
        crate::friend::apply_restore(dir, &env);
        // a backup asked for from the web page goes back before the database opens
        if let Err(e) = crate::restore::restore_pending(dir) {
            crate::log::line(&format!("plenty-connect: {e}"));
        }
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
            storage_limit: {
                let gb = env
                    .number("PLENTY_STORAGE_PER_PERSON_GB", 20.0)
                    .unwrap_or(f64::NAN);
                #[allow(clippy::cast_possible_truncation)]
                if gb.is_finite() && gb > 0.0 {
                    (gb * 1024f64.powi(3)).round() as i64
                } else {
                    0
                }
            },
            min_free: {
                let mb = env.number("PLENTY_MIN_FREE_MB", 512.0).unwrap_or(f64::NAN);
                #[allow(clippy::cast_possible_truncation)]
                if mb.is_finite() && mb > 0.0 {
                    (mb * 1024.0 * 1024.0) as i64
                } else {
                    0
                }
            },
            free: Mutex::new((0, f64::INFINITY)),
            recovery: Mutex::new(None),
            web,
            exits_to_restore,
            latest: Mutex::new((0, None)),
            ha_running: std::sync::atomic::AtomicBool::new(false),
            restock: crate::restock::Restock::default(),
            music: Mutex::new(crate::music::Mem::default()),
            hits: Mutex::new(std::collections::HashMap::new()),
            used: Mutex::new(std::collections::HashMap::new()),
            download_max: {
                let gb = env
                    .number("PLENTY_DOWNLOAD_MAX_GB", 2.0)
                    .filter(|g| *g != 0.0)
                    .unwrap_or(2.0);
                (gb * 1024f64.powi(3)).round()
            },
            signins: Mutex::new(crate::signin::SignIns::default()),
            wanted: Mutex::new(std::collections::BTreeMap::new()),
            reports: Mutex::new(std::collections::HashMap::new()),
            started: started_ms(),
            store: Mutex::new(store),
            env,
            clock,
        };
        app.warn_weak_update_token();
        // after an update asked for from the web page: did the new version come up?
        app.note_update_result();
        // after an update: Home Assistant's things shared the 0.6 way (`applyAccess` at start)
        if let Ok(s) = app.store() {
            if let Err(e) = crate::ha::apply_access(&s) {
                crate::log::line(&format!(
                    "plenty-connect: sharing Home Assistant things failed {}",
                    e.message
                ));
            }
        }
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
            // 0.36.0 (SEC-03): say where the data key is, when it's apart from the data folder
            if let Some(f) = &s.key_file {
                crate::log::line(&format!(
                    "plenty-connect: the data key is in {}, apart from the data folder. Keep a copy of it somewhere safe: without it nobody can read the data or its backups.",
                    f.display()
                ));
            }
        }
        // locked out? a recovery code at the next start too
        if let Err(e) = app.check_reset() {
            crate::log::line(&format!("plenty-connect: {}", e.message));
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

    /// Nothing new while the disk is nearly full (`diskRoom`): 507 `disk-full` below PLENTY_MIN_FREE_MB.
    pub fn disk_room(&self, dir: &Path, more: i64) -> Result<(), HttpError> {
        if self.min_free == 0 {
            return Ok(());
        }
        let now = self.clock.now();
        let mut f = self.free.lock().map_err(|_| server_error())?;
        if now - f.0 > 30_000 || more > 64 * 1024 * 1024 {
            f.1 = rustix::fs::statvfs(dir)
                .map_or(f64::INFINITY, |st| st.f_bavail as f64 * st.f_bsize as f64);
            f.0 = now;
        }
        #[allow(clippy::cast_precision_loss)]
        if f.1 - (more as f64) < self.min_free as f64 {
            return Err(HttpError::new(507, "disk-full", "The server's disk is nearly full, so it can't take anything new. An admin needs to free some space."));
        }
        Ok(())
    }

    /// What a person has put on the server (`usedNow`): their things, and the map regions they added.
    pub fn used_now(&self, s: &Store, person: &str) -> Result<i64, HttpError> {
        Ok(s.used_by(person)? + crate::maps::bytes_by(s, person))
    }

    /// A person's storage limit in bytes (0: no limit): the one an admin set for them (0.31.0, kept in `meta` as
    /// `storage-limit:<person>` in gigabytes, so the data folder's shape doesn't change), else the server's
    /// `PLENTY_STORAGE_PER_PERSON_GB` (20 GB unless set).
    pub fn limit_for(&self, s: &Store, person: &str) -> i64 {
        match s
            .meta_get(&format!("storage-limit:{person}"))
            .ok()
            .flatten()
            .and_then(|v| v.as_f64())
        {
            #[allow(clippy::cast_possible_truncation)]
            Some(gb) if gb.is_finite() && gb > 0.0 => (gb * 1024f64.powi(3)).round() as i64,
            Some(0.0) => 0,
            _ => self.storage_limit,
        }
    }

    /// Room in someone's space for `more` bytes (`roomFor`): 507 `full`, with `used` and `limit`.
    pub fn room_for(&self, s: &Store, person: &str, more: i64) -> Result<(), HttpError> {
        let limit = self.limit_for(s, person);
        if limit == 0 {
            return Ok(());
        }
        let used = self.used_now(s, person)?;
        if used + more > limit {
            let mut e = HttpError::new(507, "full", self.full_words_of(used, limit));
            let mut m = serde_json::Map::new();
            m.insert("used".into(), serde_json::json!(used));
            m.insert("limit".into(), serde_json::json!(limit));
            e.extra = Some(Box::new(m));
            return Err(e);
        }
        Ok(())
    }

    /// What a phone shows when someone's space is full (`FULL_WORDS`), with the server's own limit.
    pub fn full_words(&self, used: i64) -> String {
        self.full_words_of(used, self.storage_limit)
    }

    /// What a phone shows when someone's space is full, with their own limit (0.31.0).
    pub fn full_words_of(&self, used: i64, limit: i64) -> String {
        #[allow(clippy::cast_precision_loss)]
        let gb = |n: i64| {
            format!(
                "{} GB",
                crate::json::js_double((n as f64 / 1024f64.powi(3) * 10.0).round() / 10.0)
            )
        };
        format!(
            "Your space on the server is full ({} of {}). Delete some recordings, pictures or files waiting to be picked up, or ask whoever runs the server to give you more room.",
            gb(used),
            gb(limit)
        )
    }

    /// Notes that a phone asked for an app that's off (`apps.ask`).
    pub fn ask(&self, app: &str, name: &str) {
        if let (Some(e), Ok(mut w)) = (crate::apps::entry_for(app), self.wanted.lock()) {
            w.insert(e.key.to_string(), (name.to_string(), self.clock.now()));
        }
    }

    /// One person may do one thing only so many times in a while (`perPerson`).
    pub fn per_person(
        &self,
        person: &str,
        what: &str,
        max: usize,
        window: i64,
    ) -> Result<(), HttpError> {
        let k = format!("{person}\n{what}");
        let t = self.clock.now();
        let mut used = self.used.lock().map_err(|_| server_error())?;
        let mut list: Vec<i64> = used
            .get(&k)
            .map(|l| l.iter().copied().filter(|x| *x > t - window).collect())
            .unwrap_or_default();
        if list.len() >= max {
            return Err(HttpError::new(
                429,
                "slow",
                "You've done that a lot just now. Try again in a little while.",
            ));
        }
        list.push(t);
        used.insert(k, list);
        if used.len() > 20_000 {
            used.retain(|_, v| v.iter().any(|y| *y > t - 86_400_000));
        }
        Ok(())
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
