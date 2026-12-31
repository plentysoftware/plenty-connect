//! People, phones, join codes and web sign-ins in the store (`src/store.mjs`, "people", "phones", "join codes",
//! "web sessions"), with the same SQL, so the database is written as the Node server writes it.

use crate::store::{seal_column, Store};
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, sha256};
use rusqlite::{params, OptionalExtension, Row};
use serde_json::{json, Value};

/// A web session nobody has used for this long ends (14 days).
const SESSION_IDLE: i64 = 14 * 86_400_000;

/// `newId(prefix, bytes)`: `per_xxxxxxxx`, `dev_xxxxxxxxxxxx`.
pub fn new_id(prefix: &str, bytes: usize) -> String {
    format!(
        "{prefix}_{}",
        b64u(&plenty_crypto::keys::random_bytes(bytes))
    )
}

/// The start of the ids a phone gives its records (`prefixOf`): its id's first 12 characters and a dot.
pub fn prefix_of(device_id: &str) -> String {
    format!("{}.", device_id.chars().take(12).collect::<String>())
}

/// A person, their name opened.
#[derive(Debug, Clone)]
pub struct Person {
    /// `per_…`.
    pub id: String,
    /// Their name.
    pub name: String,
    /// An admin.
    pub admin: bool,
    /// When they were added.
    pub added: i64,
    /// Whether they have a passphrase.
    pub has_pass: bool,
    /// When their data is deleted (they left and asked).
    pub leave_at: Option<i64>,
    /// When they left or were removed.
    pub gone: Option<i64>,
    /// View-only calendar links turned off for them.
    pub feeds_off: Option<i64>,
}

impl Person {
    /// `personOut`: what phones and the web page are told about someone.
    pub fn out(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "admin": self.admin, "added": self.added, "hasPassphrase": self.has_pass, "gone": self.gone, "deleteAt": self.leave_at })
    }
}

/// A phone's whole row, names opened (`deviceRow`).
#[derive(Debug, Clone)]
pub struct DeviceRow {
    /// `dev_…`.
    pub id: String,
    /// Whose.
    pub person: String,
    /// Its name.
    pub name: String,
    /// Its key.
    pub pub_key: String,
    /// Its app's key.
    pub app: Option<String>,
    /// Its app's version.
    pub version: Option<String>,
    /// Each app on it and its version (JSON object).
    pub apps: Value,
    /// When it joined.
    pub added: i64,
    /// When it was last seen.
    pub seen: Option<i64>,
    /// When it last synced.
    pub synced: Option<i64>,
    /// When it was taken off.
    pub removed: Option<i64>,
    /// Its phone's group (hashed Android ID).
    pub grp: Option<String>,
    /// Which install of the app.
    pub install: Option<String>,
    /// The device that took over from it.
    pub replaced_by: Option<String>,
    /// The newest signature version it used.
    pub sig: Option<i64>,
}

const PERSON_COLS: &str = "id, name, admin, added, pass IS NOT NULL AS hasPass, leave_at AS leaveAt, gone, feeds_off AS feedsOff";
const DEVICE_COLS: &str = "id, person, name, pub, app, version, apps, added, seen, synced, removed, grp, install, replaced_by, sig";

impl Store {
    fn person_row(&self, r: &Row<'_>) -> rusqlite::Result<Person> {
        let name: String = r.get(1)?;
        Ok(Person {
            id: r.get(0)?,
            name: atrest::open_text(self.key(), &name, "person-name"),
            admin: r.get::<_, i64>(2)? != 0,
            added: r.get(3)?,
            has_pass: r.get::<_, i64>(4)? != 0,
            leave_at: r.get(5)?,
            gone: r.get(6)?,
            feeds_off: r.get(7)?,
        })
    }

    fn device_row(&self, r: &Row<'_>) -> rusqlite::Result<DeviceRow> {
        let name: String = r.get(2)?;
        let apps: String = r.get(6)?;
        Ok(DeviceRow {
            id: r.get(0)?,
            person: r.get(1)?,
            name: atrest::open_text(self.key(), &name, "device-name"),
            pub_key: r.get(3)?,
            app: r.get(4)?,
            version: r.get(5)?,
            apps: serde_json::from_str(&apps)
                .map(crate::json::js_numbers)
                .unwrap_or_else(|_| json!({})),
            added: r.get(7)?,
            seen: r.get(8)?,
            synced: r.get(9)?,
            removed: r.get(10)?,
            grp: r.get(11)?,
            install: r.get(12)?,
            replaced_by: r.get(13)?,
            sig: r.get(14)?,
        })
    }

    /// Everyone, oldest first (`people`).
    pub fn people(&self) -> rusqlite::Result<Vec<Person>> {
        let mut st = self
            .db
            .prepare(&format!("SELECT {PERSON_COLS} FROM people ORDER BY added"))?;
        let rows = st.query_map([], |r| self.person_row(r))?;
        rows.collect()
    }

    /// One person (`person`).
    pub fn person(&self, id: &str) -> rusqlite::Result<Option<Person>> {
        self.db
            .query_row(
                &format!("SELECT {PERSON_COLS} FROM people WHERE id = ?"),
                params![id],
                |r| self.person_row(r),
            )
            .optional()
    }

    /// For signing in: the person with this name (any case), with their passphrase hash (`personByName`).
    pub fn person_by_name(&self, name: &str) -> rusqlite::Result<Option<(Person, Option<Value>)>> {
        let want = crate::jsstr::js_trim(name).to_lowercase();
        if want.is_empty() {
            return Ok(None);
        }
        let mut st = self
            .db
            .prepare("SELECT id, name, admin, added, pass, gone FROM people ORDER BY added")?;
        let all: Vec<(Person, Option<String>)> = st
            .query_map([], |r| {
                let name: String = r.get(1)?;
                Ok((
                    Person {
                        id: r.get(0)?,
                        name: atrest::open_text(self.key(), &name, "person-name"),
                        admin: r.get::<_, i64>(2)? != 0,
                        added: r.get(3)?,
                        has_pass: false,
                        leave_at: None,
                        gone: r.get(5)?,
                        feeds_off: None,
                    },
                    r.get(4)?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let found = all
            .iter()
            .find(|(p, _)| p.gone.is_none() && p.name.to_lowercase() == want)
            .or_else(|| all.iter().find(|(p, _)| p.name.to_lowercase() == want));
        Ok(found.map(|(p, pass)| {
            (
                p.clone(),
                pass.as_deref().and_then(|s| serde_json::from_str(s).ok()),
            )
        }))
    }

    /// Someone else still on the server with this name, or one that looks it (`nameTaken`).
    pub fn name_taken(&self, name: &str, except: Option<&str>) -> rusqlite::Result<bool> {
        let k = crate::names::name_key(name);
        Ok(self.people()?.iter().any(|p| {
            p.gone.is_none()
                && Some(p.id.as_str()) != except
                && crate::names::name_key(&p.name) == k
        }))
    }

    /// Sets someone's passphrase hash (`setPass`).
    pub fn set_pass(&self, id: &str, hash: &Value) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE people SET pass = ? WHERE id = ?",
            params![crate::json::stringify(hash), id],
        )?;
        Ok(())
    }

    /// The admins' ids (`admins`).
    pub fn admins(&self) -> rusqlite::Result<Vec<String>> {
        let mut st = self.db.prepare("SELECT id FROM people WHERE admin = 1")?;
        let rows = st.query_map([], |r| r.get(0))?;
        rows.collect()
    }

    /// A new person (`addPerson`).
    pub fn add_person(&self, name: &str, admin: bool) -> rusqlite::Result<Option<Person>> {
        let id = new_id("per", 6);
        let sealed = seal_column(self.key(), name, "person-name")?;
        self.db.execute(
            "INSERT INTO people (id, name, admin, added) VALUES (?, ?, ?, ?)",
            params![id, sealed, i64::from(admin), self.clock.now()],
        )?;
        self.person(&id)
    }

    /// Back from the recycle bin (`bringBack`).
    pub fn bring_back(&self, id: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE people SET gone = NULL, leave_at = NULL WHERE id = ?",
            params![id],
        )?;
        Ok(())
    }

    /// Someone left or was removed: off every phone, signed out, no admin, no passphrase, no join codes (`setGone`).
    pub fn set_gone(&mut self, id: &str, delete_at: Option<i64>) -> rusqlite::Result<()> {
        let ids: Vec<String> = {
            let mut st = self
                .db
                .prepare("SELECT id FROM devices WHERE person = ? AND removed IS NULL")?;
            let r = st.query_map(params![id], |r| r.get(0))?;
            r.collect::<rusqlite::Result<_>>()?
        };
        for d in ids {
            self.remove_device(&d)?;
        }
        self.db.execute(
            "UPDATE people SET gone = ?, leave_at = ?, admin = 0, pass = NULL WHERE id = ?",
            params![self.clock.now(), delete_at, id],
        )?;
        self.db
            .execute("DELETE FROM invites WHERE person = ?", params![id])?;
        self.drop_sessions_of(id)?;
        Ok(())
    }

    // ---- phones ----

    /// A phone's whole row (`device`).
    pub fn device_full(&self, id: &str) -> rusqlite::Result<Option<DeviceRow>> {
        self.db
            .query_row(
                &format!("SELECT {DEVICE_COLS} FROM devices WHERE id = ?"),
                params![id],
                |r| self.device_row(r),
            )
            .optional()
    }

    /// A new phone (`addDevice`): it takes the name the phone already has here, if another of its apps joined first.
    #[allow(clippy::too_many_arguments)]
    pub fn add_device(
        &self,
        person: &str,
        name: &str,
        pub_key: &str,
        app: Option<&str>,
        version: Option<&str>,
        grp: Option<&str>,
        install: Option<&str>,
    ) -> rusqlite::Result<Option<DeviceRow>> {
        let id = new_id("dev", 9);
        let apps = match app {
            Some(a) => {
                let mut m = serde_json::Map::new();
                m.insert(
                    a.to_string(),
                    version.map_or(Value::Null, |v| Value::String(v.into())),
                );
                crate::json::stringify(&Value::Object(m))
            }
            None => "{}".into(),
        };
        let sealed = seal_column(self.key(), name, "device-name")?;
        self.db.execute(
            "INSERT INTO devices (id, person, name, pub, app, version, apps, added, grp, install) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![id, person, sealed, pub_key, app, version, apps, self.clock.now(), grp, install],
        )?;
        if let Some(g) = grp {
            let named: Option<String> = self
                .db
                .query_row("SELECT name FROM devices WHERE grp = ? AND person = ? AND id != ? AND removed IS NULL ORDER BY added LIMIT 1", params![g, person, id], |r| r.get(0))
                .optional()?;
            if let Some(n) = named {
                self.db
                    .execute("UPDATE devices SET name = ? WHERE id = ?", params![n, id])?;
            }
        }
        self.device_full(&id)
    }

    /// The same install of an app back again on the same phone: its old record, with the new key (`reviveDevice`).
    pub fn revive_device(
        &self,
        person: &str,
        app: Option<&str>,
        grp: Option<&str>,
        pub_key: &str,
        install: Option<&str>,
    ) -> rusqlite::Result<Option<DeviceRow>> {
        let (Some(grp), Some(app)) = (grp, app) else {
            return Ok(None);
        };
        let old: Option<String> = match install {
            Some(i) => self.db.query_row(
                "SELECT id FROM devices WHERE grp = ? AND person = ? AND app = ? AND install = ? AND removed IS NOT NULL AND replaced_by IS NULL ORDER BY removed DESC LIMIT 1",
                params![grp, person, app, i],
                |r| r.get(0),
            ),
            None => self.db.query_row(
                "SELECT id FROM devices WHERE grp = ? AND person = ? AND app = ? AND removed IS NOT NULL AND replaced_by IS NULL ORDER BY removed DESC LIMIT 1",
                params![grp, person, app],
                |r| r.get(0),
            ),
        }
        .optional()?;
        let Some(old) = old else { return Ok(None) };
        self.db.execute(
            "UPDATE devices SET pub = ?, removed = NULL, added = ?, sig = NULL WHERE id = ?",
            params![pub_key, self.clock.now(), old],
        )?;
        let named: Option<String> = self
            .db
            .query_row("SELECT name FROM devices WHERE grp = ? AND person = ? AND id != ? AND removed IS NULL ORDER BY added LIMIT 1", params![grp, person, old], |r| r.get(0))
            .optional()?;
        if let Some(n) = named {
            self.db
                .execute("UPDATE devices SET name = ? WHERE id = ?", params![n, old])?;
        }
        self.device_full(&old)
    }

    /// Notes a phone was seen (and from where, which app and version, when it synced, its group) (`touchDevice`).
    pub fn touch_device(
        &self,
        id: &str,
        ip: Option<&str>,
        app: Option<&str>,
        version: Option<&str>,
        synced: Option<i64>,
        grp: Option<&str>,
    ) -> rusqlite::Result<()> {
        let Some(d) = self.device_full(id)? else {
            return Ok(());
        };
        let mut apps = d.apps.as_object().cloned().unwrap_or_default();
        if let Some(a) = app {
            let v = version
                .map(|v| Value::String(v.into()))
                .or_else(|| apps.get(a).cloned())
                .unwrap_or(Value::Null);
            apps.insert(a.to_string(), v);
        }
        let current_ip: Option<String> = self
            .db
            .query_row("SELECT ip FROM devices WHERE id = ?", params![id], |r| {
                r.get(0)
            })
            .optional()?
            .flatten();
        let opened_ip = current_ip
            .as_deref()
            .map(|c| atrest::open_text(self.key(), c, "device-ip"));
        let sealed_ip = match ip {
            None => None,
            Some(x) if Some(x) == opened_ip.as_deref() => None,
            Some(x) => Some(seal_column(self.key(), x, "device-ip")?),
        };
        self.db.execute(
            "UPDATE devices SET seen = ?, ip = COALESCE(?, ip), app = COALESCE(?, app), version = COALESCE(?, version), apps = ?, synced = COALESCE(?, synced), grp = COALESCE(grp, ?) WHERE id = ?",
            params![self.clock.now(), sealed_ip, app, version, crate::json::stringify(&Value::Object(apps)), synced, grp, id],
        )?;
        Ok(())
    }

    /// A device's apps: this one and every other app on the same phone (`sameDevice`).
    pub fn same_device(&self, id: &str) -> rusqlite::Result<Vec<DeviceRow>> {
        let Some(d) = self.device_full(id)? else {
            return Ok(Vec::new());
        };
        let Some(grp) = d.grp.clone() else {
            return Ok(vec![d]);
        };
        let mut st = self.db.prepare(&format!("SELECT {DEVICE_COLS} FROM devices WHERE grp = ? AND person = ? AND removed IS NULL ORDER BY added"))?;
        let rows = st.query_map(params![grp, d.person], |r| self.device_row(r))?;
        rows.collect()
    }

    /// Takes a phone off (`removeDevice`): its inbox key goes with it.
    pub fn remove_device(&mut self, id: &str) -> rusqlite::Result<bool> {
        let n = self.db.execute(
            "UPDATE devices SET removed = ? WHERE id = ? AND removed IS NULL",
            params![self.clock.now(), id],
        )?;
        self.db
            .execute("DELETE FROM inbox_keys WHERE device = ?", params![id])?;
        // Restock's phone inside goes too, once the request is done (`onDeviceRemoved`)
        if n > 0 {
            let app: Option<String> = self
                .db
                .query_row("SELECT app FROM devices WHERE id = ?", params![id], |r| {
                    r.get(0)
                })
                .unwrap_or(None);
            self.removed.push((id.to_string(), app));
        }
        Ok(n > 0)
    }

    /// Notes which install an app is, once (`setInstall`).
    pub fn set_install(&self, id: &str, install: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE devices SET install = ? WHERE id = ? AND install IS NULL",
            params![install, id],
        )?;
        Ok(())
    }

    /// A new install takes over from the old installs of the same app on the same phone (`replaceDevices`).
    pub fn replace_devices(&self, new_id: &str) -> rusqlite::Result<Vec<String>> {
        let Some(d) = self.device_full(new_id)? else {
            return Ok(Vec::new());
        };
        let (Some(grp), Some(app)) = (d.grp.clone(), d.app.clone()) else {
            return Ok(Vec::new());
        };
        let candidates: Vec<String> = {
            let mut st = self.db.prepare("SELECT id FROM devices WHERE grp = ? AND person = ? AND app = ? AND id != ? AND replaced_by IS NULL AND added <= ?")?;
            let r = st.query_map(params![grp, d.person, app, new_id, d.added], |r| r.get(0))?;
            r.collect::<rusqlite::Result<_>>()?
        };
        let mut old = Vec::new();
        for id in candidates {
            if let Some(inst) = &d.install {
                if self.device_full(&id)?.and_then(|x| x.install).as_deref() == Some(inst.as_str())
                {
                    continue;
                }
            }
            old.push(id);
        }
        for id in &old {
            self.db.execute(
                "UPDATE devices SET removed = COALESCE(removed, ?), replaced_by = ? WHERE id = ?",
                params![self.clock.now(), new_id, id],
            )?;
        }
        Ok(old)
    }

    /// Where a phone's app can take things over from (`restoreSources`), as phones are told (`restoreOut`). From
    /// 0.35.3 that's any removed install of an app in the same entry of the app list, so a person's old Contacts, Phone
    /// or Messages install is offered to their new Plenty Talk, and the other way round (they keep the same collections).
    pub fn restore_out(&self, device_id: &str) -> rusqlite::Result<Value> {
        let Some(d) = self.device_full(device_id)? else {
            return Ok(json!([]));
        };
        let Some(app) = d.app.clone() else {
            return Ok(json!([]));
        };
        let own = prefix_of(&d.id);
        let entry = crate::apps::entry_for(&app).map(|e| e.key);
        let same_app = |x: &Option<String>| match (x.as_deref(), entry) {
            (Some(a), Some(k)) => a == app || crate::apps::entry_for(a).map(|e| e.key) == Some(k),
            (Some(a), None) => a == app,
            (None, _) => false,
        };
        let mut st = self.db.prepare(&format!("SELECT {DEVICE_COLS} FROM devices WHERE person = ? AND removed IS NOT NULL ORDER BY removed DESC"))?;
        let rows: Vec<DeviceRow> = st
            .query_map(params![d.person], |r| self.device_row(r))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter(|x| same_app(&x.app))
            .collect();
        let mut out = Vec::new();
        for x in rows {
            let prefix = prefix_of(&x.id);
            if prefix == own {
                continue;
            }
            let n: i64 = self.db.query_row(
                "SELECT COUNT(*) AS n FROM records WHERE owner = ? AND deleted = 0 AND substr(id, 1, ?) = ?",
                params![d.person, i64::try_from(prefix.chars().count()).unwrap_or(13), prefix],
                |r| r.get(0),
            )?;
            if n > 0 {
                let same_phone = d.grp.is_some() && x.grp == d.grp;
                out.push(json!({ "prefix": prefix, "name": x.name, "removed": x.removed, "replaced": x.replaced_by.is_some(), "samePhone": same_phone, "records": n }));
            }
        }
        Ok(Value::Array(out))
    }

    // ---- join codes (only their hashes are kept) ----

    /// A new join code (`addInvite`).
    pub fn add_invite(
        &self,
        code: &str,
        person: Option<&str>,
        ttl_ms: i64,
    ) -> rusqlite::Result<()> {
        let now = self.clock.now();
        self.db
            .execute("DELETE FROM invites WHERE expires < ?", params![now])?;
        self.db.execute(
            "INSERT INTO invites (hash, person, made, expires) VALUES (?, ?, ?, ?)",
            params![b64u(&sha256(code.as_bytes())), person, now, now + ttl_ms],
        )?;
        Ok(())
    }

    /// Uses a join code for a phone, if it's still good (`useInvite`).
    pub fn use_invite(&self, code: &str, device_id: &str) -> rusqlite::Result<bool> {
        let hash = b64u(&sha256(code.as_bytes()));
        let ok = self.peek_invite(code)?.is_some();
        if ok {
            self.db.execute(
                "UPDATE invites SET used_by = ? WHERE hash = ?",
                params![device_id, hash],
            )?;
        }
        Ok(ok)
    }

    /// A join code that's still good: who it's for and when it runs out (`peekInvite`).
    pub fn peek_invite(&self, code: &str) -> rusqlite::Result<Option<(Option<String>, i64)>> {
        let hash = b64u(&sha256(code.as_bytes()));
        let r: Option<(Option<String>, i64, Option<String>)> = self
            .db
            .query_row(
                "SELECT person, expires, used_by FROM invites WHERE hash = ?",
                params![hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        Ok(
            r.filter(|(_, exp, used)| used.is_none() && *exp >= self.clock.now())
                .map(|(p, e, _)| (p, e)),
        )
    }

    // ---- web sessions (hashes of the cookie only) ----

    /// A new sign-in (`addSession`).
    pub fn add_session(
        &self,
        token: &str,
        ttl_ms: i64,
        label: Option<&str>,
        person: Option<&str>,
    ) -> rusqlite::Result<()> {
        let now = self.clock.now();
        self.db
            .execute("DELETE FROM sessions WHERE expires < ?", params![now])?;
        self.db.execute(
            "INSERT INTO sessions (hash, made, expires, label, person, seen) VALUES (?, ?, ?, ?, ?, ?)",
            params![b64u(&sha256(token.as_bytes())), now, now + ttl_ms, label, person, now],
        )?;
        Ok(())
    }

    /// A sign-in that's still good, and whose it is (`session`).
    pub fn session(&self, token: &str) -> rusqlite::Result<Option<Option<String>>> {
        let h = b64u(&sha256(token.as_bytes()));
        let now = self.clock.now();
        let r: Option<(i64, i64, Option<i64>, Option<String>)> = self
            .db
            .query_row(
                "SELECT made, expires, seen, person FROM sessions WHERE hash = ?",
                params![h],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((made, expires, seen, person)) = r else {
            return Ok(None);
        };
        if expires < now {
            return Ok(None);
        }
        if seen.unwrap_or(made) < now - SESSION_IDLE {
            self.db
                .execute("DELETE FROM sessions WHERE hash = ?", params![h])?;
            return Ok(None);
        }
        if seen.unwrap_or(0) < now - 60_000 {
            self.db.execute(
                "UPDATE sessions SET seen = ? WHERE hash = ?",
                params![now, h],
            )?;
        }
        Ok(Some(person))
    }

    /// Ends someone's sign-ins (`dropSessionsOf`).
    pub fn drop_sessions_of(&self, person: &str) -> rusqlite::Result<()> {
        self.db
            .execute("DELETE FROM sessions WHERE person = ?", params![person])?;
        Ok(())
    }

    /// The household's change counter (`rev`).
    pub fn rev(&self) -> rusqlite::Result<i64> {
        Ok(self.meta_get("rev")?.and_then(|v| v.as_i64()).unwrap_or(0))
    }
}

impl Store {
    /// Every phone still on (or every one, `all`), oldest first (`devices`).
    pub fn devices(&self, all: bool) -> rusqlite::Result<Vec<DeviceRow>> {
        let sql = format!(
            "SELECT {DEVICE_COLS} FROM devices {} ORDER BY added",
            if all { "" } else { "WHERE removed IS NULL" }
        );
        let mut st = self.db.prepare(&sql)?;
        let rows = st.query_map([], |r| self.device_row(r))?;
        rows.collect()
    }

    /// Which collections a phone syncs (`colls`, read as `deviceRow` does).
    pub fn device_colls(&self, id: &str) -> rusqlite::Result<Vec<String>> {
        let c: Option<Option<String>> = self
            .db
            .query_row("SELECT colls FROM devices WHERE id = ?", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(c.flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// Renames a phone (`renameDevice`).
    pub fn rename_device(&self, id: &str, name: &str) -> rusqlite::Result<()> {
        let sealed = seal_column(self.key(), name, "device-name")?;
        self.db.execute(
            "UPDATE devices SET name = ? WHERE id = ?",
            params![sealed, id],
        )?;
        Ok(())
    }

    /// Renames a person (`renamePerson`).
    pub fn rename_person(&self, id: &str, name: &str) -> rusqlite::Result<()> {
        let sealed = seal_column(self.key(), name, "person-name")?;
        self.db.execute(
            "UPDATE people SET name = ? WHERE id = ?",
            params![sealed, id],
        )?;
        Ok(())
    }

    /// Their passphrase hash (`passOf`).
    pub fn pass_of(&self, id: &str) -> rusqlite::Result<Option<Value>> {
        let p: Option<Option<String>> = self
            .db
            .query_row("SELECT pass FROM people WHERE id = ?", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(p.flatten().and_then(|s| serde_json::from_str(&s).ok()))
    }

    /// Whether they may make view-only calendar links (`setFeedsAllowed`).
    pub fn set_feeds_allowed(&self, id: &str, on: bool) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE people SET feeds_off = ? WHERE id = ?",
            params![if on { None } else { Some(1) }, id],
        )?;
        Ok(())
    }

    /// Makes them an admin or not (`setAdmin`).
    pub fn set_admin(&self, id: &str, admin: bool) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE people SET admin = ? WHERE id = ?",
            params![i64::from(admin), id],
        )?;
        Ok(())
    }

    /// When their data is deleted (`setLeaving`).
    pub fn set_leaving(&self, id: &str, at: Option<i64>) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE people SET leave_at = ? WHERE id = ?",
            params![at, id],
        )?;
        Ok(())
    }

    /// How many things someone owns (`ownedCount`).
    pub fn owned_count(&self, id: &str) -> rusqlite::Result<i64> {
        self.db.query_row(
            "SELECT COUNT(*) AS n FROM records WHERE owner = ? AND deleted = 0",
            params![id],
            |r| r.get(0),
        )
    }

    /// Ends one sign-in (`dropSession`).
    pub fn drop_session(&self, token: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "DELETE FROM sessions WHERE hash = ?",
            params![b64u(&sha256(token.as_bytes()))],
        )?;
        Ok(())
    }

    /// Everyone's sign-ins but one (`dropSessionsExcept`).
    pub fn drop_sessions_except(&self, token: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "DELETE FROM sessions WHERE hash != ?",
            params![b64u(&sha256(token.as_bytes()))],
        )?;
        Ok(())
    }

    /// Live records per collection and owner (`counts`).
    pub fn counts(&self) -> rusqlite::Result<Vec<(String, String, i64)>> {
        let mut st = self.db.prepare(
            "SELECT coll, owner, COUNT(*) AS n FROM records WHERE deleted = 0 GROUP BY coll, owner",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect()
    }

    /// What everything takes (`storage`).
    pub fn storage(&self) -> rusqlite::Result<Value> {
        let q = |sql: &str| -> rusqlite::Result<i64> { self.db.query_row(sql, [], |r| r.get(0)) };
        Ok(json!({
            "files": q("SELECT COALESCE(SUM(size), 0) AS n FROM files")?,
            "records": q("SELECT COALESCE(SUM(LENGTH(data)), 0) AS n FROM records")?,
            "phoneBackups": q("SELECT COALESCE(SUM(size), 0) AS n FROM phone_backups")?,
            "parcels": q("SELECT COALESCE(SUM(size), 0) AS n FROM (SELECT size FROM parcels GROUP BY COALESCE(body, id))")?,
        }))
    }

    /// A parcel and its body go (`dropParcel`): the bytes stay until the last parcel using them goes.
    pub fn drop_parcel(&self, id: &str) -> rusqlite::Result<()> {
        let was: Option<Option<String>> = self
            .db
            .query_row("SELECT body FROM parcels WHERE id = ?", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        self.db
            .execute("DELETE FROM parcels WHERE id = ?", params![id])?;
        let _ = std::fs::remove_file(self.dir.join("parcels").join(format!("{id}.part")));
        let body = was.flatten().unwrap_or_else(|| id.to_string());
        let still = self
            .db
            .query_row(
                "SELECT 1 FROM parcels WHERE id = ? OR body = ?",
                params![body, body],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !still {
            let _ = std::fs::remove_file(self.dir.join("parcels").join(&body));
        }
        Ok(())
    }

    /// Takes someone off the server for good: their phones, sign-ins, codes, phone backups and everything they own
    /// (`removePerson`). Gives (records, phones).
    pub fn remove_person(&mut self, id: &str) -> rusqlite::Result<(usize, usize)> {
        let owned: Vec<(String, String, String)> = {
            let mut st = self
                .db
                .prepare("SELECT coll, id, share FROM records WHERE owner = ? AND deleted = 0")?;
            let r = st.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            r.collect::<rusqlite::Result<_>>()?
        };
        for (c, i, s) in &owned {
            self.put_record(c, i, id, s, true, None, Some("web"), false, None)?;
        }
        self.db.execute("DELETE FROM versions WHERE (coll, id) IN (SELECT coll, id FROM records WHERE owner = ?)", params![id])?;
        let devs: Vec<String> = {
            let mut st = self.db.prepare("SELECT id FROM devices WHERE person = ?")?;
            let r = st.query_map(params![id], |r| r.get(0))?;
            r.collect::<rusqlite::Result<_>>()?
        };
        for d in &devs {
            let backups: Vec<String> = {
                let mut st = self
                    .db
                    .prepare("SELECT id FROM phone_backups WHERE device = ?")?;
                let r = st.query_map(params![d], |r| r.get(0))?;
                r.collect::<rusqlite::Result<_>>()?
            };
            // each goes the usual way, so a big backup's file (0.31.0) goes with it
            for b in backups {
                self.delete_phone_backup(&b)?;
            }
            self.remove_device(d)?;
        }
        self.db
            .execute("DELETE FROM invites WHERE person = ?", params![id])?;
        self.db
            .execute("DELETE FROM hidden WHERE person = ?", params![id])?;
        self.db
            .execute("DELETE FROM file_people WHERE person = ?", params![id])?;
        let parcels: Vec<String> = {
            let mut st = self
                .db
                .prepare("SELECT id FROM parcels WHERE from_person = ? OR to_person = ?")?;
            let r = st.query_map(params![id, id], |r| r.get(0))?;
            r.collect::<rusqlite::Result<_>>()?
        };
        for p in parcels {
            self.drop_parcel(&p)?;
        }
        self.db
            .execute("DELETE FROM nowplaying WHERE person = ?", params![id])?;
        self.drop_sessions_of(id)?;
        self.db
            .execute("DELETE FROM people WHERE id = ?", params![id])?;
        Ok((owned.len(), devs.len()))
    }
}
