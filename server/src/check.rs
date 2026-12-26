//! `plenty-connect check`: a read-only summary of a data folder, the same text as `tools/data-summary.mjs` prints,
//! so the two can be compared on any copy. Counts only: never a name, a title or anything people wrote.

use crate::keys::{Keys, KeysError};
use plenty_crypto::atrest;
use plenty_crypto::encoding::unb64u;
use plenty_crypto::keys::Key;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::path::Path;

/// The tables Node makes, in its order (`server/docs/DATA.md`).
const TABLES: [&str; 20] = [
    "meta",
    "people",
    "devices",
    "invites",
    "records",
    "files",
    "sessions",
    "log",
    "versions",
    "nonces",
    "hidden",
    "feeds",
    "phone_backups",
    "file_refs",
    "parents",
    "file_people",
    "uploads",
    "inbox_keys",
    "parcels",
    "nowplaying",
];

/// Why a summary couldn't be made, in plain words.
#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    /// The keys.
    #[error(transparent)]
    Keys(#[from] KeysError),
    /// The database.
    #[error("The database in that folder can't be read ({0}).")]
    Database(#[from] rusqlite::Error),
}

/// Whether a blob opens under its label.
fn opens(key: Option<&Key>, blob: &[u8], label: &str) -> bool {
    key.is_some_and(|k| atrest::open(k, blob, label).is_ok())
}

/// Whether a text column reads (plain, or sealed and opens), as the Node summary counts it.
fn text_opens(key: Option<&Key>, v: Option<&str>, label: &str) -> bool {
    match (v, key) {
        (None, _) => true,
        (Some(v), _) if !atrest::is_sealed_text(v) => true,
        (Some(v), Some(k)) => atrest::open_text(k, v, label) != v,
        (Some(_), None) => false,
    }
}

/// "<n> of <total>".
fn of(n: usize, total: usize) -> String {
    format!("{n} of {total}")
}

/// The summary, as lines of text.
pub fn summary(dir: &Path) -> Result<String, CheckError> {
    let keys = Keys::read(dir)?;
    let key = keys.data_key.as_ref();
    let db = Connection::open_with_flags(dir.join("plenty.db"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut out: Vec<String> = Vec::new();
    out.push("Plenty Connect data summary (read only)".into());
    let yes = |f: &str| if keys.has(f) { "yes" } else { "no" };
    let data_key = if keys.has("dataKey") {
        "in keys.json"
    } else if keys.has("dataKeyFromFile") {
        "in its own file (PLENTY_DATA_KEY_FILE or PLENTY_KEY_DIR)"
    } else {
        "missing"
    };
    out.push(format!(
        "keys.json: serverId {}, data key {data_key}, boxKey {}, loginSecret {}",
        yes("serverId"),
        yes("boxKey"),
        yes("loginSecret")
    ));

    let have: Vec<String> = strings(&db, "SELECT name FROM sqlite_master WHERE type = 'table'")?;
    for t in TABLES {
        if !have.iter().any(|h| h == t) {
            out.push(format!("table {t}: missing"));
            continue;
        }
        let n: i64 = db.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))?;
        let cols = strings(&db, &format!("SELECT name FROM pragma_table_info('{t}')"))?.join(",");
        out.push(format!("table {t}: {n} rows; {cols}"));
    }
    let mut extra: Vec<&String> = have
        .iter()
        .filter(|t| !TABLES.contains(&t.as_str()) && !t.starts_with("sqlite_"))
        .collect();
    extra.sort();
    let extra: Vec<&str> = extra.iter().map(|s| s.as_str()).collect();
    out.push(format!(
        "other tables: {}",
        if extra.is_empty() {
            "none".into()
        } else {
            extra.join(",")
        }
    ));
    let idx = strings(&db, "SELECT name FROM sqlite_master WHERE type = 'index' AND name NOT LIKE 'sqlite_%' ORDER BY name")?;
    out.push(format!("indexes: {}", idx.join(",")));

    // meta
    let meta = rows(&db, "SELECT k, v FROM meta ORDER BY k", |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
    })?;
    let meta_open = meta
        .iter()
        .filter(|(k, v)| {
            k == "rev"
                || v.as_deref()
                    .and_then(|v| serde_json::from_str::<Value>(v).ok())
                    .and_then(|v| {
                        v.get("$sealed")
                            .and_then(Value::as_str)
                            .and_then(|s| unb64u(s).ok())
                    })
                    .is_some_and(|blob| opens(key, &blob, &format!("meta/{k}")))
        })
        .count();
    let names: Vec<&str> = meta.iter().map(|(k, _)| k.as_str()).collect();
    out.push(format!(
        "meta: {}; {} open",
        names.join(","),
        of(meta_open, meta.len())
    ));

    let people = rows(&db, "SELECT name, admin FROM people", |r| {
        Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?))
    })?;
    let admins = people.iter().filter(|(_, a)| *a != 0).count();
    let named = people
        .iter()
        .filter(|(n, _)| text_opens(key, n.as_deref(), "person-name"))
        .count();
    out.push(format!(
        "people: {} ({admins} admins); names open {}",
        people.len(),
        of(named, people.len())
    ));

    let devices = rows(&db, "SELECT name, ip, removed FROM devices", |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<i64>>(2)?,
        ))
    })?;
    let removed = devices
        .iter()
        .filter(|d| d.2.is_some_and(|x| x != 0))
        .count();
    let names_open = devices
        .iter()
        .filter(|d| text_opens(key, d.0.as_deref(), "device-name"))
        .count();
    let ips_open = devices
        .iter()
        .filter(|d| text_opens(key, d.1.as_deref(), "device-ip"))
        .count();
    out.push(format!(
        "devices: {} ({removed} removed); names open {}; addresses open {}",
        devices.len(),
        of(names_open, devices.len()),
        of(ips_open, devices.len())
    ));

    let records = rows(
        &db,
        "SELECT coll, id, deleted, data FROM records ORDER BY coll",
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<Vec<u8>>>(3)?,
            ))
        },
    )?;
    let live: Vec<_> = records.iter().filter(|r| r.2 == 0).collect();
    let with_data: Vec<_> = live.iter().filter(|r| r.3.is_some()).collect();
    let data_open = with_data
        .iter()
        .filter(|r| {
            r.3.as_deref()
                .is_some_and(|b| opens(key, b, &format!("{}/{}", r.0, r.1)))
        })
        .count();
    out.push(format!(
        "records: {} live, {} deleted; data opens {}",
        live.len(),
        records.len() - live.len(),
        of(data_open, with_data.len())
    ));
    let mut by_coll: Vec<(String, usize)> = Vec::new();
    for r in &live {
        match by_coll.iter_mut().find(|(c, _)| *c == r.0) {
            Some((_, n)) => *n += 1,
            None => by_coll.push((r.0.clone(), 1)),
        }
    }
    let by: Vec<String> = by_coll.iter().map(|(c, n)| format!("{c} {n}")).collect();
    out.push(format!(
        "records by collection: {}",
        if by.is_empty() {
            "none".into()
        } else {
            by.join(", ")
        }
    ));

    let versions = rows(&db, "SELECT coll, id, data FROM versions", |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Vec<u8>>(2)?,
        ))
    })?;
    let v_open = versions
        .iter()
        .filter(|v| opens(key, &v.2, &format!("{}/{}", v.0, v.1)))
        .count();
    out.push(format!(
        "versions: {}; open {}",
        versions.len(),
        of(v_open, versions.len())
    ));

    let log = rows(&db, "SELECT detail FROM log", |r| {
        r.get::<_, Option<String>>(0)
    })?;
    let l_open = log
        .iter()
        .filter(|d| text_opens(key, d.as_deref(), "log"))
        .count();
    out.push(format!(
        "log: {}; open {}",
        log.len(),
        of(l_open, log.len())
    ));

    let feeds = rows(&db, "SELECT sealed FROM feeds", |r| {
        r.get::<_, Option<String>>(0)
    })?;
    let f_open = feeds
        .iter()
        .filter(|d| text_opens(key, d.as_deref(), "feed-token"))
        .count();
    out.push(format!(
        "feeds: {}; tokens open {}",
        feeds.len(),
        of(f_open, feeds.len())
    ));

    let backups = rows(&db, "SELECT name FROM phone_backups", |r| {
        r.get::<_, Option<String>>(0)
    })?;
    let b_open = backups
        .iter()
        .filter(|d| text_opens(key, d.as_deref(), "backup-name"))
        .count();
    out.push(format!(
        "phone backups: {}; names open {}",
        backups.len(),
        of(b_open, backups.len())
    ));

    let files = rows(&db, "SELECT hash, pieces FROM files", |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?))
    })?;
    let pieced = files.iter().filter(|f| f.1.is_some_and(|p| p != 0)).count();
    let on_disk = files
        .iter()
        .filter(|f| {
            let name = if f.1.is_some_and(|p| p != 0) {
                format!("{}.p000000", f.0)
            } else {
                f.0.clone()
            };
            dir.join("files").join(name).exists()
        })
        .count();
    out.push(format!(
        "files: {} ({pieced} in pieces); on disk {}",
        files.len(),
        of(on_disk, files.len())
    ));

    let parcels = rows(&db, "SELECT id, keys, name FROM parcels", |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    let p_open = parcels
        .iter()
        .filter(|p| {
            text_opens(key, p.1.as_deref(), &format!("parcel-keys/{}", p.0))
                && text_opens(key, p.2.as_deref(), &format!("parcel-name/{}", p.0))
        })
        .count();
    out.push(format!(
        "parcels: {}; keys and names open {}",
        parcels.len(),
        of(p_open, parcels.len())
    ));

    let np = rows(&db, "SELECT person, device, data FROM nowplaying", |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Vec<u8>>(2)?,
        ))
    })?;
    let n_open = np
        .iter()
        .filter(|x| opens(key, &x.2, &format!("nowplaying/{}/{}", x.0, x.1)))
        .count();
    out.push(format!(
        "now playing: {}; open {}",
        np.len(),
        of(n_open, np.len())
    ));
    Ok(out.join("\n"))
}

/// Every row's first column, as text.
fn strings(db: &Connection, sql: &str) -> Result<Vec<String>, rusqlite::Error> {
    rows(db, sql, |r| r.get::<_, String>(0))
}

/// Every row, read by `f`.
fn rows<T>(
    db: &Connection,
    sql: &str,
    f: impl FnMut(&rusqlite::Row<'_>) -> Result<T, rusqlite::Error>,
) -> Result<Vec<T>, rusqlite::Error> {
    let mut st = db.prepare(sql)?;
    let it = st.query_map([], f)?;
    it.collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn text_counts_as_the_node_summary_does() {
        let k = Key::from_slice(&[9; 32]).unwrap();
        let sealed = atrest::seal_text(&k, "Alice", "person-name").unwrap();
        assert!(text_opens(Some(&k), None, "person-name"), "nothing there");
        assert!(
            text_opens(Some(&k), Some("Alice"), "person-name"),
            "plain, from before 0.20.0"
        );
        assert!(text_opens(Some(&k), Some(&sealed), "person-name"));
        assert!(
            !text_opens(Some(&k), Some(&sealed), "device-name"),
            "another label"
        );
        assert!(!text_opens(None, Some(&sealed), "person-name"), "no key");
        assert_eq!(of(2, 3), "2 of 3");
    }

    #[test]
    fn a_folder_without_keys_says_so_in_plain_words() {
        let e = summary(Path::new("/nonexistent/plenty"))
            .err()
            .unwrap()
            .to_string();
        assert!(e.contains("keys.json can't be read"), "{e}");
    }
}
