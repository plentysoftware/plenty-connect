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
    /// The tests' pretend web (`None`: no network).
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
        let mut resp = agent.run(req).map_err(|_| "fetch failed".to_string())?;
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
