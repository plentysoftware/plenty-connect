//! The away address's certificate (0.36.4, K5, Server health's Away address row): once a day the server opens a TLS
//! connection to its own away address, as a phone away from home would, checks the certificate against the usual
//! public authorities and reads when it runs out (its notAfter). Nothing is sent and no body is read: the handshake
//! is all. The answer is kept in meta `away-cert` (`{ at, host, ok, notAfter, problem }`); a check that couldn't
//! finish says so ("problem") and is tried again an hour later, and a new away address is checked at the next minute.
//! The store is never held while the network is used.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::app::App;
use crate::store::Store;

const KEY: &str = "away-cert";
const DAY: i64 = 86_400_000;
const HOUR: i64 = 3_600_000;
/// How long the connection and the handshake may take.
const WAIT: Duration = Duration::from_secs(5);
/// From this many days left, Home's Waiting for you says so.
pub const WARN_DAYS: i64 = 14;

/// The host and port of an away address (always https: the addresses page refuses http for away).
fn target(away: &str) -> Option<(String, u16)> {
    let rest = away.strip_prefix("https://")?;
    let hostport = rest.split(['/', '?', '#']).next().unwrap_or("");
    if hostport.is_empty() || hostport.contains('@') {
        return None;
    }
    if let Some(v6) = hostport.strip_prefix('[') {
        let (host, after) = v6.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None if after.is_empty() => 443,
            None => return None,
        };
        return Some((host.to_string(), port));
    }
    match hostport.rsplit_once(':') {
        Some((host, port)) => Some((host.to_string(), port.parse().ok()?)),
        None => Some((hostport.to_string(), 443)),
    }
}

/// One DER element at the start of `b`: its tag, its contents and what comes after it.
fn der(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let tag = *b.first()?;
    let first = *b.get(1)?;
    let (len, head) = if first < 0x80 {
        (usize::from(first), 2)
    } else {
        let n = usize::from(first & 0x7f);
        if n == 0 || n > 4 {
            return None;
        }
        let mut len = 0usize;
        for i in 0..n {
            len = (len << 8) | usize::from(*b.get(2 + i)?);
        }
        (len, 2 + n)
    };
    let body = b.get(head..head.checked_add(len)?)?;
    let after = b.get(head + len..)?;
    Some((tag, body, after))
}

fn digits(s: &[u8]) -> Option<i64> {
    if s.is_empty() || !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(s).ok()?.parse().ok()
}

/// A UTCTime (`YYMMDDHHMMSSZ`) or GeneralizedTime (`YYYYMMDDHHMMSSZ`) as ms since 1970.
fn der_time(tag: u8, t: &[u8]) -> Option<i64> {
    let (year, rest) = match tag {
        0x17 => {
            let yy = digits(t.get(0..2)?)?;
            (if yy >= 50 { 1900 + yy } else { 2000 + yy }, t.get(2..)?)
        }
        0x18 => (digits(t.get(0..4)?)?, t.get(4..)?),
        _ => return None,
    };
    if rest.len() != 11 || rest.last() != Some(&b'Z') {
        return None;
    }
    let part = |i: usize| rest.get(i..i + 2).and_then(digits);
    let (mo, d, h, mi, s) = (part(0)?, part(2)?, part(4)?, part(6)?, part(8)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    let days = crate::jsdate::days_from_civil(year, mo, d);
    Some(((days * 24 + h) * 60 + mi) * 60_000 + s * 1000)
}

/// A certificate's notAfter (X.509: Certificate › TBSCertificate › Validity), as ms since 1970.
pub fn not_after(cert: &[u8]) -> Option<i64> {
    let (_, whole, _) = der(cert)?;
    let (_, mut tbs, _) = der(whole)?;
    // the version is [0], when it's there
    if tbs.first() == Some(&0xa0) {
        tbs = der(tbs)?.2;
    }
    // the serial number, the signature's algorithm, the issuer, then the validity
    for _ in 0..3 {
        tbs = der(tbs)?.2;
    }
    let (tag, validity, _) = der(tbs)?;
    if tag != 0x30 {
        return None;
    }
    let (_, _, after_start) = der(validity)?;
    let (tag, end, _) = der(after_start)?;
    der_time(tag, end)
}

/// Opens TLS to the away address and reads its certificate's notAfter, or says in words why it couldn't.
fn check(host: &str, port: u16) -> Result<i64, String> {
    let couldnt = "Couldn't check the certificate".to_string();
    let at = (host, port)
        .to_socket_addrs()
        .map_err(|_| couldnt.clone())?
        .next()
        .ok_or_else(|| couldnt.clone())?;
    let mut tcp = TcpStream::connect_timeout(&at, WAIT).map_err(|_| couldnt.clone())?;
    let _ = tcp.set_read_timeout(Some(WAIT));
    let _ = tcp.set_write_timeout(Some(WAIT));
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| couldnt.clone())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name =
        rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|_| couldnt.clone())?;
    let mut conn =
        rustls::ClientConnection::new(Arc::new(cfg), name).map_err(|_| couldnt.clone())?;
    // the handshake only: nothing is asked for and no body is read
    let started = std::time::Instant::now();
    while conn.is_handshaking() {
        if started.elapsed() > WAIT * 2 {
            return Err(couldnt);
        }
        conn.complete_io(&mut tcp).map_err(|_| couldnt.clone())?;
    }
    let cert = conn
        .peer_certificates()
        .and_then(|c| c.first())
        .ok_or_else(|| couldnt.clone())?;
    let end = not_after(cert.as_ref()).ok_or_else(|| couldnt.clone())?;
    conn.send_close_notify();
    let _ = conn.complete_io(&mut tcp);
    Ok(end)
}

fn away_of(s: &Store) -> Option<String> {
    let house = s.house().ok().flatten();
    crate::web::addresses(house.as_ref())
        .get("away")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// The every-minute part: checks the away address's certificate once a day (an hour after a check that couldn't
/// finish, and straight away for a new address).
pub fn tick(app: &App) {
    let now = app.clock.now();
    let due = {
        let Ok(s) = app.store() else { return };
        let Some(away) = away_of(&s) else { return };
        let Some((host, port)) = target(&away) else {
            return;
        };
        let kept = s.meta_get(KEY).ok().flatten().unwrap_or(Value::Null);
        let same = kept.get("host").and_then(Value::as_str) == Some(away.as_str());
        let at = kept.get("at").and_then(Value::as_i64).unwrap_or(0);
        let ok = kept.get("ok").and_then(Value::as_bool) == Some(true);
        let wait = if ok { DAY } else { HOUR };
        if same && now - at < wait {
            return;
        }
        (away, host, port)
    };
    let (away, host, port) = due;
    let result = check(&host, port);
    let Ok(s) = app.store() else { return };
    // the address may have changed while the check ran: keep only an answer for the address there now
    if away_of(&s).as_deref() != Some(away.as_str()) {
        return;
    }
    let kept = match result {
        Ok(end) => json!({ "at": now, "host": away, "ok": true, "notAfter": end, "problem": null }),
        Err(words) => {
            json!({ "at": now, "host": away, "ok": false, "notAfter": null, "problem": words })
        }
    };
    let _ = s.meta_set(KEY, &kept);
}

/// Server health's line on it: `{ ok, notAfter, days, problem, checked }`, or null with no away address (or none
/// checked yet for the address there now).
pub fn summary(s: &Store, now: i64) -> Value {
    let Some(away) = away_of(s) else {
        return Value::Null;
    };
    let kept = s.meta_get(KEY).ok().flatten().unwrap_or(Value::Null);
    if kept.get("host").and_then(Value::as_str) != Some(away.as_str()) {
        return Value::Null;
    }
    let end = kept.get("notAfter").and_then(Value::as_i64);
    let days = end.map(|e| (e - now).div_euclid(DAY));
    json!({
        "ok": kept.get("ok").cloned().unwrap_or(Value::Bool(false)),
        "notAfter": end,
        "days": days,
        "warn": days.is_some_and(|d| d <= WARN_DAYS),
        "problem": kept.get("problem").cloned().unwrap_or(Value::Null),
        "checked": kept.get("at").cloned().unwrap_or(Value::Null),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex(h: &str) -> Vec<u8> {
        (0..h.len())
            .step_by(2)
            .filter_map(|i| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()))
            .collect()
    }

    #[test]
    fn reads_when_a_certificate_runs_out() {
        // a made-up self-signed certificate for connect.example.org, notAfter 30 Jan 2027 02:34:50 UTC
        let cert = unhex(CERT);
        assert_eq!(not_after(&cert), Some(1_801_276_490_000));
        let short: Vec<u8> = cert.iter().copied().take(40).collect();
        assert_eq!(not_after(&short), None, "cut short");
        assert_eq!(not_after(b""), None);
        assert_eq!(der_time(0x18, b"20270130023450Z"), Some(1_801_276_490_000));
        assert_eq!(der_time(0x17, b"270130023450Z"), Some(1_801_276_490_000));
        assert_eq!(der_time(0x17, b"271330023450Z"), None, "month 13");
    }

    #[test]
    fn away_addresses_to_host_and_port() {
        assert_eq!(
            target("https://connect.example.org"),
            Some(("connect.example.org".into(), 443))
        );
        assert_eq!(
            target("https://connect.example.org:8443/"),
            Some(("connect.example.org".into(), 8443))
        );
        assert_eq!(
            target("https://[2001:db8::1]:9443"),
            Some(("2001:db8::1".into(), 9443))
        );
        assert_eq!(target("http://connect.example.org"), None, "https only");
        assert_eq!(target("https://"), None);
        assert_eq!(target("https://a@b.example.org"), None);
    }

    const CERT: &str = concat!(
            "3082017030820116a003020102021472e7a07c4983fc8f3c33bf1007b03fa270046feb300a06082a8648ce3d04030230",
            "1e311c301a06035504030c13636f6e6e6563742e6578616d706c652e6f7267301e170d3236313233313032333435305a",
            "170d3237303133303032333435305a301e311c301a06035504030c13636f6e6e6563742e6578616d706c652e6f726730",
            "59301306072a8648ce3d020106082a8648ce3d03010703420004772a1878a8da876f260288774d64cb93d7833aff8bff",
            "042ac5ea2df61cbbc836191c8fc4b395d96dd624a043ee25b09d2579bbe2cd5b825cf5fc094963ab13e8a3323030301d",
            "0603551d0e0416041403f14b7e6ce2cc83f2d263c3369a222e3bec04dd300f0603551d130101ff040530030101ff300a",
            "06082a8648ce3d040302034800304502202de7e0841fcddfa3046896496cc6c390d3f82506635e2f6aa8028c3e40c3bd",
            "38022100a06e93c3997e2f64def7bc367018540422355d5017c49df08ce42e9f1cd0b031",
        );
}
