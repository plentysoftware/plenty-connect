//! Plenty Refuel's price and charger data, kept in its own file in the data folder (`refuel.db`), apart from
//! `plenty.db`: it belongs to the server, not to anyone (so it never counts towards a person's storage), it can all
//! be fetched again (except older history), and `plenty.db`'s schema stays the one the Node server makes. It's made
//! the first time an admin turns a state on.
//!
//! - `stations`: every station a source lists (the engine's [`Station`], as JSON), by state.
//! - `prices`: each station's current price per fuel and day (today, WA's tomorrow, Victoria's yesterday), with
//!   `changed`, the server's time it last changed (what `?since=` reads).
//! - `history`: **changes only** (a new row only when a price changes), kept for the admin's months.
//! - `chargers`: the merged charger list, one row a state, with its ETag.
//! - `kv`: small things (a source's fuel ids, its last good charger list, the ETags of station lists).

use refuel::chargers::Site;
use refuel::fuel::Fuel;
use refuel::prices::{Day, Price, Station};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The file's name in the data folder.
pub const FILE: &str = "refuel.db";

const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS stations (id TEXT PRIMARY KEY, src TEXT NOT NULL, state TEXT NOT NULL, data TEXT NOT NULL, seen INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS stations_state ON stations (state);
CREATE TABLE IF NOT EXISTS prices (station TEXT NOT NULL, fuel TEXT NOT NULL, day TEXT NOT NULL, price INTEGER NOT NULL,
  at INTEGER NOT NULL, out INTEGER NOT NULL, state TEXT NOT NULL, changed INTEGER NOT NULL, PRIMARY KEY (station, fuel, day));
CREATE INDEX IF NOT EXISTS prices_changed ON prices (state, changed);
CREATE TABLE IF NOT EXISTS history (station TEXT NOT NULL, fuel TEXT NOT NULL, price INTEGER NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (station, fuel, at));
CREATE TABLE IF NOT EXISTS chargers (state TEXT PRIMARY KEY, data TEXT NOT NULL, etag TEXT NOT NULL, count INTEGER NOT NULL, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);
";

/// The open file.
pub struct Db {
    /// The connection.
    pub db: Connection,
}

/// Where the file is.
pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// A fuel's id as stored and as phones send it (`u91`, `premium_diesel`).
pub fn fuel_id(f: Fuel) -> String {
    match serde_json::to_value(f) {
        Ok(Value::String(s)) => s,
        _ => String::new(),
    }
}

/// A fuel from its id (any case).
pub fn fuel_of(s: &str) -> Option<Fuel> {
    serde_json::from_value(Value::String(s.trim().to_ascii_lowercase())).ok()
}

fn day_id(d: Day) -> &'static str {
    match d {
        Day::Today => "today",
        Day::Tomorrow => "tomorrow",
        Day::Yesterday => "yesterday",
    }
}

fn day_of(s: &str) -> Day {
    match s {
        "tomorrow" => Day::Tomorrow,
        "yesterday" => Day::Yesterday,
        _ => Day::Today,
    }
}

/// An ETag over some bytes: the first 16 bytes of their sha256, quoted.
pub fn etag(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(bytes);
    format!("\"{}\"", crate::hex(d.get(..16).unwrap_or_default()))
}

impl Db {
    /// Opens the file (made if it isn't there and `make`; `None` when it isn't there and not `make`).
    pub fn open(dir: &Path, make: bool) -> rusqlite::Result<Option<Db>> {
        let p = path(dir);
        if !make && !p.exists() {
            return Ok(None);
        }
        let db = Connection::open(&p)?;
        db.busy_timeout(std::time::Duration::from_secs(10))?;
        db.execute_batch(SCHEMA)?;
        // only the server's own user (as `lock_down` keeps plenty.db; umask 077 covers the rest)
        for f in [FILE, "refuel.db-wal", "refuel.db-shm"] {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir.join(f), std::fs::Permissions::from_mode(0o600));
        }
        Ok(Some(Db { db }))
    }

    /// A small value.
    pub fn get(&self, k: &str) -> rusqlite::Result<Option<String>> {
        self.db
            .query_row("SELECT v FROM kv WHERE k = ?", params![k], |r| r.get(0))
            .optional()
    }

    /// Keeps a small value.
    pub fn put(&self, k: &str, v: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO kv (k, v) VALUES (?, ?) ON CONFLICT (k) DO UPDATE SET v = excluded.v",
            params![k, v],
        )?;
        Ok(())
    }

    /// Keeps a source's stations (positionless ones left out), and works out each state's list's ETag again.
    pub fn put_stations(
        &mut self,
        src: &str,
        list: &[Station],
        now: i64,
    ) -> rusqlite::Result<usize> {
        let tx = self.db.transaction()?;
        let mut n = 0;
        let mut states: Vec<String> = Vec::new();
        {
            let mut st = tx.prepare(
                "INSERT INTO stations (id, src, state, data, seen) VALUES (?, ?, ?, ?, ?)
                 ON CONFLICT (id) DO UPDATE SET src = excluded.src, state = excluded.state, data = excluded.data, seen = excluded.seen",
            )?;
            for s in list {
                if s.id.is_empty() || (s.lat == 0.0 && s.lon == 0.0) {
                    continue;
                }
                let state = s.state.to_ascii_uppercase();
                let data = serde_json::to_string(s).unwrap_or_default();
                st.execute(params![s.id, src, state, data, now])?;
                if !states.contains(&state) {
                    states.push(state);
                }
                n += 1;
            }
        }
        tx.commit()?;
        for s in states {
            let tag = etag(self.stations_json(&s)?.as_bytes());
            self.put(&format!("stations-etag:{s}"), &tag)?;
        }
        Ok(n)
    }

    /// A state's stations, as the JSON array phones get.
    pub fn stations_json(&self, state: &str) -> rusqlite::Result<String> {
        let mut st = self
            .db
            .prepare("SELECT data FROM stations WHERE state = ? ORDER BY id")?;
        let rows: Vec<String> = st
            .query_map(params![state], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(format!("[{}]", rows.join(",")))
    }

    /// A state's stations.
    pub fn stations(&self, state: &str) -> rusqlite::Result<Vec<Station>> {
        let mut st = self
            .db
            .prepare("SELECT data FROM stations WHERE state = ? ORDER BY id")?;
        let rows: Vec<String> = st
            .query_map(params![state], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .iter()
            .filter_map(|d| serde_json::from_str(d).ok())
            .collect())
    }

    /// One station.
    pub fn station(&self, id: &str) -> rusqlite::Result<Option<Station>> {
        let d: Option<String> = self
            .db
            .query_row("SELECT data FROM stations WHERE id = ?", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(d.and_then(|d| serde_json::from_str(&d).ok()))
    }

    /// How many stations each source has.
    pub fn station_count(&self, src: &str) -> rusqlite::Result<i64> {
        self.db.query_row(
            "SELECT COUNT(*) FROM stations WHERE src = ?",
            params![src],
            |r| r.get(0),
        )
    }

    /// Keeps prices seen now: a price that's new or different is marked changed now, and a change of today's (or
    /// Victoria's yesterday's) price goes into the history. Prices for stations the server doesn't know are left
    /// out. Gives how many changed.
    pub fn put_prices(&mut self, list: &[Price], now: i64) -> rusqlite::Result<usize> {
        let tx = self.db.transaction()?;
        let mut changed = 0;
        {
            let mut state_of = tx.prepare("SELECT state FROM stations WHERE id = ?")?;
            let mut old = tx.prepare(
                "SELECT price, at, out FROM prices WHERE station = ? AND fuel = ? AND day = ?",
            )?;
            let mut put = tx.prepare(
                "INSERT INTO prices (station, fuel, day, price, at, out, state, changed) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT (station, fuel, day) DO UPDATE SET price = excluded.price, at = excluded.at, out = excluded.out,
                 state = excluded.state, changed = excluded.changed",
            )?;
            let mut last = tx.prepare(
                "SELECT price, at FROM history WHERE station = ? AND fuel = ? ORDER BY at DESC LIMIT 1",
            )?;
            let mut keep = tx.prepare(
                "INSERT OR IGNORE INTO history (station, fuel, price, at) VALUES (?, ?, ?, ?)",
            )?;
            for p in list {
                let Some(state): Option<String> = state_of
                    .query_row(params![p.station], |r| r.get(0))
                    .optional()?
                else {
                    continue;
                };
                let (fuel, day) = (fuel_id(p.fuel), day_id(p.day));
                let was: Option<(i64, i64, bool)> = old
                    .query_row(params![p.station, fuel, day], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })
                    .optional()?;
                if was == Some((p.price, p.at, p.out)) {
                    continue;
                }
                put.execute(params![
                    p.station, fuel, day, p.price, p.at, p.out, state, now
                ])?;
                changed += 1;
                if p.out || p.price <= 0 || p.day == Day::Tomorrow {
                    continue;
                }
                let prev: Option<(i64, i64)> = last
                    .query_row(params![p.station, fuel], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                match prev {
                    Some((price, at)) if price == p.price || p.at < at => {}
                    _ => {
                        keep.execute(params![p.station, fuel, p.price, p.at])?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(changed)
    }

    /// A state's prices changed after `since` (all of them for 0).
    pub fn prices_since(&self, state: &str, since: i64) -> rusqlite::Result<Vec<Price>> {
        let mut st = self.db.prepare(
            "SELECT station, fuel, day, price, at, out FROM prices WHERE state = ? AND changed > ? ORDER BY station, fuel, day",
        )?;
        let rows = st.query_map(params![state, since], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, bool>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            let (station, fuel, day, price, at, gone) = r?;
            if let Some(fuel) = fuel_of(&fuel) {
                out.push(Price {
                    station,
                    fuel,
                    price,
                    at,
                    day: day_of(&day),
                    out: gone,
                });
            }
        }
        Ok(out)
    }

    /// Current prices (today's or Victoria's yesterday's, in stock) of one fuel at these stations.
    pub fn current(
        &self,
        stations: &[String],
        fuel: Fuel,
    ) -> rusqlite::Result<Vec<(String, i64, i64)>> {
        let f = fuel_id(fuel);
        let mut st = self.db.prepare(
            "SELECT price, at FROM prices WHERE station = ? AND fuel = ? AND day != 'tomorrow' AND out = 0 AND price > 0 ORDER BY at DESC LIMIT 1",
        )?;
        let mut out = Vec::new();
        for s in stations {
            if let Some((p, at)) = st
                .query_row(params![s, f], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                })
                .optional()?
            {
                out.push((s.clone(), p, at));
            }
        }
        Ok(out)
    }

    /// The changes of one station's fuel from `from` on, with the one in effect at `from` first.
    pub fn history(
        &self,
        station: &str,
        fuel: Fuel,
        from: i64,
    ) -> rusqlite::Result<Vec<(i64, i64)>> {
        let f = fuel_id(fuel);
        let before: Option<(i64, i64)> = self
            .db
            .query_row(
                "SELECT at, price FROM history WHERE station = ? AND fuel = ? AND at <= ? ORDER BY at DESC LIMIT 1",
                params![station, f, from],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let mut st = self.db.prepare(
            "SELECT at, price FROM history WHERE station = ? AND fuel = ? AND at > ? ORDER BY at",
        )?;
        let rest: Vec<(i64, i64)> = st
            .query_map(params![station, f, from], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(before.into_iter().chain(rest).collect())
    }

    /// Drops history from before `keep_from`, keeping the change in effect then (so the price at `keep_from` is
    /// known). Gives how many went.
    pub fn prune(&self, keep_from: i64) -> rusqlite::Result<usize> {
        self.db.execute(
            "DELETE FROM history WHERE at < ?1 AND EXISTS (SELECT 1 FROM history h2 WHERE h2.station = history.station
             AND h2.fuel = history.fuel AND h2.at > history.at AND h2.at <= ?1)",
            params![keep_from],
        )
    }

    /// How many history rows there are.
    pub fn history_count(&self) -> rusqlite::Result<i64> {
        self.db
            .query_row("SELECT COUNT(*) FROM history", [], |r| r.get(0))
    }

    /// Keeps a state's merged chargers, with a new ETag only when they changed.
    pub fn put_chargers(&self, state: &str, sites: &[Site], now: i64) -> rusqlite::Result<()> {
        let data = serde_json::to_string(sites).unwrap_or_else(|_| "[]".into());
        let tag = etag(data.as_bytes());
        self.db.execute(
            "INSERT INTO chargers (state, data, etag, count, at) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (state) DO UPDATE SET data = excluded.data, etag = excluded.etag, count = excluded.count, at = excluded.at",
            params![state, data, tag, i64::try_from(sites.len()).unwrap_or(0), now],
        )?;
        Ok(())
    }

    /// A state's chargers: the JSON array, its ETag and when it was made.
    pub fn chargers(&self, state: &str) -> rusqlite::Result<Option<(String, String, i64)>> {
        self.db
            .query_row(
                "SELECT data, etag, at FROM chargers WHERE state = ?",
                params![state],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
    }

    /// How many chargers there are, across states (a site near a border is in both).
    pub fn charger_count(&self) -> rusqlite::Result<i64> {
        self.db
            .query_row("SELECT COALESCE(SUM(count), 0) FROM chargers", [], |r| {
                r.get(0)
            })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pc-refuel-{}",
            crate::hex(&plenty_crypto::keys::random_bytes(4))
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn station(id: &str) -> Station {
        Station {
            id: id.into(),
            state: "QLD".into(),
            brand: "Puma".into(),
            name: "Puma Made Up".into(),
            address: String::new(),
            lat: -19.25,
            lon: 146.75,
            hours: None,
        }
    }

    fn price(station: &str, p: i64, at: i64) -> Price {
        Price {
            station: station.into(),
            fuel: Fuel::U91,
            price: p,
            at,
            day: Day::Today,
            out: false,
        }
    }

    #[test]
    fn only_changes_go_into_the_history_and_since_reads_the_servers_time() {
        let d = dir();
        assert!(
            Db::open(&d, false).unwrap().is_none(),
            "not made until asked"
        );
        let mut db = Db::open(&d, true).unwrap().unwrap();
        assert_eq!(
            db.put_stations("qld", &[station("qld:1"), station("qld:2")], 10)
                .unwrap(),
            2
        );
        let tag = db.get("stations-etag:QLD").unwrap().unwrap();
        db.put_stations("qld", &[station("qld:1")], 20).unwrap();
        assert_eq!(
            db.get("stations-etag:QLD").unwrap().unwrap(),
            tag,
            "the same list, the same ETag"
        );
        assert_eq!(
            db.put_prices(&[price("qld:1", 1969, 100), price("nope", 1, 1)], 1_000)
                .unwrap(),
            1
        );
        assert_eq!(
            db.put_prices(&[price("qld:1", 1969, 100)], 2_000).unwrap(),
            0,
            "nothing new"
        );
        assert_eq!(
            db.put_prices(&[price("qld:1", 1969, 150)], 3_000).unwrap(),
            1,
            "a new time"
        );
        assert_eq!(
            db.put_prices(&[price("qld:1", 1949, 200)], 4_000).unwrap(),
            1
        );
        assert_eq!(
            db.history_count().unwrap(),
            2,
            "the same price isn't kept twice"
        );
        assert_eq!(db.prices_since("QLD", 3_500).unwrap().len(), 1);
        assert_eq!(db.prices_since("QLD", 4_000).unwrap().len(), 0);
        assert_eq!(db.prices_since("NSW", 0).unwrap().len(), 0);
        assert_eq!(
            db.history("qld:1", Fuel::U91, 120).unwrap(),
            vec![(100, 1969), (200, 1949)]
        );
        assert_eq!(
            db.current(&["qld:1".into()], Fuel::U91).unwrap(),
            vec![("qld:1".into(), 1949, 200)]
        );
        // pruning keeps the change in effect at the cut
        db.put_prices(&[price("qld:1", 1929, 300)], 5_000).unwrap();
        assert_eq!(db.prune(250).unwrap(), 1);
        assert_eq!(
            db.history("qld:1", Fuel::U91, 0).unwrap(),
            vec![(200, 1949), (300, 1929)]
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn fuel_ids_are_the_engines() {
        assert_eq!(fuel_id(Fuel::PremiumDiesel), "premium_diesel");
        assert_eq!(fuel_of("U91"), Some(Fuel::U91));
        assert_eq!(fuel_of("petrol"), None);
    }
}
