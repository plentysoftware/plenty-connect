//! The web page's household, people and phones (`src/api.mjs`: logout, overview, apps, two-step, sign-in from away,
//! phones, people, users, devices, the recycle bin, your passphrase).

use crate::api::{Answer, Ctx};
use crate::apps::{app_of, entry_for, is_on, APPS};
use crate::error::{server_error, HttpError};
use crate::people::{prefix_of, DeviceRow, Person};
use crate::store::Store;
use crate::web::{addresses, clean_name, COOKIE};
use serde_json::{json, Map, Value};

const LEAVE_DAYS: i64 = 30;

/// Every collection and what people call it (`COLLECTIONS`, in order).
pub const COLLECTION_NAMES: [(&str, &str); 36] = [
    ("contacts", "Contacts"),
    ("calls", "Call history"),
    ("messages", "Messages"),
    ("calendars", "Calendars"),
    ("events", "Calendar events"),
    ("notes", "Notes"),
    ("todo", "To-do lists"),
    ("places", "Saved places and lists"),
    ("tracks", "Tracks"),
    ("settings", "Settings and colours"),
    ("alarms", "Alarms, timers, world clocks and Clock settings"),
    ("recordings", "Voice recordings"),
    ("wallet", "Wallet cards, passes and tickets"),
    ("recipes", "Recipes"),
    ("mealplan", "Meal plan"),
    ("warranties", "Warranties, their receipts and claims"),
    (
        "photoshares",
        "Photos sent to family (until they have them)",
    ),
    ("planthomes", "Plant homes and spots"),
    ("plants", "Plants and their care journals"),
    ("weather", "Weather places and settings"),
    ("mailsettings", "Mail settings backups (locked)"),
    (
        "budget",
        "Budget: accounts, entries, plans, bills, goals and receipt items",
    ),
    (
        "pricetracker",
        "Prices being watched, price history and Price Tracker settings",
    ),
    ("shifts", "Saved shifts (Calendar)"),
    (
        "littlejoey",
        "Little Joey: children, entries, timers and family notes",
    ),
    (
        "bookmarks",
        "Links, folders, the reading list and Rules (Bookmarks)",
    ),
    (
        "codes",
        "Code Scanner: scanned and made codes, folders, styles and count lists",
    ),
    (
        "news",
        "News: feeds, folders, what's read, liked and saved stories",
    ),
    (
        "refuel",
        "Refuel: cars, saved stations and chargers, discounts, alerts and fill-ups",
    ),
    (
        "health",
        "Health: food, water, workouts, sleep, weight, fasts and goals",
    ),
    ("cycle", "Health: the cycle"),
    (
        "find",
        "Find: where people are, history, places, drives and alerts",
    ),
    ("scam-reports", "Your own scam reports (Talk)"),
    ("talk-extras", "Talk: colours and call notes"),
    ("scam-list", "The household's scam list (Talk)"),
    ("mycard", "Your card for the household (Talk)"),
];

/// An app's name from its key or whole id (`appNameOf`).
pub fn app_name_of(k: Option<&str>) -> Value {
    let Some(raw) = k.filter(|k| !k.is_empty()) else {
        return Value::Null;
    };
    let key = raw.strip_prefix("org.plentysoftware.").unwrap_or(raw);
    let key = key.strip_suffix(".debug").unwrap_or(key);
    let name = match key {
        "talk" => "Plenty Talk",
        "phone" => "Plenty Phone",
        "messages" => "Plenty Messages",
        "contacts" => "Plenty Contacts",
        "calendar" => "Plenty Calendar",
        "notes" => "Plenty Notes",
        "todo" => "Plenty To Do",
        "connect" => "Plenty Connect",
        "clock" => "Plenty Clock",
        "recorder" => "Plenty Voice Recorder",
        "wallet" => "Plenty Wallet",
        "music" => "Plenty Music",
        "recipes" => "Plenty Recipes",
        "files" => "Plenty Files",
        "maps" => "Plenty Maps",
        "warranty" => "Plenty Warranty",
        "gallery" => "Plenty Gallery",
        "plants" => "Plenty Plants",
        "weather" => "Plenty Weather",
        "mail" => "Plenty Mail",
        "calculator" => "Plenty Calculator",
        "budget" => "Plenty Budget",
        "pricetracker" => "Plenty Price Tracker",
        "littlejoey" => "Little Joey",
        "bookmarks" => "Plenty Bookmarks",
        "codescanner" => "Plenty Code Scanner",
        "news" => "Plenty News",
        "refuel" => "Plenty Refuel",
        "health" => "Plenty Health",
        "find" => "Plenty Find",
        _ => return Value::String(raw.to_string()),
    };
    Value::String(name.into())
}

fn json(v: Value) -> Result<Answer, HttpError> {
    Ok(Answer::Json(v))
}

fn me(c: &Ctx) -> Result<Person, HttpError> {
    c.me.clone().ok_or_else(server_error)
}

/// `deviceOut`.
fn device_out(d: &DeviceRow) -> Value {
    let device = match &d.grp {
        Some(g) => format!("grp_{}", g.chars().take(12).collect::<String>()),
        None => d.id.clone(),
    };
    json!({ "id": d.id, "name": d.name, "person": d.person, "app": d.app, "version": d.version, "apps": d.apps, "added": d.added, "seen": d.seen, "synced": d.synced, "removed": d.removed, "device": device })
}

fn names(s: &Store) -> Result<Map<String, Value>, HttpError> {
    Ok(s.people()?
        .into_iter()
        .map(|p| (p.id, Value::String(p.name)))
        .collect())
}

fn max_or_null(xs: impl Iterator<Item = Option<i64>>) -> Value {
    let m = xs.map(|x| x.unwrap_or(0)).fold(0, i64::max);
    if m == 0 {
        Value::Null
    } else {
        json!(m)
    }
}

/// Each app, whether it's on, and the devices syncing it (`appsOut`).
fn apps_out(c: &Ctx, s: &Store) -> Result<Value, HttpError> {
    let devs = s.devices(false)?;
    let house = s.house()?;
    let n = names(s)?;
    let wanted = c.app.wanted.lock().map(|w| w.clone()).unwrap_or_default();
    let list: Vec<Value> = APPS
        .iter()
        .map(|a| {
            let mine: Vec<&DeviceRow> = devs.iter().filter(|d| d.app.as_deref().and_then(entry_for).is_some_and(|e| e.key == a.key)).collect();
            let on = is_on(house.as_ref(), a.key);
            let w = if on { Value::Null } else { wanted.get(a.key).map_or(Value::Null, |(name, at)| json!({ "name": name, "at": at })) };
            json!({
                "key": a.key,
                "name": a.name,
                "syncs": a.syncs,
                "on": on,
                "colls": a.colls,
                "synced": max_or_null(mine.iter().map(|d| d.synced)),
                "devices": mine.iter().map(|d| json!({ "name": d.name, "person": n.get(&d.person).cloned().unwrap_or(json!("Someone")), "app": app_name_of(d.app.as_deref()), "synced": d.synced })).collect::<Vec<_>>(),
                "wanted": w,
            })
        })
        .collect();
    Ok(Value::Array(list))
}

/// Everyone in the recycle bin (`removedOut`).
fn removed_out(s: &Store) -> Result<Value, HttpError> {
    let mut out = Vec::new();
    for p in s.people()?.into_iter().filter(|p| p.gone.is_some()) {
        let mut o = p.out();
        crate::json::set(&mut o, "records", json!(s.owned_count(&p.id)?));
        out.push(o);
    }
    Ok(Value::Array(out))
}

/// Each phone once, with its Plenty apps (`devicesOf`).
fn devices_of(s: &Store, person: &str, here: Option<&str>) -> Result<Value, HttpError> {
    let here_grp = match here {
        Some(h) => s.device_full(h)?.and_then(|d| d.grp),
        None => None,
    };
    let mut keys: Vec<String> = Vec::new();
    let mut groups: Map<String, Value> = Map::new();
    for d in s.devices(false)?.into_iter().filter(|x| x.person == person) {
        let k = d.grp.clone().unwrap_or_else(|| d.id.clone());
        if !groups.contains_key(&k) {
            keys.push(k.clone());
            groups.insert(k.clone(), json!({ "id": d.id, "name": d.name, "added": d.added, "seen": d.seen, "synced": d.synced, "here": false, "apps": [] }));
        }
        if let Some(g) = groups.get_mut(&k) {
            if here.is_some_and(|h| d.id == h || (here_grp.is_some() && d.grp == here_grp)) {
                crate::json::set(g, "here", Value::Bool(true));
            }
            let seen = g
                .get("seen")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .max(d.seen.unwrap_or(0));
            let synced = g
                .get("synced")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .max(d.synced.unwrap_or(0));
            crate::json::set(g, "seen", if seen == 0 { Value::Null } else { json!(seen) });
            crate::json::set(
                g,
                "synced",
                if synced == 0 {
                    Value::Null
                } else {
                    json!(synced)
                },
            );
            if let Some(apps) = g.get_mut("apps").and_then(Value::as_array_mut) {
                apps.push(json!({ "device": d.id, "app": d.app, "version": d.version, "synced": d.synced, "seen": d.seen, "added": d.added }));
            }
        }
    }
    Ok(Value::Array(
        keys.iter().filter_map(|k| groups.get(k).cloned()).collect(),
    ))
}

/// The Plenty Connect apps of a person, where they say yes to a sign-in (`two.phonesOf`).
pub fn two_step_phones(s: &Store, person: &str) -> Result<usize, HttpError> {
    Ok(s.devices(false)?
        .iter()
        .filter(|d| d.person == person && d.app.as_deref() == Some("connect"))
        .count())
}

/// `POST /api/v1/web/logout`.
pub fn logout(c: &mut Ctx) -> Result<Answer, HttpError> {
    if let Some(t) = &c.token {
        c.app.store()?.drop_session(t)?;
    }
    c.set_header(
        "set-cookie",
        format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0"),
    );
    json(json!({ "ok": true }))
}

/// `GET /api/v1/web/overview`: the web page's first look.
pub fn overview(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let me = me(c)?;
    let h = s.house()?.ok_or_else(server_error)?;
    let devices = s.devices(false)?;
    let mut counts = Map::new();
    for (coll, _, n) in s.counts()? {
        let cur = counts.get(&coll).and_then(Value::as_i64).unwrap_or(0);
        counts.insert(coll, json!(cur + n));
    }
    let active: Vec<Person> = s
        .people()?
        .into_iter()
        .filter(|p| p.gone.is_none())
        .collect();
    let here = c.dev.as_ref().map(|d| d.id.clone());
    let mut users = Vec::new();
    for p in &active {
        let mut o = p.out();
        crate::json::set(&mut o, "devices", devices_of(&s, &p.id, here.as_deref())?);
        users.push(o);
    }
    let mut storage = s.storage()?;
    crate::json::set(&mut storage, "maps", json!(maps_size(&s)));
    let collections: Map<String, Value> = COLLECTION_NAMES
        .iter()
        .map(|(k, v)| ((*k).to_string(), Value::String((*v).to_string())))
        .collect();
    // which devices sync each collection, each device once (`usingOf`)
    let n = names(&s)?;
    let mut using: Map<String, Value> = Map::new();
    let mut seen: Vec<String> = Vec::new();
    for d in &devices {
        for coll in s.device_colls(&d.id)? {
            let k = format!("{coll}\n{}", d.grp.clone().unwrap_or_else(|| d.id.clone()));
            if seen.contains(&k) {
                continue;
            }
            seen.push(k);
            let entry = json!({ "name": d.name, "person": n.get(&d.person).cloned().unwrap_or(json!("Someone")), "app": app_name_of(d.app.as_deref()) });
            match using.get_mut(&coll).and_then(Value::as_array_mut) {
                Some(list) => list.push(entry),
                None => {
                    using.insert(coll, json!([entry]));
                }
            }
        }
    }
    let t = h.get("twoStep");
    let truthy = |v: Option<&Value>| v.is_some_and(crate::web::truthy);
    let mut admins_without = Vec::new();
    for p in active.iter().filter(|p| p.admin) {
        if two_step_phones(&s, &p.id)? == 0 {
            admins_without.push(p.name.clone());
        }
    }
    json(json!({
        "house": h.get("name").cloned().unwrap_or(Value::Null),
        // 0.36.7 (A14): when the household was set up, so Settings › Set-up, rerun can mark what came since
        "made": h.get("made").cloned().unwrap_or(Value::Null),
        "me": me.out(),
        "version": crate::VERSION,
        "addresses": addresses(Some(&h)),
        "phones": devices.iter().map(device_out).collect::<Vec<_>>(),
        "people": active.iter().map(Person::out).collect::<Vec<_>>(),
        "users": users,
        "removed": removed_out(&s)?,
        "lastSync": max_or_null(devices.iter().map(|d| d.synced)),
        "storage": storage,
        "counts": counts,
        "collections": collections,
        "apps": apps_out(c, &s)?,
        "using": using,
        "backups": h.get("backups").cloned().unwrap_or(Value::Null),
        // 0.36.3 (K3): a friend silent for 14 days whose copy is kept here, or our copy 3 nights behind (Needs you)
        "friends": crate::friend::needs(&s, app.clock.now())?,
        "signInAway": truthy(h.get("signInAway")),
        "twoStep": {
            "on": truthy(t.and_then(|t| t.get("on"))),
            "home": truthy(t.and_then(|t| t.get("home"))),
            "away": t.and_then(|t| t.get("away")) != Some(&Value::Bool(false)),
            "yours": two_step_phones(&s, &me.id)? > 0,
            "adminsWithout": admins_without,
        },
    }))
}

/// The map regions' total size (`maps.list()` summed).
fn maps_size(s: &Store) -> u64 {
    std::fs::read_dir(s.dir.join("maps"))
        .map(|it| {
            it.filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().ends_with(".mwm"))
                .filter_map(|e| e.metadata().ok())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

/// `GET /api/v1/web/apps`.
pub fn apps_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    json(json!({ "apps": apps_out(c, &s)? }))
}

/// `PUT /api/v1/web/apps/<key>`: turns an app on or off.
pub fn apps_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let key = c.m.first().cloned().unwrap_or_default();
    if app_of(&key).is_none() {
        return Err(HttpError::new(
            404,
            "not-found",
            "That isn't an app this server knows.",
        ));
    }
    let Some(on) = c.body.get("on").and_then(Value::as_bool) else {
        return Err(HttpError::new(400, "on", "Turn it on or off."));
    };
    let app = c.app.clone();
    let mut s = app.store()?;
    let mut h = s.house()?.ok_or_else(server_error)?;
    let mut apps = h
        .get("apps")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    apps.insert(key.clone(), Value::Bool(on));
    crate::json::set(&mut h, "apps", Value::Object(apps));
    s.meta_set("house", &h)?;
    if let Ok(mut w) = app.wanted.lock() {
        w.remove(&key);
    }
    if key == "restock" {
        // Restock inside starts or stops to match (`await restock.apply()`)
        drop(s);
        crate::restock::apply(&app);
        s = app.store()?;
    }
    let by = me(c)?.id;
    s.note(
        if on { "app-on" } else { "app-off" },
        &json!({ "app": key, "by": by }),
    )?;
    json(json!({ "apps": apps_out(c, &s)? }))
}

/// `PUT /api/v1/web/two-step`.
pub fn two_step(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = me(c)?;
    let mut h = s.house()?.ok_or_else(server_error)?;
    let t = h.get("twoStep").cloned().unwrap_or(json!({}));
    let truthy = |v: Option<&Value>| v.is_some_and(crate::web::truthy);
    let cur = (
        truthy(t.get("on")),
        truthy(t.get("home")),
        t.get("away") != Some(&Value::Bool(false)),
    );
    let pick = |k: &str, d: bool| match c.body.get(k) {
        Some(v) if !v.is_null() => v == &Value::Bool(true),
        _ => d,
    };
    let want = (pick("on", cur.0), pick("home", cur.1), pick("away", cur.2));
    if want.0 && !cur.0 && two_step_phones(&s, &me.id)? == 0 {
        return Err(HttpError::new(
            409,
            "no-phone",
            "Join the Plenty Connect app on your phone first: it's where you say yes.",
        ));
    }
    if want.0 && !want.1 && !want.2 {
        return Err(HttpError::new(
            400,
            "where",
            "Ask at least one of: away from home, or at home.",
        ));
    }
    let w = json!({ "on": want.0, "home": want.1, "away": want.2 });
    crate::json::set(&mut h, "twoStep", w.clone());
    s.meta_set("house", &h)?;
    if want.0 && !cur.0 {
        if let Some(t) = &c.token {
            s.drop_sessions_except(t)?;
        }
    }
    let mut detail = w.clone();
    crate::json::set(&mut detail, "by", json!(me.id));
    s.note("two-step", &detail)?;
    json(json!({ "ok": true, "twoStep": w }))
}

/// `PUT /api/v1/web/signin-away`.
pub fn signin_away(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let mut h = s.house()?.ok_or_else(server_error)?;
    let on = c.body.get("on") == Some(&Value::Bool(true));
    crate::json::set(&mut h, "signInAway", Value::Bool(on));
    s.meta_set("house", &h)?;
    s.note("signin-away", &json!({ "on": on, "by": me(c)?.id }))?;
    json(json!({ "ok": true, "on": on }))
}

fn need_phone(s: &Store, id: &str, words: &str) -> Result<(), HttpError> {
    if s.device_full(id)?.is_none() {
        return Err(HttpError::new(404, "not-found", words.to_string()));
    }
    Ok(())
}

/// `PATCH /api/v1/web/phones/<id>`: renames one app's entry.
pub fn phone_rename(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let s = c.app.store()?;
    need_phone(&s, &id, "That phone isn't on this server.")?;
    s.rename_device(&id, &clean_name(c.body.get("name"), "phone name")?)?;
    json(json!({ "ok": true }))
}

/// `DELETE /api/v1/web/phones/<id>`.
pub fn phone_remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    need_phone(&s, &id, "That phone isn't on this server.")?;
    s.remove_device(&id)?;
    s.note("phone-removed", &json!({ "device": id }))?;
    json(json!({ "ok": true }))
}

/// `POST /api/v1/web/people`: someone new.
pub fn person_add(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let name = clean_name(c.body.get("name"), "name")?;
    if s.name_taken(&name, None)? {
        return Err(HttpError::new(409, "name-taken", "Someone on this server already has that name (or one that looks the same). Use another, like adding an initial."));
    }
    let p = s.add_person(&name, false)?.ok_or_else(server_error)?;
    crate::ha::person_added(&s, &p.id)?;
    json(json!({ "person": p.out() }))
}

/// A person's Mail settings backups: which phone, when, how many accounts (`mailBackupsOf`).
fn mail_backups_of(s: &Store, person: &str) -> Result<Value, HttpError> {
    let phones = s.devices(true)?;
    let ids: Vec<(String, i64)> = {
        let mut st = s.db.prepare("SELECT id, owner, updated FROM records WHERE coll = 'mailsettings' AND deleted = 0 AND owner = ? ORDER BY updated DESC")?;
        let r = st.query_map(rusqlite::params![person], |r| Ok((r.get(0)?, r.get(2)?)))?;
        r.collect::<rusqlite::Result<_>>()?
    };
    let mut out = Vec::new();
    for (id, updated) in ids {
        let d = s
            .get_record("mailsettings", &id)?
            .and_then(|r| s.read_data(&r))
            .unwrap_or(json!({}));
        let ph = if id.chars().nth(12) == Some('.') {
            phones
                .iter()
                .find(|p| prefix_of(&p.id) == id.chars().take(13).collect::<String>())
        } else {
            None
        };
        let accounts = match d.get("accounts") {
            Some(Value::Array(a)) => json!(a.len()),
            Some(Value::Number(n)) if n.as_i64().is_some() => Value::Number(n.clone()),
            _ => Value::Null,
        };
        let phone = match ph {
            Some(p) => Value::String(p.name.clone()),
            None => d
                .get("device")
                .and_then(Value::as_str)
                .map_or(Value::Null, |x| {
                    Value::String(crate::jsstr::js_slice(x, 60))
                }),
        };
        let at = crate::jsstr::js_number(d.get("at").unwrap_or(&Value::Null));
        let at = if at.is_finite() && at != 0.0 {
            json!(at)
        } else {
            json!(updated)
        };
        out.push(json!({ "id": id, "phone": phone, "at": crate::json::js_numbers(at), "accounts": accounts }));
    }
    Ok(Value::Array(out))
}

/// Who they are on the music servers and how many requests (`musicOf`).
fn music_of(h: Option<&Value>, person: &str) -> Value {
    let m = h.and_then(|h| h.get("music"));
    let servers = m
        .and_then(|m| m.get("servers"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let links: Vec<Value> = servers
        .iter()
        .filter_map(|x| x.get("links").and_then(|l| l.get(person)).filter(|v| crate::web::truthy(v)).map(|l| json!({ "server": x.get("name").cloned().unwrap_or(Value::Null), "user": l.get("name").cloned().unwrap_or(Value::Null) })))
        .collect();
    let requests = m
        .and_then(|m| m.get("requests"))
        .and_then(Value::as_array)
        .map_or(0, |r| {
            r.iter()
                .filter(|x| x.get("person").and_then(Value::as_str) == Some(person))
                .count()
                .min(20)
        });
    json!({ "links": links, "requests": [], "requestCount": requests })
}

/// Files waiting for and from someone, counts and sizes only (`parcels.countsFor`).
fn parcel_counts(s: &Store, person: &str) -> Result<Value, HttpError> {
    let (n, bytes): (i64, i64) = s.db.query_row("SELECT COUNT(*) AS n, COALESCE(SUM(size), 0) AS bytes FROM parcels WHERE to_person = ? AND uploaded IS NOT NULL", rusqlite::params![person], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let sent_bytes = s.parcel_bytes_from(person)?;
    let sent: i64 = s.db.query_row(
        "SELECT COUNT(*) AS c FROM parcels WHERE from_person = ?",
        rusqlite::params![person],
        |r| r.get(0),
    )?;
    Ok(json!({ "waiting": n, "waitingBytes": bytes, "sent": sent, "sentBytes": sent_bytes }))
}

/// `GET /api/v1/web/users`: everyone, with their devices and what's theirs (counts only).
pub fn users(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let h = s.house()?;
    let here = c.dev.as_ref().map(|d| d.id.clone());
    let ha_on = crate::ha::connected(&s)?;
    let mut list = Vec::new();
    for p in s.people()?.into_iter().filter(|p| p.gone.is_none()) {
        let mut o = p.out();
        crate::json::set(&mut o, "added", json!(p.added));
        crate::json::set(&mut o, "devices", devices_of(&s, &p.id, here.as_deref())?);
        // (Home Assistant's access comes with step 11: not connected gives null)
        let ha_use = if ha_on {
            json!(crate::ha::can_use(&s, &p.id)?)
        } else {
            Value::Null
        };
        crate::json::set(&mut o, "homeAssistant", ha_use);
        crate::json::set(
            &mut o,
            "shareLinks",
            Value::Bool(p.feeds_off.is_none_or(|f| f == 0)),
        );
        crate::json::set(&mut o, "mailBackups", mail_backups_of(&s, &p.id)?);
        crate::json::set(&mut o, "music", music_of(h.as_ref(), &p.id));
        crate::json::set(&mut o, "parcels", parcel_counts(&s, &p.id)?);
        // 0.31.0: what they keep on the server, their limit (0: none) and whether an admin set it
        let own = s
            .meta_get(&format!("storage-limit:{}", p.id))?
            .filter(|v| v.is_number());
        crate::json::set(
            &mut o,
            "storage",
            json!({
                "used": c.app.used_now(&s, &p.id)?,
                "limit": c.app.limit_for(&s, &p.id),
                "ownGb": own,
            }),
        );
        list.push(o);
    }
    json(json!({ "removed": removed_out(&s)?, "users": list }))
}

/// `PATCH /api/v1/web/devices/<id>`: renames a whole device (every app on it).
pub fn device_rename(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let s = c.app.store()?;
    need_phone(&s, &id, "That device isn't on this server.")?;
    let name = clean_name(c.body.get("name"), "device name")?;
    for d in s.same_device(&id)? {
        s.rename_device(&d.id, &name)?;
    }
    json(json!({ "ok": true }))
}

/// `DELETE /api/v1/web/devices/<id>`: removes a whole device.
pub fn device_remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    need_phone(&s, &id, "That device isn't on this server.")?;
    let all = s.same_device(&id)?;
    for d in &all {
        s.remove_device(&d.id)?;
    }
    s.note(
        "device-removed",
        &json!({ "device": id, "apps": all.len(), "by": me(c)?.id }),
    )?;
    json(json!({ "ok": true, "apps": all.len() }))
}

/// `PATCH /api/v1/web/people/<id>`: name, passphrase, view-only links, admin.
pub fn person_edit(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = me(c)?;
    let p = s
        .person(&id)?
        .ok_or_else(|| HttpError::new(404, "not-found", "That person isn't on this server."))?;
    if c.body.get("name").is_some_and(|v| !v.is_null()) {
        let name = clean_name(c.body.get("name"), "name")?;
        if s.name_taken(&name, Some(&p.id))? {
            return Err(HttpError::new(409, "name-taken", "Someone on this server already has that name (or one that looks the same). Use another, like adding an initial."));
        }
        s.rename_person(&p.id, &name)?;
    }
    if let Some(pass) = c.body.get("passphrase").filter(|v| !v.is_null()) {
        let pass = crate::jsstr::js_string(Some(pass));
        if let Some(problem) = crate::pass::problem(&pass) {
            return Err(HttpError::new(400, "passphrase", problem));
        }
        s.set_pass(&p.id, &crate::pass::hash(&pass))?;
        if p.id != me.id {
            s.drop_sessions_of(&p.id)?;
        }
        s.note("passphrase-set", &json!({ "person": p.id, "by": me.id }))?;
    }
    if let Some(v) = c.body.get("shareLinks").filter(|v| !v.is_null()) {
        let on = v == &Value::Bool(true);
        s.set_feeds_allowed(&p.id, on)?;
        if !on {
            s.db.execute("DELETE FROM feeds WHERE owner = ?", rusqlite::params![p.id])?;
        }
        s.note(
            "share-links",
            &json!({ "person": p.id, "on": on, "by": me.id }),
        )?;
    }
    // 0.31.0: this person's storage, in gigabytes (0: no limit; null: the server's own, 20 GB unless set)
    if let Some(v) = c.body.get("storageGb") {
        let key = format!("storage-limit:{}", p.id);
        match v {
            Value::Null => s.meta_set(&key, &Value::Null)?,
            Value::Number(n) => {
                let gb = n.as_f64().unwrap_or(f64::NAN);
                if !gb.is_finite() || !(0.0..=100_000.0).contains(&gb) {
                    return Err(HttpError::new(
                        400,
                        "storage",
                        "Type how many gigabytes they can keep on the server (0 for no limit).",
                    ));
                }
                s.meta_set(&key, &json!(gb))?;
            }
            _ => {
                return Err(HttpError::new(
                    400,
                    "storage",
                    "Type how many gigabytes they can keep on the server (0 for no limit).",
                ))
            }
        }
        s.note(
            "storage-limit",
            &json!({ "person": p.id, "gb": v, "by": me.id }),
        )?;
    }
    if let Some(v) = c.body.get("admin").filter(|v| !v.is_null()) {
        let want = crate::web::truthy(v);
        // 0.36.2 (K14): a guest is never made an admin
        if want && crate::guests::is_guest(&s, &p.id)? {
            return Err(HttpError::new(409, "guest", crate::roles::GUEST_ROLE));
        }
        if !want && p.admin && s.admins()?.len() <= 1 {
            return Err(HttpError::new(
                409,
                "last-admin",
                "Someone has to be an admin. Make someone else an admin first.",
            ));
        }
        s.set_admin(&p.id, want)?;
        if !want {
            s.drop_sessions_of(&p.id)?;
        }
        s.note(
            if want { "admin-added" } else { "admin-removed" },
            &json!({ "person": p.id, "by": me.id }),
        )?;
    }
    let now = s.person(&p.id)?.map_or(Value::Null, |x| x.out());
    json(json!({ "ok": true, "person": now }))
}

/// `DELETE /api/v1/web/people/<id>`: into the recycle bin (`?data=delete` in 30 days), or for good (`?now=1`).
pub fn person_remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = me(c)?;
    let p = s
        .person(&id)?
        .ok_or_else(|| HttpError::new(404, "not-found", "That person isn't on this server."))?;
    if p.id == me.id {
        return Err(HttpError::new(
            409,
            "yourself",
            "You can't remove yourself. Ask another admin.",
        ));
    }
    if c.q("now") == Some("1") {
        if p.gone.is_none() {
            return Err(HttpError::new(
                409,
                "not-removed",
                "Remove them first; then they can be deleted for good from the recycle bin.",
            ));
        }
        let (records, phones) = s.remove_person(&p.id)?;
        crate::music::forget_person(&s, &p.id)?;
        s.note(
            "person-deleted",
            &json!({ "person": p.id, "by": me.id, "records": records, "phones": phones }),
        )?;
        return json(json!({ "ok": true, "records": records, "phones": phones }));
    }
    if p.admin && s.admins()?.len() <= 1 {
        return Err(HttpError::new(
            409,
            "last-admin",
            "Someone has to be an admin. Make someone else an admin first.",
        ));
    }
    let delete_at =
        (c.q("data") == Some("delete")).then(|| app.clock.now() + LEAVE_DAYS * 86_400_000);
    s.set_gone(&p.id, delete_at)?;
    // 0.36.8: their invite and welcome-pack links still waiting end with them
    crate::invites::person_gone(&mut s, &p.id, app.clock.now())?;
    crate::ha::person_removed(&s, &p.id)?;
    s.note(
        "person-removed",
        &json!({ "person": p.id, "by": me.id, "deleteAt": delete_at }),
    )?;
    json(json!({ "ok": true, "deleteAt": delete_at }))
}

/// `POST /api/v1/web/people/<id>/(keep|back|delete-later)`: the recycle bin.
pub fn person_bin(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let what = c.m.get(1).cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let p = s
        .person(&id)?
        .filter(|p| p.gone.is_some())
        .ok_or_else(|| HttpError::new(404, "not-found", "That person isn't in the recycle bin."))?;
    match what.as_str() {
        "keep" => s.set_leaving(&p.id, None)?,
        "delete-later" => s.set_leaving(&p.id, Some(app.clock.now() + LEAVE_DAYS * 86_400_000))?,
        _ => s.bring_back(&p.id)?,
    }
    s.note(
        &format!("person-{what}"),
        &json!({ "person": p.id, "by": me(c)?.id }),
    )?;
    let now = s.person(&p.id)?.map_or(Value::Null, |x| x.out());
    json(json!({ "ok": true, "person": now }))
}

/// `POST /api/v1/web/passphrase`: your own; signs you out everywhere.
pub fn passphrase(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = me(c)?;
    if c.dev.is_none() {
        let stored = s
            .pass_of(&me.id)?
            .unwrap_or_else(|| crate::pass::hash("not-a-real-passphrase-0000"));
        if !crate::pass::check(&crate::jsstr::js_string(c.body.get("current")), &stored) {
            return Err(HttpError::new(
                401,
                "passphrase",
                "Your current passphrase isn't right.",
            ));
        }
    }
    let pass = crate::jsstr::js_string(c.body.get("passphrase"));
    if let Some(problem) = crate::pass::problem(&pass) {
        return Err(HttpError::new(400, "passphrase", problem));
    }
    s.set_pass(&me.id, &crate::pass::hash(&pass))?;
    s.drop_sessions_of(&me.id)?;
    s.note("passphrase-changed", &json!({ "person": me.id }))?;
    json(json!({ "ok": true, "signedOut": c.dev.is_none() }))
}
