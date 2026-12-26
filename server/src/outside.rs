//! Requests the server makes to the world (`server.mjs` `fetchFn`): through `ureq` with rustls. In the black-box
//! tests' server they go to the suite's pretend web instead (`/__test/web`), with the address asked for in
//! `X-Plenty-Test-Url` and the method in `X-Plenty-Test-Method`, or nowhere at all when none is set.

use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where outgoing requests go.
#[derive(Clone, Default)]
pub enum Web {
    /// The real network.
    #[default]
    Real,
    /// The tests' pretend web (`None`: no network). Only the black-box fixtures make one (`test-fixtures`).
    #[cfg_attr(not(feature = "test-fixtures"), allow(dead_code))]
    Pretend(Arc<Mutex<Option<String>>>),
}

/// An answer from outside.
pub struct Reply {
    /// Its status.
    pub status: u16,
    /// Its headers (lower-case names).
    pub headers: Vec<(String, String)>,
    /// Its body.
    pub body: Vec<u8>,
}

impl Reply {
    /// `r.ok`.
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

impl Web {
    /// Fetches `url` (`fetchFn`): no redirects followed, `timeout` for the whole of it. `Err` is the fetch failing
    /// (Node's words for that are "fetch failed").
    pub fn fetch(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: Option<&[u8]>,
        timeout: Duration,
        extra: &[(&str, &str)],
    ) -> Result<Reply, String> {
        let (target, mut hs): (String, Vec<(String, String)>) = match self {
            Web::Real => (
                url.to_string(),
                headers
                    .iter()
                    .map(|(k, v)| ((*k).to_string(), v.clone()))
                    .collect(),
            ),
            Web::Pretend(at) => {
                let Some(base) = at.lock().ok().and_then(|w| w.clone()) else {
                    return Err("fetch failed".into());
                };
                let mut h: Vec<(String, String)> = headers
                    .iter()
                    .map(|(k, v)| ((*k).to_string(), v.clone()))
                    .collect();
                h.push(("x-plenty-test-url".into(), url.to_string()));
                h.push(("x-plenty-test-method".into(), method.to_string()));
                (base, h)
            }
        };
        if matches!(self, Web::Pretend(_)) {
            hs.extend(
                extra
                    .iter()
                    .map(|(k, v)| ((*k).to_string(), (*v).to_string())),
            );
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        let mut req = ureq::http::Request::builder().method(method).uri(&target);
        for (k, v) in &hs {
            req = req.header(k.as_str(), v.as_str());
        }
        let req = req
            .body(body.map(<[u8]>::to_vec).unwrap_or_default())
            .map_err(|_| "fetch failed".to_string())?;
        let mut resp = agent.run(req).map_err(|e| {
            if matches!(e, ureq::Error::Timeout(_)) {
                "timeout".to_string()
            } else {
                "fetch failed".to_string()
            }
        })?;
        let status = resp.status().as_u16();
        let headers = resp
            .headers()
            .iter()
            .filter_map(|(k, v)| {
                v.to_str()
                    .ok()
                    .map(|v| (k.as_str().to_string(), v.to_string()))
            })
            .collect();
        let body = resp
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| "fetch failed".to_string())?;
        Ok(Reply {
            status,
            headers,
            body,
        })
    }
}

/// Why a guarded fetch didn't happen (`fetchguard.mjs`).
#[derive(Debug)]
pub enum Refused {
    /// The address (or one the name has, or a redirect's) may not be fetched: the words say why.
    Blocked(String),
    /// Bigger than allowed (`too-big`).
    TooBig,
    /// No answer in time (`AbortError`).
    Timeout,
    /// The network failed.
    Net,
}

const BLOCKED: &str = "That address is on a private network.";

/// A name lookup that gives only addresses that may be fetched: every address the name has must be fine
/// (`guardedLookup`), so a name with one public and one private address is refused.
#[derive(Debug)]
struct Guarded {
    home: bool,
    blocked: Arc<std::sync::atomic::AtomicBool>,
}

impl ureq::unversioned::resolver::Resolver for Guarded {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let all = ureq::unversioned::resolver::DefaultResolver::default()
            .resolve(uri, config, timeout)?;
        if all.is_empty()
            || all
                .iter()
                .any(|a| !crate::fetchable::fetchable_address(&a.ip().to_string(), self.home))
        {
            self.blocked
                .store(true, std::sync::atomic::Ordering::SeqCst);
            return Err(ureq::Error::HostNotFound);
        }
        Ok(all)
    }
}

impl Web {
    /// GET `url` the guarded way (`guardedGet`): only addresses that may be fetched, every redirect (up to 3) checked
    /// again, read up to `max` bytes, `timeout` for all of it. In the tests' server: through the pretend web, with
    /// whether it may reach the home network in `X-Plenty-Test-Home` (as `start-node.mjs` `linkGet`).
    pub fn guarded_get(
        &self,
        url: &str,
        home: bool,
        timeout: Duration,
        max: usize,
        headers: &[(&str, String)],
    ) -> Result<Reply, Refused> {
        if let Web::Pretend(_) = self {
            return self
                .fetch(
                    "GET",
                    url,
                    headers,
                    None,
                    timeout,
                    &[("x-plenty-test-home", if home { "1" } else { "0" })],
                )
                .map_err(|_| Refused::Net);
        }
        let deadline = std::time::Instant::now() + timeout;
        let mut u = url::Url::parse(url).map_err(|_| Refused::Net)?;
        for hop in 0.. {
            if u.scheme() != "http" && u.scheme() != "https" {
                return Err(Refused::Blocked("Only http and https links work.".into()));
            }
            if !u.username().is_empty() || u.password().is_some() {
                return Err(Refused::Blocked(
                    "Leave the sign-in out of the link.".into(),
                ));
            }
            let host = u
                .host_str()
                .unwrap_or("")
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_string();
            // a plain address never goes through the lookup: checked here
            if host.parse::<std::net::IpAddr>().is_ok()
                && !crate::fetchable::fetchable_address(&host, home)
            {
                return Err(Refused::Blocked(BLOCKED.into()));
            }
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(Refused::Timeout);
            }
            let blocked = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let config = ureq::Agent::config_builder()
                .timeout_global(Some(left))
                .max_redirects(0)
                .http_status_as_error(false)
                .proxy(None)
                .build();
            let agent = ureq::Agent::with_parts(
                config,
                ureq::unversioned::transport::DefaultConnector::new(),
                Guarded {
                    home,
                    blocked: Arc::clone(&blocked),
                },
            );
            let mut req = agent.get(u.as_str()).header("user-agent", "PlentyConnect");
            for (k, v) in headers {
                req = req.header(*k, v.as_str());
            }
            let mut resp = match req.call() {
                Ok(r) => r,
                Err(_) if blocked.load(std::sync::atomic::Ordering::SeqCst) => {
                    return Err(Refused::Blocked(BLOCKED.into()))
                }
                Err(ureq::Error::Timeout(_)) => return Err(Refused::Timeout),
                Err(_) => return Err(Refused::Net),
            };
            let status = resp.status().as_u16();
            let hs: Vec<(String, String)> = resp
                .headers()
                .iter()
                .filter_map(|(k, v)| {
                    v.to_str()
                        .ok()
                        .map(|v| (k.as_str().to_string(), v.to_string()))
                })
                .collect();
            let location = hs
                .iter()
                .find(|(k, _)| k == "location")
                .map(|(_, v)| v.clone())
                .filter(|l| !l.is_empty());
            if [301, 302, 303, 307, 308].contains(&status) {
                if let Some(l) = location {
                    if hop >= 3 {
                        return Err(Refused::Blocked(
                            "That link sends you on too many times.".into(),
                        ));
                    }
                    u = u.join(&l).map_err(|_| Refused::Net)?;
                    continue;
                }
            }
            if (300..400).contains(&status) {
                return Ok(Reply {
                    status,
                    headers: hs,
                    body: Vec::new(),
                });
            }
            let len: u64 = hs
                .iter()
                .find(|(k, _)| k == "content-length")
                .and_then(|(_, v)| v.trim().parse().ok())
                .unwrap_or(0);
            if len > max as u64 {
                return Err(Refused::TooBig);
            }
            let mut body = Vec::new();
            let read = std::io::Read::read_to_end(
                &mut std::io::Read::take(resp.body_mut().as_reader(), max as u64 + 1),
                &mut body,
            );
            match read {
                Ok(_) if body.len() > max => return Err(Refused::TooBig),
                Ok(_) => {
                    return Ok(Reply {
                        status,
                        headers: hs,
                        body,
                    })
                }
                Err(_) if std::time::Instant::now() >= deadline => return Err(Refused::Timeout),
                Err(_) => return Err(Refused::Net),
            }
        }
        Err(Refused::Net)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reaches GitHub: run by hand"]
    fn reaches_github() {
        let r = Web::Real.fetch(
            "GET",
            "https://api.github.com/repos/plentysoftware/plenty-connect/releases/latest",
            &[
                ("accept", "application/vnd.github+json".into()),
                ("user-agent", "plenty-connect".into()),
            ],
            None,
            Duration::from_secs(10),
            &[],
        );
        match r {
            Ok(r) => println!(
                "status {} {}",
                r.status,
                String::from_utf8_lossy(r.body.get(..120).unwrap_or(&r.body))
            ),
            Err(e) => println!("error {e}"),
        }
    }
}
