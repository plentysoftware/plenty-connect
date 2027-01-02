//! Setting up, signing in, joining, hello, join codes and leaving (`src/api.mjs`, the routes of the same names).

use crate::api::{Answer, Ctx};
use crate::apps::{app_of, entry_for, is_on, APPS};
use crate::error::HttpError;
use crate::people::prefix_of;
use crate::store::Store;
use crate::web::{addresses, clean_name, group_of, install_of, join_link, INVITE_TTL};
use plenty_crypto::encoding::b64u;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

/// Every collection, in `store.mjs`'s `COLLECTIONS` order.
pub const COLLECTIONS: [&str; 36] = [
    "contacts",
    "calls",
    "messages",
    "calendars",
    "events",
    "notes",
    "todo",
    "places",
    "tracks",
    "settings",
    "alarms",
    "recordings",
    "wallet",
    "recipes",
    "mealplan",
    "warranties",
    "photoshares",
    "planthomes",
    "plants",
    "weather",
    "mailsettings",
    "budget",
    "pricetracker",
    // 0.31.0: Plenty Calendar's saved shifts (a person's own, never shared; their own collection, because
    // Calendar 0.20.4 turns every record in `calendars` into a calendar)
    "shifts",
    // 0.32.0: Little Joey's children and everything logged for them (one collection, a kind in each record)
    "littlejoey",
    // Plenty Bookmarks 0.1.0: links, folders, smart folders, Rules and each person's own (`mine`)
    "bookmarks",
    // 0.34.0: Plenty Code Scanner's codes, folders, styles, count lists, My card and search sites (one collection, a
    // kind in each record; private unless shared)
    "codes",
    // Plenty News 0.1.0: feeds, folders, read marks, likes, saved stories, history and how Today looks
    "news",
    // Plenty Health: food, water, workouts, sleep, weight, fasts, goals and what a phone read from Health Connect
    // (private to the person, never shared), and the cycle in its own collection (synced unless the person keeps it on
    // the phone)
    "health",
    "cycle",
    // 0.34.0: Plenty Find's family locations, places, drives and alerts (one collection, a kind in each record)
    "find",
    // Plenty Refuel 0.1.0: cars, saved places, discounts, alerts and fill-ups (a car can be shared with the household)
    "refuel",
    // Plenty Talk 0.21.0: the person's own "This is a scam" numbers (private only, never shown on the web page)
    "scam-reports",
    // 0.35.3: Plenty Talk's colours and call notes, Plenty Core 0.34.3's family store shared by Talk, Phone, Messages
    // and Contacts (private only, never shown on the web page)
    "talk-extras",
    // 0.36.0 (X4): the household's shared scam list, the numbers someone marked as a scam with "Warn my household"
    // ticked (shared with the household; never shown on the web page)
    "scam-list",
    // 0.36.3 (X7): each person's own card for the household (`mycard.rs`): its own collection, so a phone has one
    // only once it asks for it (Talk 0.25.5 and older sync contacts, and never do)
    "mycard",
];

/// What this server can do that older ones couldn't (`FEATURES`): apps check these, never a version number.
pub const FEATURES: [&str; 84] = [
    "weather",
    "mailsettings",
    "parcels",
    "ha-control",
    "music-accounts",
    "nowplaying",
    "links",
    "history-names",
    "call-notes",
    "keep-left-out",
    "feed-expiry",
    "container-delete",
    "budget",
    "parcel-limits",
    "parcel-share-body",
    "budget-receipt-photos",
    "pricetracker",
    "app-switches",
    "public-links",
    "settings-copy",
    "restock-join",
    "mine",
    "apps-first-sync",
    // 0.31.0 (Rust only; the Node server stays 0.22.0)
    "shifts",
    "storage-per-person",
    "backup-any-size",
    "music-requests-ready",
    // 0.32.0: Little Joey's live channel (POST /api/v1/live) and log only
    "live",
    "log-only",
    // Plenty Bookmarks 0.1.0: its collection, and a shared folder's public view-only page with an RSS feed
    "bookmarks",
    "public-folders",
    // 0.34.0: Plenty Code Scanner's Home Assistant tags (POST /api/v1/ha/tag), when an admin allows tag scans
    "ha-tags",
    // Plenty News 0.1.0: its collection (never shown on the web page; Download has an OPML file)
    "news",
    // 0.34.0: Plenty Find (the find collection filtered per reader, watching, share-for-a-while links)
    "find",
    // 0.34.0: country maps for Find and Refuel (Protomaps' extracts, served by range), and person photos
    "maps-tiles",
    "people-photos",
    // Plenty Refuel's collection
    "refuel",
    // Plenty Refuel's prices and chargers, fetched by the server with the admin's keys (`/api/v1/refuel/…`)
    "refuel-prices",
    "refuel-chargers",
    // Plenty Talk 0.21.0's scam reports (Talk checks `collections` for `scam-reports` before it syncs them)
    "scam-reports",
    // 0.35.0: the web page shows only what's for the family (calendars, family contacts, household notes and lists);
    // every other app's records are only counted and downloaded (Declan's web page rule)
    "web-allow-list",
    // 0.35.0: a person's backups of an app can be listed and fetched from any of their devices (a reinstall or a new
    // phone), and a removed phone hears "removed" only on a request signed with its own key
    "backups-person",
    "rejoin-signed",
    // 0.35.3: Plenty Talk's colours and call notes (Plenty Core's family store checks hello's `collections` for
    // `talk-extras` before it syncs them)
    "talk-extras",
    // 0.35.3: hello's `you.apps[]` says each app's last sync (records fetched, sent and refused), so the Plenty Connect
    // app's Home says "Synced 20 minutes ago · 14 things" without asking each app (Plenty Core's `app_reports`)
    "sync-report",
    // 0.36.0, the foundations: instant sync (PUT /api/v1/push), roles (hello's `you.role`), requests to the admins
    // (POST /api/v1/requests), the household's region and defaults (hello's `household`), and Who saw what
    // (GET /api/v1/mine/seen)
    "push",
    "roles",
    "requests",
    "household-defaults",
    "who-saw",
    // 0.36.0 (X4): the household's shared scam list (Talk checks `collections` for `scam-list` before it syncs it)
    "scam-list",
    // 0.36.0 (K9): the web page's sign-in with passkeys and with Pocket ID (or another OpenID Connect sign-in)
    "passkeys",
    "pocket-id",
    // 0.36.0 (F4, F7): a person's safety reset, and emergency access (nobody named by default)
    "safety-reset",
    "emergency-access",
    // 0.36.0 (ENG-10): the mass-delete brake (a sync's deletes can come back `error: "held"`)
    "delete-brake",
    // 0.36.0 (SEC-09): join links carry the home server's own certificate fingerprint (`t`) when it has one
    "home-cert",
    // 0.35.3: the web page's activity log reader (GET /api/v1/web/activity, admins only)
    "activity-log",
    // 0.35.5: the web page deletes data from Plenty Connect only: a phone that asks with `kept=1` gets the delete as
    // `gone: "kept"` (keep your copy, never send it again); any send of it is answered `ok` with `dropped: true`
    "delete-kept",
    // 0.35.5: `GET /api/v1/sync?…&totals=1` adds `totals` (per collection) and `total`: the changes from `since` on
    // that this person gets, this page included, so a long first sync can say "N of M"
    "sync-totals",
    // 0.36.1 (TALK-03): Ring a phone and I'm OK, household messages between people on the server
    // (`/api/v1/household-messages`, `/api/v1/mine/household-messages`)
    "household-messages",
    // 0.36.4 (A5, A6): a ring to one of your own phones, and the I'm OK check
    "ring-own-phone",
    "ok-check",
    // 0.36.6: a Talk can say it asks the I'm OK check itself (`?can=ok-check`); your phones show it as `canOk`
    "ok-check-talk",
    // 0.36.2 (K13): invite links that end after 48 hours (`/api/v1/web/invite-links`)
    "invite-links",
    // 0.36.2 (K25): the old devices tidy-up (`/api/v1/web/device-tidy`, `/api/v1/web/people/<id>/devices`)
    "device-tidy",
    // 0.36.2 (K7): history on the server, everyday things' versions for 30 days, and putting one back
    // (`/api/v1/history/<coll>/<id>/put-back`, `/api/v1/web/history`)
    "server-history",
    // 0.36.2 (K14): guests with an end date and their allow list (`/api/v1/web/guests`, `/api/v1/guests/…`)
    "guests",
    // 0.36.2: `POST /api/v1/mine/deleted/forget`, deleted things gone for good (an emptied bin)
    "delete-forget",
    // 0.36.2: the storage clean-up helper (K17), the admin's letter (K18, off until turned on), move or merge (K22)
    "storage-tidy",
    "admin-letter",
    "merge-people",
    "test-restore",
    "offsite",
    "away-guide",
    "member-pack",
    "member-pack-person",
    "invite-links-removed",
    "switching-guide",
    "dav",
    "friend-copy",
    "emergency-sheet",
    // 0.36.3 (X7, K16): each person's own card for the household, and card links
    "my-card",
    "card-links",
];

/// Checked against when the name isn't known, so a wrong name takes as long as a wrong passphrase (`DUMMY_HASH`).
static DUMMY_HASH: LazyLock<Value> =
    LazyLock::new(|| crate::pass::hash("not-a-real-passphrase-0000"));

const LEAVE_DAYS: i64 = 30;
const GB: i64 = 1024 * 1024 * 1024;

fn json(v: Value) -> Result<Answer, HttpError> {
    Ok(Answer::Json(v))
}

fn not_set_up() -> HttpError {
    HttpError::new(409, "not-set-up", "This server isn't set up yet.")
}

fn house_name(h: &Value) -> Value {
    h.get("name").cloned().unwrap_or(Value::Null)
}

/// A new or changed name: nobody else's, or one that looks the same (`uniqueName`).
fn unique_name(s: &Store, name: String, except: Option<&str>) -> Result<String, HttpError> {
    if s.name_taken(&name, except)? {
        return Err(HttpError::new(409, "name-taken", "Someone on this server already has that name (or one that looks the same). Use another, like adding an initial."));
    }
    Ok(name)
}

/// `GET /api/v1/about`.
pub fn about(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let h = s.house()?;
    json(json!({
        "name": "Plenty Connect",
        "version": crate::VERSION,
        "serverId": s.server_id,
        "setUp": h.is_some(),
        "house": h.as_ref().map_or(Value::Null, house_name),
        "recovering": c.app.recovering(),
        // 0.36.0, K9: which other ways in the sign-in page offers
        "signIn": {
            "passkeys": crate::passkeys::any(&s)?,
            "oidc": crate::oidc::button(&s)?,
        },
    }))
}

/// `GET /api/v1/apps`: the apps the setup page offers.
pub fn apps(_: &mut Ctx) -> Result<Answer, HttpError> {
    json(
        json!({ "apps": APPS.iter().map(|a| json!({ "key": a.key, "name": a.name })).collect::<Vec<_>>() }),
    )
}

/// `POST /api/v1/setup`: the first admin claims a new server with the code from its log.
pub fn setup(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    if s.house()?.is_some() {
        return Err(HttpError::new(
            409,
            "set-up",
            "This server is already set up. Sign in with your name and passphrase.",
        ));
    }
    let now = app.clock.now();
    {
        let b = app
            .brakes
            .lock()
            .map_err(|_| crate::error::server_error())?;
        b.slow_down(now, &c.ip, c.home, None, true)?;
    }
    let given = crate::jsstr::js_string(c.body.get("setupCode"));
    let tidy = |x: &str| {
        x.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_uppercase()
    };
    let want = tidy(&s.setup_code()?);
    if !plenty_crypto::encoding::same(tidy(&given).as_bytes(), want.as_bytes()) {
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, c.home, None, true);
        }
        return Err(HttpError::new(403, "setupCode", "That setup code isn't right. It's in the server's log (in Dockge: the container's log), or set PLENTY_SETUP_CODE."));
    }
    let pass = crate::jsstr::js_string(c.body.get("passphrase"));
    if let Some(p) = crate::pass::problem(&pass) {
        return Err(HttpError::new(400, "passphrase", p));
    }
    let house_given = c
        .body
        .get("houseName")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(json!("Home"));
    let name = clean_name(Some(&house_given), "household name")?;
    let you = clean_name(c.body.get("yourName"), "name")?;
    // 0.36.0: the household's region, from set-up's first step (K24); checked before anything is kept
    let region = crate::household::region_in(&c.body)?;
    // 0.21.0: the apps picked on the setup page; left out altogether (a script, a test): every app but Restock
    let on: Vec<&str> = match c.body.get("apps").and_then(Value::as_array) {
        Some(list) => list
            .iter()
            .filter_map(Value::as_str)
            .filter(|k| app_of(k).is_some())
            .collect(),
        None => APPS
            .iter()
            .map(|a| a.key)
            .filter(|k| *k != "restock")
            .collect(),
    };
    let mut apps = Map::new();
    for k in on {
        apps.insert(k.to_string(), Value::Bool(true));
    }
    s.meta_set(
        "house",
        &json!({ "name": name, "home": null, "away": null, "made": now, "backups": { "keepMonths": 3 }, "ha": null, "apps": Value::Object(apps) }),
    )?;
    let mut p = s
        .add_person(&you, true)?
        .ok_or_else(crate::error::server_error)?;
    s.set_pass(&p.id, &crate::pass::hash(&pass))?;
    // 0.36.0: the answer says the passphrase is set (it said false until a sign-in)
    p.has_pass = true;
    if let Some(r) = region {
        s.meta_set("household", &json!({ "region": r }))?;
    }
    crate::web::learn_address(c, &s)?;
    crate::restock::apply_later(&c.app);
    s.note("set-up", &json!({ "by": p.id }))?;
    crate::web::new_session(c, &s, &p.id)?;
    // 0.36.0 (SEC-03): where the data key is, for the page to say
    let key_file = s.key_file.as_ref().map(|f| f.display().to_string());
    json(json!({ "ok": true, "house": name, "person": p.out(), "dataKey": key_file }))
}

/// `POST /api/v1/web/login`: an admin signs in with their name and passphrase.
pub fn login(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let h = s.house()?;
    crate::web::same_origin(c, h.as_ref())?;
    if h.is_none() {
        return Err(not_set_up());
    }
    let now = app.clock.now();
    let given = crate::jsstr::js_string(c.body.get("name"));
    let account = crate::jsstr::js_slice(crate::jsstr::js_trim(&given), 200);
    {
        let b = app
            .brakes
            .lock()
            .map_err(|_| crate::error::server_error())?;
        b.slow_down(now, &c.ip, c.home, Some(&account), false)?;
    }
    let who = s.person_by_name(&given)?;
    let pass = crate::jsstr::js_string(c.body.get("passphrase"));
    let stored = who
        .as_ref()
        .and_then(|(_, p)| p.clone())
        .unwrap_or_else(|| DUMMY_HASH.clone());
    let matches = crate::pass::check(&pass, &stored);
    let ok = matches
        && who
            .as_ref()
            .is_some_and(|(p, pass)| pass.is_some() && p.admin);
    let Some((who, _)) = who.filter(|_| ok) else {
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, c.home, Some(&account), false);
        }
        s.note("sign-in-failed", &json!({ "ip": c.ip }))?;
        return Err(HttpError::new(
            401,
            "passphrase",
            "That name and passphrase don't match an admin on this server.",
        ));
    };
    if let Ok(mut b) = app.brakes.lock() {
        b.clear(&c.ip);
    }
    crate::web::learn_address(c, &s)?;
    if crate::web::two_step_needed(s.house()?.as_ref(), c.home) {
        // two-step sign-in: a yes in the Plenty Connect app first (the page waits on /web/login/wait)
        let t = crate::signin::start(c, &mut s, &who.id)?;
        return json(json!({ "twoStep": t }));
    }
    crate::web::new_session(c, &s, &who.id)?;
    s.note("signed-in", &json!({ "ip": c.ip, "person": who.id }))?;
    let me = s.person(&who.id)?.ok_or_else(crate::error::server_error)?;
    json(json!({ "ok": true, "person": me.out() }))
}

/// Runs `f` all or nothing (`S.tx`).
fn tx<T>(
    s: &mut Store,
    f: impl FnOnce(&mut Store) -> Result<T, HttpError>,
) -> Result<T, HttpError> {
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    match f(s) {
        Ok(v) => {
            s.db.execute_batch("COMMIT")?;
            Ok(v)
        }
        Err(e) => {
            let _ = s.db.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

fn code_problem() -> HttpError {
    HttpError::new(
        403,
        "code",
        "That code has run out or was already used. Show a new QR code on the server's web page.",
    )
}

/// `POST /api/v1/join`: a phone joins with a code (over the encrypted link).
pub fn join(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let Some(h) = s.house()? else {
        return Err(not_set_up());
    };
    if c.require_box && !c.boxed {
        return Err(HttpError::new(400, "box", crate::api::NEED_BOX));
    }
    let now = app.clock.now();
    {
        let b = app
            .brakes
            .lock()
            .map_err(|_| crate::error::server_error())?;
        b.slow_down(now, &c.ip, crate::net::is_home_address(&c.ip), None, false)?;
    }
    let code = crate::jsstr::js_string(c.body.get("code"));
    let Some((inv_person, _)) = s.peek_invite(&code)? else {
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, crate::net::is_home_address(&c.ip), None, false);
        }
        return Err(code_problem());
    };
    let dev = c.body.get("device").cloned().unwrap_or_else(|| json!({}));
    let pub_key = crate::jsstr::js_string(dev.get("pub"));
    check_public_key(&pub_key)?;
    let dev_name = clean_name(dev.get("name"), "phone name")?;
    let app_key = crate::jsstr::js_string(dev.get("app"));
    let for_restock = entry_for(&app_key).is_some_and(|e| e.key == "restock");
    if for_restock {
        // 0.30.0: Restock follows the same rule as every app: off stays off; undecided is switched on by joining
        match crate::apps::state(Some(&h), "restock") {
            Some(false) => {
                return Err(HttpError::new(
                    403,
                    "app-off",
                    crate::apps::off_words("Restock"),
                ));
            }
            Some(true) => {}
            None => {
                crate::apps::switch_on(&mut s, "restock", None)?;
                drop(s);
                crate::restock::apply(&app);
                s = app.store()?;
            }
        }
        if !crate::restock::running(&app) {
            return Err(HttpError::new(
                409,
                "no-restock",
                "Restock isn't running on your Plenty Connect server. An admin can check its page.",
            ));
        }
    }
    let server_id = s.server_id.clone();
    let body = c.body.clone();
    let mut is_new = false;
    let (person_id, d, back, replaced) = tx(&mut s, |s| {
        let mut person = match &inv_person {
            Some(pid) => Some(s.person(pid)?.ok_or_else(|| {
                HttpError::new(
                    403,
                    "code",
                    "The person that code was made for isn't on this server any more.",
                )
            })?),
            None => None,
        };
        // 0.36.8: an invite or welcome-pack link for someone removed is refused, whenever it was made (only an
        // admin's own QR code from the recycle bin brings them back)
        if person.as_ref().is_some_and(|p| p.gone.is_some()) && crate::invites::is_link(s, &code)? {
            return Err(HttpError::new(
                403,
                "code",
                "The person that link was made for isn't on this server any more.",
            ));
        }
        if let Some(p) = person.as_ref().filter(|p| p.gone.is_some()) {
            s.bring_back(&p.id)?;
            s.note(
                "person-back",
                &json!({ "person": p.id, "by": "joined again" }),
            )?;
        }
        if person.is_none() {
            let name = unique_name(s, clean_name(body.get("name"), "name")?, None)?;
            person = s.add_person(&name, false)?;
            is_new = true;
        }
        let person = person.ok_or_else(crate::error::server_error)?;
        let app = Some(crate::jsstr::js_slice(&app_key, 40)).filter(|a| !a.is_empty());
        let version = Some(crate::jsstr::js_slice(
            &crate::jsstr::js_string(dev.get("version")),
            20,
        ))
        .filter(|v| !v.is_empty());
        let install = install_of(dev.get("install"));
        let grp = group_of(&server_id, dev.get("group"));
        let back = s.revive_device(
            &person.id,
            app.as_deref(),
            grp.as_deref(),
            &pub_key,
            install.as_deref(),
        )?;
        let d = match &back {
            Some(d) => {
                s.touch_device(&d.id, None, app.as_deref(), version.as_deref(), None, None)?;
                d.clone()
            }
            None => s
                .add_device(
                    &person.id,
                    &dev_name,
                    &pub_key,
                    app.as_deref(),
                    version.as_deref(),
                    grp.as_deref(),
                    install.as_deref(),
                )?
                .ok_or_else(crate::error::server_error)?,
        };
        if !s.use_invite(&code, &d.id)? {
            return Err(HttpError::new(
                403,
                "code",
                "That code was just used by another phone. Show a new QR code.",
            ));
        }
        let replaced = if back.is_none() && install.is_some() {
            s.replace_devices(&d.id)?
        } else {
            Vec::new()
        };
        Ok((person.id, d, back.is_some(), replaced))
    })?;
    // 0.36.2 (K13): an invite link is used now, and someone new gets its role
    crate::invites::used(&s, &code, &person_id, is_new, now)?;
    if is_new {
        crate::ha::person_added(&s, &person_id)?;
    }
    let mut detail = json!({ "device": d.id, "person": person_id, "ip": c.ip });
    if !replaced.is_empty() {
        crate::json::set(&mut detail, "replaced", json!(replaced));
    }
    s.note(
        if back {
            "phone-rejoined"
        } else {
            "phone-joined"
        },
        &detail,
    )?;
    // 0.36.0 (PRIV-02): a person is told about every phone joined in their name: theirs sync now, and see it in
    // GET /api/v1/mine/phones
    if !is_new {
        crate::push::changed(&app, &s, &d.id);
    }
    // 0.22.0: a Restock joins the Restock inside with a code made here, or comes off again (nothing half-joined)
    let mut restock_out = None;
    if for_restock {
        drop(s);
        let code = crate::restock::join_code(&app, &d.name, &d.id, back);
        s = app.store()?;
        match code {
            Ok(code) => restock_out = Some(json!({ "code": code })),
            Err(e) => {
                s.remove_device(&d.id)?;
                return Err(e);
            }
        }
    }
    let person = s
        .person(&person_id)?
        .ok_or_else(crate::error::server_error)?;
    let mut out = json!({
        "ok": true,
        "serverId": s.server_id,
        "deviceId": d.id,
        "deviceName": d.name,
        "person": person.out(),
        "house": house_name(&h),
        "addresses": addresses(Some(&h)),
        "box": s.box_key.pub_b64u,
        "restore": s.restore_out(&d.id)?,
    });
    if let Some(r) = restock_out {
        crate::json::set(&mut out, "restock", r);
    }
    json(out)
}

/// A phone's public key as it joins: P-256 SPKI, base64url (`checkPublicKey`).
pub fn check_public_key(pub_key: &str) -> Result<(), HttpError> {
    let ok = plenty_crypto::encoding::unb64u(pub_key)
        .ok()
        .is_some_and(|spki| plenty_crypto::keys::public_from_spki(&spki).is_ok());
    if ok {
        Ok(())
    } else {
        Err(HttpError::new(
            400,
            "key",
            "That phone's key isn't one Plenty Connect can use.",
        ))
    }
}

/// `POST /api/v1/join/preview`: what a code is for, without using it up.
pub fn preview(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let Some(h) = s.house()? else {
        return Err(not_set_up());
    };
    if c.require_box && !c.boxed {
        return Err(HttpError::new(400, "box", crate::api::NEED_BOX));
    }
    let now = app.clock.now();
    {
        let b = app
            .brakes
            .lock()
            .map_err(|_| crate::error::server_error())?;
        b.slow_down(now, &c.ip, crate::net::is_home_address(&c.ip), None, false)?;
    }
    let code = crate::jsstr::js_string(c.body.get("code"));
    let Some((person, expires)) = s.peek_invite(&code)? else {
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, crate::net::is_home_address(&c.ip), None, false);
        }
        return Err(code_problem());
    };
    let p = match person {
        Some(id) => s
            .person(&id)?
            .map(|p| json!({ "name": p.name }))
            .unwrap_or(Value::Null),
        None => Value::Null,
    };
    json(
        json!({ "house": house_name(&h), "person": p, "addresses": addresses(Some(&h)), "expires": expires }),
    )
}

/// `GET /api/v1/hello`: what a phone learns each time it starts.
pub fn hello(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let mut s = app.store()?;
    let h = s.house()?.ok_or_else(not_set_up)?;
    let app_q = c.q("app").filter(|x| !x.is_empty()).map(str::to_string);
    let version_q = c.q("version").filter(|x| !x.is_empty()).map(str::to_string);
    let grp = group_of(&s.server_id, c.q("group").map(|g| json!(g)).as_ref());
    s.touch_device(
        &dev.id,
        None,
        app_q.as_deref(),
        version_q.as_deref(),
        None,
        grp.as_deref(),
    )?;
    let full = s.device_full(&dev.id)?;
    if let Some(install) = install_of(c.q("install").map(|i| json!(i)).as_ref()) {
        if full.as_ref().is_some_and(|d| d.install.is_none()) {
            s.set_install(&dev.id, &install)?;
            let replaced = s.replace_devices(&dev.id)?;
            if !replaced.is_empty() {
                s.note(
                    "phone-replaced",
                    &json!({ "device": dev.id, "replaced": replaced }),
                )?;
            }
        }
    }
    let me = s.device_full(&dev.id)?;
    let person = s
        .person(&dev.person)?
        .map(|p| p.out())
        .unwrap_or(Value::Null);
    let reports = app.reports.lock().map(|r| r.clone()).unwrap_or_default();
    let same: Vec<Value> = s
        .same_device(&dev.id)?
        .iter()
        .map(|d| {
            let r = reports.get(&d.id).copied().unwrap_or_default();
            json!({ "app": d.app, "version": d.version, "synced": d.synced, "got": r.got, "sent": r.sent, "refused": r.refused })
        })
        .collect();
    // 0.36.2 (K14): a guest sees only themselves, who made them a guest and the owners of what they were given
    let seen = crate::guests::people_seen(&s, &dev.person)?;
    let people: Vec<Value> = s
        .people()?
        .iter()
        .filter(|p| p.gone.is_none() && crate::guests::shown(seen.as_deref(), &p.id))
        .map(|p| p.out())
        .collect();
    let maps = s
        .meta_get("maps")?
        .unwrap_or_else(|| json!({ "regions": {}, "preferServer": true }));
    let prefer = maps
        .get("preferServer")
        .cloned()
        .unwrap_or(Value::Bool(false));
    let mut limits = json!({ "maxBytes": 2 * GB, "perPersonBytes": 10 * GB });
    if let Some(p) = h.get("parcels").and_then(Value::as_object) {
        for (k, v) in p {
            crate::json::set(&mut limits, k, v.clone());
        }
    }
    let apps: Map<String, Value> = APPS
        .iter()
        .map(|a| (a.key.to_string(), Value::Bool(is_on(Some(&h), a.key))))
        .collect();
    // Home Assistant for this person: connected, and the lists that are on
    let ha_st = crate::ha::status(&s)?;
    let ha_hello = if ha_st.get("connected") == Some(&Value::Bool(true))
        && crate::ha::can_use(&s, &dev.person)?
    {
        let lists: Vec<Value> = ha_st
            .get("lists")
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .filter(|x| x.get("on").is_some_and(crate::web::truthy))
                    .map(|x| json!({ "entity": x.get("entity"), "name": x.get("name") }))
                    .collect()
            })
            .unwrap_or_default();
        json!({ "connected": true, "lists": lists, "tags": crate::ha::tags_allowed(&s)? })
    } else {
        json!({ "connected": false })
    };
    let signing = json!({ "versions": if app.auth.allow_v1 { json!([1, 2]) } else { json!([2]) }, "yours": if dev.sig.is_some_and(|x| x >= 2) { 2 } else { 1 } });
    json(json!({
        "serverId": s.server_id,
        "version": crate::VERSION,
        "box": s.box_key.pub_b64u,
        "house": house_name(&h),
        "you": {
            "device": dev.id,
            "prefix": prefix_of(&dev.id),
            "deviceName": me.map_or(Value::Null, |d| Value::String(d.name)),
            "person": person,
            "apps": same,
            "role": crate::roles::of_id(&s, &dev.person)?,
            "pack": crate::pack::of(&s, &dev.person)?,
        },
        "household": crate::household::for_phones(&s)?,
        "restore": s.restore_out(&dev.id)?,
        "people": people,
        "addresses": addresses(Some(&h)),
        "rev": s.rev()?,
        "collections": COLLECTIONS.as_slice(),
        "backups": h.get("backups").cloned().unwrap_or(Value::Null),
        "homeAssistant": ha_hello,
        "maps": { "preferServer": prefer },
        "signing": signing,
        "features": FEATURES.as_slice(),
        "apps": Value::Object(apps),
        "limits": { "parcels": limits, "brake": crate::brake::hello(&s)? },
    }))
}

/// `POST /api/v1/join-codes`: joining once gives the phone's other Plenty apps their own codes (up to 40).
pub fn join_codes(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let mut s = app.store()?;
    let wanted: Vec<String> = c
        .body
        .get("apps")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|x| crate::jsstr::js_string(Some(x)))
                .filter(|x| {
                    let mut ch = x.chars();
                    ch.next().is_some_and(|f| f.is_ascii_lowercase())
                        && (3..=81).contains(&x.len())
                        && x.chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.')
                })
                .take(40)
                .collect()
        })
        .unwrap_or_default();
    if wanted.is_empty() {
        return Err(HttpError::new(
            400,
            "apps",
            "Say which apps to make codes for.",
        ));
    }
    let h = s.house()?;
    let mut codes = Map::new();
    for a in &wanted {
        let code = b64u(&plenty_crypto::keys::random_bytes(18));
        s.add_invite(&code, Some(&dev.person), 5 * 60_000)?;
        codes.insert(a.clone(), Value::String(join_link(&s, h.as_ref(), &code)));
    }
    s.note(
        "join-codes",
        &json!({ "device": dev.id, "apps": wanted.len() }),
    )?;
    json(json!({ "codes": Value::Object(codes) }))
}

/// `POST /api/v1/leave`: this app, every app on this phone (all), or the server altogether (everywhere).
pub fn leave(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let mut s = app.store()?;
    if c.body.get("everywhere") == Some(&Value::Bool(true)) {
        let person = s.person(&dev.person)?;
        if person.is_some_and(|p| p.admin) && s.admins()?.len() <= 1 {
            return Err(HttpError::new(409, "last-admin", "You're the only admin. Make someone else an admin first, so someone can still look after the server."));
        }
        let delete_at = (c.body.get("deleteData") == Some(&Value::Bool(true)))
            .then(|| app.clock.now() + LEAVE_DAYS * 86_400_000);
        s.set_gone(&dev.person, delete_at)?;
        // 0.36.8: their invite and welcome-pack links still waiting end with them
        crate::invites::person_gone(&mut s, &dev.person, app.clock.now())?;
        crate::ha::person_removed(&s, &dev.person)?;
        s.note(
            "person-left",
            &json!({ "person": dev.person, "device": dev.id, "deleteAt": delete_at }),
        )?;
        return json(json!({ "ok": true, "deleteAt": delete_at }));
    }
    let which = if c.body.get("all") == Some(&Value::Bool(true)) {
        s.same_device(&dev.id)?
    } else {
        s.device_full(&dev.id)?.into_iter().collect()
    };
    for d in &which {
        s.remove_device(&d.id)?;
    }
    s.note(
        "phone-left",
        &json!({ "device": dev.id, "apps": which.len() }),
    )?;
    json(json!({ "ok": true, "left": which.iter().map(|d| d.app.clone()).collect::<Vec<_>>() }))
}

/// `POST /api/v1/web/invite`: a join code (and its QR link), for someone or for someone new.
pub fn invite(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let wanted = c
        .body
        .get("person")
        .filter(|v| crate::web::truthy(v))
        .map(|v| crate::jsstr::js_string(Some(v)));
    let person =
        match &wanted {
            Some(id) => Some(s.person(id)?.ok_or_else(|| {
                HttpError::new(400, "person", "That person isn't on this server.")
            })?),
            None => None,
        };
    let h = s.house()?;
    let a = addresses(h.as_ref());
    if a.get("home").is_none_or(Value::is_null) && a.get("away").is_none_or(Value::is_null) {
        return Err(HttpError::new(409, "address", "Add the server's address at home or away from home first, so phones know where to find it."));
    }
    let code = b64u(&plenty_crypto::keys::random_bytes(18));
    s.add_invite(&code, person.as_ref().map(|p| p.id.as_str()), INVITE_TTL)?;
    json(json!({
        "code": code,
        "link": join_link(&s, h.as_ref(), &code),
        "expires": app.clock.now() + INVITE_TTL,
        "addresses": a,
        "person": person.map_or(Value::Null, |p| p.out()),
    }))
}

/// A home certificate fingerprint that isn't one (0.36.0, SEC-09).
const NOT_CERT: &str = "That isn't a SHA-256 fingerprint: 64 letters and numbers, colons allowed.";

/// `PUT /api/v1/web/addresses`: the server's address at home and away, and (0.36.0, SEC-09) `homeCert`, the home
/// server's own certificate fingerprint, which join links carry as `t`.
pub fn set_addresses(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let home = crate::addr::clean_address(&crate::jsstr::js_string(c.body.get("home")), false);
    let away = crate::addr::clean_address(&crate::jsstr::js_string(c.body.get("away")), true);
    let home = home.map_err(|e| HttpError::new(400, "home", e))?;
    let away = away.map_err(|e| HttpError::new(400, "away", e))?;
    let mut h = s.house()?.ok_or_else(not_set_up)?;
    // 0.36.0 (SEC-09): the home server's certificate fingerprint, kept as it is unless sent ("" takes it off)
    if let Some(given) = c.body.get("homeCert") {
        let given = crate::jsstr::js_string(Some(given));
        let cert = match crate::web::cert_fingerprint(&given) {
            Some(fp) => Value::String(fp),
            None if given.trim().is_empty() => Value::Null,
            None => return Err(HttpError::new(400, "homeCert", NOT_CERT)),
        };
        crate::json::set(&mut h, "homeCert", cert);
    }
    crate::json::set(&mut h, "home", home.map_or(Value::Null, Value::String));
    crate::json::set(&mut h, "away", away.map_or(Value::Null, Value::String));
    s.meta_set("house", &h)?;
    // (Restock inside learns them too: step 13)
    crate::restock::sync_addresses_later(&c.app);
    json(json!({ "ok": true, "addresses": addresses(Some(&h)) }))
}

/// `POST /api/v1/recover`: a new passphrase with the recovery code from the server's log.
pub fn recover(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    crate::web::same_origin(c, s.house()?.as_ref())?;
    if s.house()?.is_none() {
        return Err(not_set_up());
    }
    let now = app.clock.now();
    {
        let b = app
            .brakes
            .lock()
            .map_err(|_| crate::error::server_error())?;
        b.slow_down(now, &c.ip, c.home, None, true)?;
    }
    if !app.recovering() {
        return Err(HttpError::new(409, "not-recovering", "There's no recovery code waiting. Run: docker exec plenty-connect touch /data/reset-passphrase (the code appears in the log within a minute)."));
    }
    let code = crate::jsstr::js_string(c.body.get("recoveryCode"));
    if !app.use_recovery(&code, true) {
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, c.home, None, true);
        }
        s.note("recovery-refused", &json!({ "ip": c.ip }))?;
        return Err(HttpError::new(
            403,
            "recoveryCode",
            "That recovery code isn't right, or it was used already. It's in the server's log.",
        ));
    }
    let pass = crate::jsstr::js_string(c.body.get("passphrase"));
    if let Some(p) = crate::pass::problem(&pass) {
        return Err(HttpError::new(400, "passphrase", p));
    }
    let who = s
        .person_by_name(&crate::jsstr::js_string(c.body.get("name")))?
        .map(|(p, _)| p)
        .filter(|p| p.gone.is_none());
    let Some(who) = who else {
        return Err(HttpError::new(404, "name", "There's nobody on this server with that name. Use the name on the web page's Users tab."));
    };
    app.use_recovery(&code, false);
    s.set_pass(&who.id, &crate::pass::hash(&pass))?;
    if !who.admin {
        s.set_admin(&who.id, true)?;
    }
    s.db.execute_batch("DELETE FROM sessions")?;
    let off = c.body.get("twoStepOff") == Some(&Value::Bool(true));
    if off {
        let mut h = s.house()?.ok_or_else(crate::error::server_error)?;
        let t = h.get("twoStep").cloned().unwrap_or(json!({}));
        let truthy = |v: Option<&Value>| v.is_some_and(crate::web::truthy);
        let next = json!({ "on": false, "home": truthy(t.get("home")), "away": t.get("away") != Some(&Value::Bool(false)) });
        crate::json::set(&mut h, "twoStep", next);
        s.meta_set("house", &h)?;
    }
    if let Ok(mut b) = app.brakes.lock() {
        b.clear(&c.ip);
    }
    s.note(
        "recovered",
        &json!({ "person": who.id, "ip": c.ip, "twoStepOff": off }),
    )?;
    crate::web::new_session(c, &s, &who.id)?;
    let me = s.person(&who.id)?.map_or(Value::Null, |p| p.out());
    json(json!({ "ok": true, "person": me }))
}
