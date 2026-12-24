//! The activity log on the web page (0.35.3): `GET /api/v1/web/activity`, for admins only (a `Kind::Web` route). It
//! reads only what the log already holds (`Store::note`: a kind, a time and its ids and counts, sealed, kept 90 days)
//! and puts each line in plain words with today's names for the people and phones it names. Newest first, filtered by
//! person, phone, app and time, searched, and given a page at a time.

use crate::api::{Answer, Ctx};
use crate::apps::{entry_for, AppEntry, APPS};
use crate::error::HttpError;
use crate::store::{Store, LOG_DAYS};
use plenty_crypto::atrest;
use serde_json::{json, Value};
use std::collections::HashMap;

/// A page holds this many lines unless the web page asks for fewer.
const PAGE: usize = 50;
/// The most lines a page may ask for.
const MOST: usize = 200;

/// A phone the log may name: removed ones too, so older lines still read.
struct Phone {
    name: String,
    person: String,
    app: Option<String>,
}

/// Today's names for the ids in the log.
struct Names {
    people: HashMap<String, String>,
    phones: HashMap<String, Phone>,
}

impl Names {
    fn read(s: &Store) -> rusqlite::Result<Names> {
        let people = s.people()?.into_iter().map(|p| (p.id, p.name)).collect();
        let phones = s
            .devices(true)?
            .into_iter()
            .map(|d| {
                let p = Phone {
                    name: d.name,
                    person: d.person,
                    app: d.app,
                };
                (d.id, p)
            })
            .collect();
        Ok(Names { people, phones })
    }

    /// A person's name, or "Someone" once they're gone from the server.
    fn person(&self, id: Option<&str>) -> String {
        id.and_then(|i| self.people.get(i))
            .cloned()
            .unwrap_or_else(|| "Someone".to_string())
    }

    /// A phone's name, or "A phone" once it's gone from the server.
    fn phone(&self, id: Option<&str>) -> String {
        id.and_then(|i| self.phones.get(i))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "A phone".to_string())
    }

    /// Who did it, after the words: " by Pia", " from Pia's Pixel", or nothing.
    fn by(&self, d: &Value) -> String {
        match d.get("by").and_then(Value::as_str) {
            Some(v) if v.starts_with("per_") => format!(" by {}", self.person(Some(v))),
            Some(v) if v.starts_with("dev_") => format!(" from {}", self.phone(Some(v))),
            Some("web") => " on the web page".to_string(),
            _ => String::new(),
        }
    }
}

/// A value of the line's detail as text ("" when it has none).
fn text(d: &Value, k: &str) -> String {
    match d.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Whether the line turned something on.
fn on(d: &Value) -> &'static str {
    if d.get("on").and_then(Value::as_bool) == Some(true) {
        "on"
    } else {
        "off"
    }
}

/// An app by its key or by a key its phones send.
fn app_key(k: &str) -> Option<&'static AppEntry> {
    APPS.iter().find(|a| a.key == k).or_else(|| entry_for(k))
}

/// The app a line is about: the one it names, the one whose data it names, the one its kind belongs to, or the app
/// on the phone it names.
fn app_of(kind: &str, d: &Value, n: &Names, phone: Option<&str>) -> Option<&'static AppEntry> {
    if let Some(a) = d.get("app").and_then(Value::as_str).and_then(app_key) {
        return Some(a);
    }
    let coll = ["coll", "c"]
        .iter()
        .find_map(|k| d.get(*k).and_then(Value::as_str));
    if let Some(a) = coll.and_then(|c| APPS.iter().find(|a| a.colls.contains(&c))) {
        return Some(a);
    }
    const KINDS: [(&str, &str); 7] = [
        ("restock", "restock"),
        ("refuel", "refuel"),
        ("music", "music"),
        ("map-", "maps"),
        ("feed-", "calendar"),
        ("link-", "calendar"),
        ("share-links", "calendar"),
    ];
    if let Some((_, k)) = KINDS.iter().find(|(p, _)| kind.starts_with(*p)) {
        return app_key(k);
    }
    phone
        .and_then(|x| n.phones.get(x))
        .and_then(|p| p.app.as_deref())
        .and_then(entry_for)
}

/// The line's app in words ("Notes"), or "an app".
fn app_words(a: Option<&AppEntry>) -> String {
    a.map_or_else(|| "an app".to_string(), |a| a.name.to_string())
}

/// One line of the log in plain words. Only what the line holds: ids become today's names, nothing is looked up in
/// anyone's data.
fn words(kind: &str, d: &Value, n: &Names, app: Option<&AppEntry>) -> String {
    let by = n.by(d);
    let person = n.person(d.get("person").and_then(Value::as_str));
    let phone = n.phone(d.get("device").and_then(Value::as_str));
    let ip = match text(d, "ip") {
        x if x.is_empty() => String::new(),
        x => format!(" from {x}"),
    };
    let a = app_words(app);
    match kind {
        "set-up" => format!("The server was set up{by}"),
        "signed-in" => format!("{person} signed in to the web page{ip}"),
        "sign-in-failed" => format!("A sign-in to the web page failed{ip}"),
        "signed-out" => format!("Another sign-in was signed out{by}"),
        "two-step-asked" => format!("{person} was asked on their phone to allow a sign-in{ip}"),
        "qr-approved" => format!("{person} allowed a sign-in with the QR code on {phone}"),
        "two-step" => format!("Two-step sign-in was turned {}{by}", on(d)),
        "signin-away" => format!("Signing in away from home was turned {}{by}", on(d)),
        "recovery-started" => "Recovery was started on the server".to_string(),
        "recovered" => format!("{person} got back in with recovery{ip}"),
        "recovery-refused" => format!("A recovery was refused{ip}"),
        "app-on" if d.get("first").is_some() => {
            format!("{a} was turned on by the first phone to use it, {phone}")
        }
        "app-on" => format!("{a} was turned on{by}"),
        "app-off" => format!("{a} was turned off{by}"),
        "phone-joined" => format!("{phone} joined{ip}"),
        "phone-rejoined" => format!("{phone} joined again{ip}"),
        "admin-added" => format!("{person} was made an admin{by}"),
        "admin-removed" => format!("{person} is no longer an admin{by}"),
        "two-step-yes" => format!("{person} allowed a sign-in on {phone}"),
        "two-step-no" if d.get("wrongNumber").and_then(Value::as_bool) == Some(true) => {
            format!("{person} picked the wrong number on {phone}, so the sign-in was blocked")
        }
        "two-step-no" => format!("{person} said no to a sign-in on {phone}"),
        "backup-copied" => "The nightly backup was copied to the other disk".to_string(),
        "backup-copy-failed" => {
            "The nightly backup couldn't be copied to the other disk".to_string()
        }
        "feed-made" => format!("A calendar link was made{by}"),
        "feed-renewed" => format!("A calendar link was renewed{by}"),
        "public-link-made" => format!("A public link in {a} was made{by}"),
        "public-link-changed" => format!("A public link in {a} was changed{by}"),
        "join-codes" => format!("{phone} made join codes for its other apps"),
        "phone-left" => format!("{phone} left the server"),
        "phone-replaced" => format!("{phone} replaced an older install"),
        "phone-removed" | "device-removed" => format!("{phone} was removed{by}"),
        "refused-removed" => format!("{phone} tried to sync after it was removed"),
        "records-moved" => format!("{phone} moved {} things", text(d, "moved")),
        "parcel-sent" => format!("{phone} sent a file"),
        "parcel-limits" => format!("The limits for sending files were changed{by}"),
        "person-left" => format!("{person} left the server"),
        "person-removed" => format!("{person} was removed{by}"),
        "person-back" if text(d, "by") == "joined again" => {
            format!("{person} joined again and is back")
        }
        "person-back" => format!("{person} is back{by}"),
        "person-deleted" => format!("{person}'s data was deleted{by}"),
        "passphrase-set" => format!("{person}'s passphrase was set{by}"),
        "passphrase-changed" => format!("{person} changed their passphrase"),
        "share-links" => format!(
            "Sharing calendar links was turned {} for {person}{by}",
            on(d)
        ),
        "storage-limit" => match text(d, "gb") {
            x if x.is_empty() => format!("{person}'s storage limit was taken off{by}"),
            x => format!("{person}'s storage limit was set to {x} GB{by}"),
        },
        "downloaded" if matches!(text(d, "coll").as_str(), "all" | "everything" | "") => {
            format!("Everything was downloaded{by}")
        }
        "downloaded" => format!("{a}'s data was downloaded{by}"),
        "backup-downloaded" => format!("A {a} backup was downloaded{by}"),
        "backed-up" => "The nightly backup was made".to_string(),
        "backup-failed" => format!("The nightly backup failed: {}", text(d, "message")),
        "files-dropped" => "Files no longer needed were cleared".to_string(),
        "restore-asked" => match text(d, "date") {
            x if x.is_empty() => format!("Putting back a backup was asked for{by}"),
            x => format!("Putting back the backup from {x} was asked for{by}"),
        },
        "household-item" => format!("Something new for the household in {a}{by}"),
        "record-deleted" => format!("Something in {a} was deleted{by}"),
        "data-deleted" if text(d, "where") == "connect" => format!(
            "{} things in {a} were deleted from Plenty Connect only (phones keep theirs){by}",
            text(d, "count")
        ),
        "data-deleted" => format!(
            "{} things in {a} were deleted everywhere{by}",
            text(d, "count")
        ),
        "put-back" => format!("Something in {a} was put back{by}"),
        "public-change" => format!("A public link changed something in {a}"),
        "public-link-off" => format!("A public link in {a} was turned off{by}"),
        "feed-off" => format!("A calendar link was turned off{by}"),
        "link-added" => format!("A calendar link was added{by}"),
        "map-country-added" => format!("Maps of {} were added{by}", text(d, "code")),
        "map-country-removed" => format!("Maps of {} were removed{by}", text(d, "code")),
        "music-server" => format!("A music server was added{by}"),
        "music-server-removed" => format!("A music server was removed{by}"),
        "music-user-picked" => format!("{person}'s music account was picked"),
        "refuel-state" => format!("Refuel for {} was turned {}{by}", text(d, "state"), on(d)),
        "restock" => format!("Restock: {}{by}", text(d, "what")),
        "restock-backup" => format!("Restock was backed up{by}"),
        "restock-moved-in" => format!("Restock moved in to the server{by}"),
        "restock-passphrase" => "Restock's passphrase was set".to_string(),
        "restock-phone-backup" => format!("A Restock phone backup was made{by}"),
        "restock-phone-gone" => format!("{phone} left Restock"),
        "restock-put-back" => format!("Restock was put back{by}"),
        "ha-connected" => "Home Assistant was connected".to_string(),
        "ha-disconnected" => "Home Assistant was disconnected".to_string(),
        "ha-control" => format!("{person} used Home Assistant"),
        "ha-event" => format!("{person} sent Home Assistant an event"),
        "ha-tag" => format!("{person} scanned a Home Assistant tag"),
        "update" => format!("An update was asked for{by}"),
        "update-started" => format!(
            "An update from {} to {} was started{by}",
            text(d, "from"),
            text(d, "to")
        ),
        "updated" => format!(
            "The server was updated from {} to {}",
            text(d, "from"),
            text(d, "version")
        ),
        "update-not-applied" => format!("An update to {} didn't happen", text(d, "to")),
        other => {
            let mut w = other.replace('-', " ");
            if let Some(f) = w.get(..1).map(str::to_uppercase) {
                w.replace_range(..1, &f);
            }
            format!("{w}{by}")
        }
    }
}

/// The ids under some of a line's keys that start with a prefix (`per_`, `dev_`).
fn ids(d: &Value, keys: &[&str], prefix: &str) -> Vec<String> {
    keys.iter()
        .filter_map(|k| d.get(*k).and_then(Value::as_str))
        .filter(|v| v.starts_with(prefix))
        .map(str::to_string)
        .collect()
}

/// One line, read and put in words.
struct Line {
    row: i64,
    at: i64,
    kind: String,
    text: String,
    people: Vec<String>,
    phone: Option<String>,
    app: Option<&'static AppEntry>,
}

impl Line {
    fn read(row: i64, at: i64, kind: String, d: &Value, n: &Names) -> Line {
        let phones = ids(d, &["device", "by", "replaced"], "dev_");
        let mut people = ids(d, &["person", "by"], "per_");
        for p in phones.iter().filter_map(|x| n.phones.get(x)) {
            if !people.contains(&p.person) {
                people.push(p.person.clone());
            }
        }
        let phone = phones.first().cloned();
        let app = app_of(&kind, d, n, phone.as_deref());
        let text = words(&kind, d, n, app);
        Line {
            row,
            at,
            kind,
            text,
            people,
            phone,
            app,
        }
    }

    /// Where it is in the log, for the next page (`<time>.<row>`).
    fn cursor(&self) -> String {
        format!("{}.{}", self.at, self.row)
    }

    /// What a search looks through: the words, the kind and the names it shows.
    fn haystack(&self, n: &Names) -> String {
        let mut h = format!("{} {}", self.text, self.kind);
        for p in &self.people {
            h.push(' ');
            h.push_str(&n.person(Some(p)));
        }
        if let Some(x) = &self.phone {
            h.push(' ');
            h.push_str(&n.phone(Some(x)));
        }
        if let Some(a) = self.app {
            h.push(' ');
            h.push_str(a.name);
        }
        h.to_lowercase()
    }

    fn out(&self, n: &Names) -> Value {
        let people: Vec<Value> = self
            .people
            .iter()
            .map(|p| json!({ "id": p, "name": n.person(Some(p)) }))
            .collect();
        let phone = self
            .phone
            .as_ref()
            .map(|x| json!({ "id": x, "name": n.phone(Some(x)) }));
        let app = self.app.map(|a| json!({ "key": a.key, "name": a.name }));
        json!({ "id": self.cursor(), "at": self.at, "kind": self.kind, "text": self.text, "people": people, "device": phone, "app": app })
    }
}

/// `<time>.<row>` from a page's `before`.
fn parse_cursor(v: &str) -> Option<(i64, i64)> {
    let (a, b) = v.split_once('.')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// What the page asked for.
struct Want {
    person: Option<String>,
    phone: Option<String>,
    app: Option<String>,
    since: Option<i64>,
    until: Option<i64>,
    words: Vec<String>,
    before: Option<(i64, i64)>,
    limit: usize,
}

impl Want {
    fn of(c: &Ctx) -> Want {
        let s = |k: &str| c.q(k).filter(|v| !v.is_empty()).map(str::to_string);
        let t = |k: &str| c.q(k).and_then(|v| v.parse::<i64>().ok());
        Want {
            person: s("person"),
            phone: s("device"),
            app: s("app"),
            since: t("since"),
            until: t("until"),
            words: c
                .q("q")
                .unwrap_or("")
                .to_lowercase()
                .split_whitespace()
                .map(str::to_string)
                .collect(),
            before: c.q("before").and_then(parse_cursor),
            limit: c
                .q("limit")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(PAGE)
                .clamp(1, MOST),
        }
    }

    fn keeps(&self, l: &Line, n: &Names) -> bool {
        self.person.as_ref().is_none_or(|p| l.people.contains(p))
            && self
                .phone
                .as_ref()
                .is_none_or(|x| l.phone.as_ref() == Some(x))
            && self
                .app
                .as_ref()
                .is_none_or(|k| l.app.is_some_and(|a| a.key == k))
            && self.since.is_none_or(|t| l.at >= t)
            && self.until.is_none_or(|t| l.at < t)
            && (self.words.is_empty() || {
                let h = l.haystack(n);
                self.words.iter().all(|w| h.contains(w.as_str()))
            })
    }
}

/// `GET /api/v1/web/activity?person=&device=&app=&since=&until=&q=&before=&limit=`: a page of the activity log,
/// newest first, and the people, phones and apps it names (for the filters).
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let want = Want::of(c);
    let app = c.app.clone();
    let s = app.store()?;
    let names = Names::read(&s)?;
    let oldest = app.clock.now() - LOG_DAYS * 86_400_000;
    let rows: Vec<(i64, i64, String, Option<String>)> = {
        let mut st = s.db.prepare(
            "SELECT rowid, ts, kind, detail FROM log WHERE ts >= ? ORDER BY ts DESC, rowid DESC",
        )?;
        let r = st.query_map([oldest], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
        r.collect::<rusqlite::Result<_>>()?
    };
    let lines: Vec<Line> = rows
        .into_iter()
        .map(|(row, at, kind, detail)| {
            let d = detail
                .map(|x| atrest::open_text(s.key(), &x, "log"))
                .and_then(|x| serde_json::from_str::<Value>(&x).ok())
                .unwrap_or(Value::Null);
            Line::read(row, at, kind, &d, &names)
        })
        .collect();
    // the filters' choices: everyone, every phone and every app the log names
    let mut people: Vec<String> = Vec::new();
    let mut phones: Vec<String> = Vec::new();
    let mut apps: Vec<&'static AppEntry> = Vec::new();
    for l in &lines {
        for p in &l.people {
            if !people.contains(p) {
                people.push(p.clone());
            }
        }
        if let Some(x) = l.phone.as_ref().filter(|x| !phones.contains(x)) {
            phones.push(x.clone());
        }
        if let Some(a) = l.app.filter(|a| !apps.iter().any(|b| b.key == a.key)) {
            apps.push(a);
        }
    }
    let mut people: Vec<(String, String)> = people
        .into_iter()
        .map(|p| (names.person(Some(&p)), p))
        .collect();
    people.sort();
    let mut phones: Vec<(String, String)> = phones
        .into_iter()
        .map(|x| (names.phone(Some(&x)), x))
        .collect();
    phones.sort();
    apps.sort_by_key(|a| a.name);
    let kept: Vec<&Line> = lines.iter().filter(|l| want.keeps(l, &names)).collect();
    let after: Vec<&&Line> = kept
        .iter()
        .filter(|l| want.before.is_none_or(|b| (l.at, l.row) < b))
        .take(want.limit + 1)
        .collect();
    let more = after.len() > want.limit;
    let page: Vec<&&Line> = after.into_iter().take(want.limit).collect();
    let next = if more {
        page.last().map(|l| l.cursor())
    } else {
        None
    };
    Ok(Answer::Json(json!({
        "items": page.iter().map(|l| l.out(&names)).collect::<Vec<_>>(),
        "more": more,
        "next": next,
        "total": kept.len(),
        "days": LOG_DAYS,
        "people": people.iter().map(|(name, id)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
        "devices": phones.iter().map(|(name, id)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
        "apps": apps.iter().map(|a| json!({ "key": a.key, "name": a.name })).collect::<Vec<_>>(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        let mut people = HashMap::new();
        people.insert("per_aaaaaaaa".to_string(), "Pia".to_string());
        people.insert("per_bbbbbbbb".to_string(), "Sam".to_string());
        let mut phones = HashMap::new();
        phones.insert(
            "dev_aaaaaaaaaaaa".to_string(),
            Phone {
                name: "Sam's Pixel".to_string(),
                person: "per_bbbbbbbb".to_string(),
                app: Some("org.plentysoftware.notes".to_string()),
            },
        );
        Names { people, phones }
    }

    /// Each line in plain words with today's names; who it's about, its phone and its app found from its ids.
    #[test]
    fn lines_read_in_plain_words() {
        let n = names();
        let d = json!({ "person": "per_bbbbbbbb", "by": "per_aaaaaaaa", "deleteAt": 1 });
        let l = Line::read(1, 10, "person-removed".into(), &d, &n);
        assert_eq!(l.text, "Sam was removed by Pia");
        assert_eq!(l.people, vec!["per_bbbbbbbb", "per_aaaaaaaa"]);
        let d = json!({ "device": "dev_aaaaaaaaaaaa", "moved": 3 });
        let l = Line::read(2, 11, "records-moved".into(), &d, &n);
        assert_eq!(l.text, "Sam's Pixel moved 3 things");
        assert_eq!(l.people, vec!["per_bbbbbbbb"], "the phone's owner");
        assert_eq!(l.app.map(|a| a.key), Some("notes"), "the phone's app");
        let d = json!({ "coll": "events", "id": "x", "by": "per_cccccccc" });
        let l = Line::read(3, 12, "record-deleted".into(), &d, &n);
        assert_eq!(l.text, "Something in Calendar was deleted by Someone");
        let d = json!({ "app": "talk", "by": "per_aaaaaaaa" });
        assert_eq!(
            Line::read(4, 13, "app-on".into(), &d, &n).text,
            "Talk was turned on by Pia"
        );
        let l = Line::read(5, 14, "a-new-kind".into(), &Value::Null, &n);
        assert_eq!(l.text, "A new kind");
    }

    #[test]
    fn cursors_read_back() {
        assert_eq!(
            parse_cursor("1700000000000.42"),
            Some((1_700_000_000_000, 42))
        );
        assert_eq!(parse_cursor("12"), None);
        assert_eq!(parse_cursor("a.b"), None);
    }
}
