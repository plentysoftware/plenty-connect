//! The server's two addresses, at home and away (`src/addr.mjs`). Phones only use http:// at home, so an away
//! address is always https://.

use crate::net::{ip_of, is_home_address};

/// A host name (no port) only a home network has: an IP address at home, localhost, one word, or `.local` and the like.
pub fn home_name(host: &str) -> bool {
    let name = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_lowercase();
    let name = name.strip_suffix('.').unwrap_or(&name);
    if name.is_empty() {
        return false;
    }
    if ip_of(name).is_some() {
        return is_home_address(name);
    }
    name == "localhost"
        || !name.contains('.')
        || [
            ".localhost",
            ".local",
            ".lan",
            ".home.arpa",
            ".internal",
            ".ts.net",
        ]
        .iter()
        .any(|s| name.ends_with(s))
}

fn loop_name(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    h.starts_with("localhost") || h.starts_with("127.") || h == "::1"
}

/// `u.host`: the host, and the port when it isn't the scheme's own.
fn host_of(u: &url::Url) -> String {
    let h = u.host_str().unwrap_or_default();
    match u.port() {
        Some(p) => format!("{h}:{p}"),
        None => h.to_string(),
    }
}

/// An address typed on the web page or an admin's phone, tidied, or the words for what's wrong (`cleanAddress`).
/// An empty one is `Ok(None)`.
pub fn clean_address(typed: &str, away: bool) -> Result<Option<String>, &'static str> {
    let mut t = crate::jsstr::js_trim(typed).to_string();
    if t.is_empty() {
        return Ok(None);
    }
    if crate::jsstr::js_len(&t) > 300 {
        return Err("That address is too long.");
    }
    let has_scheme = t.find("://").is_some_and(|i| {
        let s = &t[..i];
        s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    });
    if !has_scheme {
        t = format!("{}{t}", if away { "https://" } else { "http://" });
    }
    let Ok(u) = url::Url::parse(&t) else {
        return Err("That doesn't look like a web address.");
    };
    if u.scheme() != "http" && u.scheme() != "https" {
        return Err("Use an http:// or https:// address.");
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err("Leave out the \"name@\" part.");
    }
    if u.query().is_some_and(|q| !q.is_empty()) || u.fragment().is_some_and(|f| !f.is_empty()) {
        return Err("Leave out anything after a \"?\" or \"#\".");
    }
    let home = home_name(u.host_str().unwrap_or_default());
    if away && u.scheme() == "http" {
        return Err(if home {
            "That's an address at home: put it in Local (at home). Public (away from home) needs an https:// address."
        } else {
            "Public (away from home) needs an https:// address (phones only use http:// at home)."
        });
    }
    if !away && u.scheme() == "http" && !home {
        return Err("Phones only use http:// for an address at home (like 192.168.1.20, a .local name or Tailscale). Put this one in Public (away from home), with https://.");
    }
    let path = u.path().trim_end_matches('/');
    Ok(Some(format!("{}://{}{path}", u.scheme(), host_of(&u))))
}

/// Where an address the page was opened with belongs (`placeOf`).
pub enum Place {
    /// At home (`loop`: the server's own computer, kept only while there's no better one).
    Home { addr: String, looped: bool },
    /// Away (always https).
    Away(String),
}

/// `placeOf(origin)`.
pub fn place_of(origin: &str) -> Option<Place> {
    let u = url::Url::parse(origin).ok()?;
    let host = u.host_str().filter(|h| !h.is_empty())?.to_string();
    let scheme_host = format!("{}://{}", u.scheme(), host_of(&u));
    if loop_name(&host) {
        return Some(Place::Home {
            addr: scheme_host,
            looped: true,
        });
    }
    if home_name(&host) {
        return Some(Place::Home {
            addr: scheme_host,
            looped: false,
        });
    }
    let port = u
        .port()
        .filter(|p| *p != 80 && *p != 443)
        .map(|p| format!(":{p}"))
        .unwrap_or_default();
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let shown = if host.starts_with('[') {
        format!("[{bare}]")
    } else {
        host.clone()
    };
    Some(Place::Away(format!("https://{shown}{port}")))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_tidied_as_addr_mjs_does() {
        assert_eq!(
            clean_address("192.168.1.20:8787/", false),
            Ok(Some("http://192.168.1.20:8787".into()))
        );
        assert_eq!(
            clean_address(" connect.example.com ", true),
            Ok(Some("https://connect.example.com".into()))
        );
        assert_eq!(clean_address("", true), Ok(None));
        assert!(clean_address("http://connect.example.com", true).is_err());
        assert!(clean_address("http://connect.example.com", false).is_err());
        assert!(clean_address("https://a@b.com", true).is_err());
        assert_eq!(
            clean_address("nas.local", false),
            Ok(Some("http://nas.local".into()))
        );
        assert!(matches!(
            place_of("http://192.168.1.20:8787"),
            Some(Place::Home { looped: false, .. })
        ));
        assert!(matches!(
            place_of("http://127.0.0.1:8787"),
            Some(Place::Home { looped: true, .. })
        ));
        assert!(
            matches!(place_of("http://connect.example.com:80"), Some(Place::Away(a)) if a == "https://connect.example.com")
        );
    }
}
