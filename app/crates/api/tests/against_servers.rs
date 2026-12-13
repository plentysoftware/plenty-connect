//! The app's calls against both servers (the outline's Part B, step 2): the same admin phone, joined the way the app
//! joins, makes the same calls to the Node test server and the Rust test server, and the answers must agree (statuses,
//! the shape of each answer, and the words of each problem). Skipped when Node or the Rust test server isn't there.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    missing_docs
)]

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use connect_api::Api;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use plenty_crypto::signing::DeviceKey;
use plenty_crypto::CryptoError;
use plenty_store::Store;
use plenty_sync::http::UreqHttp;
use plenty_sync::link::JoinLink;
use plenty_sync::{AppInfo, Client, SystemClock};
use serde_json::{json, Value};

struct TestKey(p256::SecretKey);

impl DeviceKey for TestKey {
    fn public_spki(&self) -> Vec<u8> {
        plenty_crypto::keys::spki(&self.0.public_key())
    }
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let sig: Signature = SigningKey::from(&self.0).sign(message);
        Ok(sig.to_der().as_bytes().to_vec())
    }
}

struct Server {
    child: Child,
    base: String,
    cookie: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into()
}

fn web(
    method: &str,
    url: &str,
    body: Option<Value>,
    headers: &[(&str, &str)],
) -> (u16, Value, Option<String>) {
    let mut b = ureq::http::Request::builder()
        .method(method)
        .uri(url)
        .header("Content-Type", "application/json");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let bytes = body
        .map(|v| serde_json::to_vec(&v).unwrap())
        .unwrap_or_default();
    let mut r = agent().run(b.body(bytes).unwrap()).unwrap();
    let cookie = r
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    let status = r.status().as_u16();
    let text = r.body_mut().read_to_string().unwrap_or_default();
    (
        status,
        serde_json::from_str(&text).unwrap_or(Value::Null),
        cookie,
    )
}

/// Starts one server, sets up a household with Alice as its admin, and gives her web sign-in.
fn start(which: &str) -> Option<Server> {
    let repo = repo();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut cmd = if which == "node" {
        let script = repo.join("test/blackbox/start-node.mjs");
        if !script.exists() || Command::new("node").arg("--version").output().is_err() {
            eprintln!("skipped: no Node");
            return None;
        }
        let mut c = Command::new("node");
        c.arg("--disable-warning=ExperimentalWarning")
            .arg(script)
            .arg(port.to_string());
        c
    } else {
        let bin = repo.join("server/target/debug/plenty-connect");
        if !bin.exists() {
            eprintln!("skipped: build the Rust server first (cd server && cargo build)");
            return None;
        }
        let mut c = Command::new(bin);
        c.arg("test-server").arg(port.to_string());
        c
    };
    let mut child = cmd
        .current_dir(&repo)
        .env("PLENTY_TEST_FIXTURES", "1")
        .env("NODE_ENV", "test")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening") {
        line.clear();
    }
    std::thread::spawn(move || {
        let mut sink = Vec::new();
        let _ = out.read_to_end(&mut sink);
    });
    let base = format!("http://127.0.0.1:{port}");
    let host = format!("127.0.0.1:{port}");
    let (status, body, cookie) = web(
        "POST",
        &format!("{base}/api/v1/setup"),
        Some(
            json!({ "setupCode": "ABCD-EFGH-IJKL", "houseName": "Home", "yourName": "Alice", "passphrase": "correct horse battery staple" }),
        ),
        &[("Host", &host)],
    );
    assert_eq!(status, 200, "{which}: setup {body}");
    let s = Server {
        child,
        base,
        cookie: cookie.unwrap(),
    };
    let (status, body, _) = web(
        "PUT",
        &format!("{}/api/v1/web/addresses", s.base),
        Some(json!({ "home": format!("http://{host}") })),
        &[("Cookie", &s.cookie), ("Origin", &s.base)],
    );
    assert_eq!(status, 200, "{which}: addresses {body}");
    Some(s)
}

/// Alice's phone with the Plenty Connect app, joined as her (an admin), the way the app joins.
fn admin_phone(s: &Server, dir: &Path) -> Client {
    let (_, ov, _) = web(
        "GET",
        &format!("{}/api/v1/web/overview", s.base),
        None,
        &[("Cookie", &s.cookie), ("Origin", &s.base)],
    );
    let alice = ov["me"]["id"].as_str().unwrap().to_string();
    let (status, inv, _) = web(
        "POST",
        &format!("{}/api/v1/web/invite", s.base),
        Some(json!({ "person": alice })),
        &[("Cookie", &s.cookie), ("Origin", &s.base)],
    );
    assert_eq!(status, 200, "{inv}");
    let link = JoinLink::parse(inv["link"].as_str().unwrap()).unwrap();
    let store = Arc::new(Store::open(dir).unwrap());
    let info = AppInfo {
        app: "connect".into(),
        version: "0.30.0".into(),
        group: Some("alice-phone".into()),
        install: "inst_app0test".into(),
    };
    let client = Client::new(
        info,
        Arc::new(UreqHttp::new()),
        Arc::new(TestKey(plenty_crypto::keys::new_secret())),
        store,
        Arc::new(SystemClock),
    );
    client.join(&link, "Alice's phone", Some("Alice")).unwrap();
    assert!(client.is_joined() && client.is_encrypted());
    client
}

/// What one step gave: its status, the names in its answer (sorted: the values hold ids and times), or the problem's words.
fn step(r: Result<serde_json::Map<String, Value>, connect_api::Problem>) -> (u16, String) {
    match r {
        Ok(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            (200, format!("{keys:?}"))
        }
        Err(p) => (
            p.status,
            format!("{}: {}", p.code.unwrap_or_default(), p.text),
        ),
    }
}

/// The admin's calls, as the app makes them; each step's result, in order.
fn admin_calls(api: &Api) -> Vec<(&'static str, (u16, String))> {
    let mut out = Vec::new();
    out.push(("overview", step(api.web("GET", "overview", None))));
    let sam = api
        .web("POST", "people", Some(&json!({ "name": "Sam" })))
        .unwrap();
    let id = sam["person"]["id"].as_str().unwrap().to_string();
    out.push(("add a person", (200, "ok".into())));
    out.push((
        "rename",
        step(api.web(
            "PATCH",
            &format!("people/{id}"),
            Some(&json!({ "name": "Samuel" })),
        )),
    ));
    out.push((
        "a name that's taken",
        step(api.web("POST", "people", Some(&json!({ "name": "Alice" })))),
    ));
    out.push(("users", step(api.web("GET", "users", None))));
    out.push(("apps", step(api.web("GET", "apps", None))));
    out.push((
        "an app on",
        step(api.web("PUT", "apps/notes", Some(&json!({ "on": true })))),
    ));
    out.push((
        "not a yes or no",
        step(api.web("PUT", "apps/notes", Some(&json!({ "on": "yes" })))),
    ));
    out.push(("backups", step(api.web("GET", "backups", None))));
    out.push((
        "back up now",
        step(api.web("POST", "backups", Some(&json!({})))),
    ));
    out.push((
        "an invite",
        step(api.web("POST", "invite", Some(&json!({})))),
    ));
    out.push((
        "remove the person",
        step(api.web("DELETE", &format!("people/{id}?data=keep"), None)),
    ));
    out.push((
        "nobody",
        step(api.web("PATCH", "people/per_nobody1", Some(&json!({ "name": "X" })))),
    ));
    out.push(("their own things", step(api.mine("GET", "deleted", None))));
    out
}

#[test]
fn the_apps_admin_calls_answer_the_same_on_node_and_rust() {
    let (Some(node), Some(rust)) = (start("node"), start("rust")) else {
        return;
    };
    let (dn, dr) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pn, pr) = (admin_phone(&node, dn.path()), admin_phone(&rust, dr.path()));
    let (a, b) = (admin_calls(&Api::new(&pn)), admin_calls(&Api::new(&pr)));
    assert_eq!(a.len(), b.len());
    for ((what, x), (_, y)) in a.iter().zip(b.iter()) {
        assert_eq!(x, y, "{what}: Node and Rust differ");
    }
    // and the app's own words where it has them
    let taken = &a
        .iter()
        .find(|(w, _)| *w == "a name that's taken")
        .unwrap()
        .1;
    assert!(
        taken
            .1
            .contains("Someone on this server already has that name"),
        "{taken:?}"
    );
    assert_eq!(a.iter().find(|(w, _)| *w == "overview").unwrap().1 .0, 200);
}
