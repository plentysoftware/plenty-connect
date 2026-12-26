//! Email for Plenty Connect (0.36.0, K23; off by default): the household's own mail server or an email service,
//! linked by SMTP as Nextcloud and Immich do (TLS on 465, STARTTLS on 587, or plain only to a server at home). It
//! sends the admins' notices (a teen's or child's request, when notices are on) and a test email. The password is
//! kept sealed in `meta` (`mail`) and never sent back to the web page.
//!
//! Routes (admins): `GET` and `PUT /api/v1/web/mail`, `POST /api/v1/web/mail/test`.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use crate::store::Store;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// How long any step of talking to the mail server may take.
const WAIT: Duration = Duration::from_secs(15);
/// The most addresses notices go to.
const MOST_TO: usize = 10;

/// The email link as kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    /// Whether it's on.
    pub on: bool,
    /// The mail server's name.
    pub host: String,
    /// Its port (465, 587 or 25).
    pub port: u16,
    /// "tls" (465), "starttls" (587) or "none" (only to a server at home).
    pub security: String,
    /// The user name to sign in with ("" for none).
    pub user: String,
    /// The password.
    pub password: String,
    /// Who the email comes from.
    pub from: String,
    /// Who the admins' notices go to.
    pub to: Vec<String>,
    /// Whether the admins' notices are emailed.
    pub notices: bool,
}

impl Link {
    fn read(v: &Value) -> Link {
        let text = |k: &str| crate::jsstr::js_string(v.get(k));
        let to = v.get("to").and_then(Value::as_array);
        let to = to.map(|a| a.iter().filter_map(Value::as_str).map(String::from));
        let port = v.get("port").and_then(Value::as_u64).unwrap_or(587);
        Link {
            on: v.get("on") == Some(&Value::Bool(true)),
            host: text("host"),
            port: u16::try_from(port).unwrap_or(587),
            security: text("security"),
            user: text("user"),
            password: text("password"),
            from: text("from"),
            to: to.map(Iterator::collect).unwrap_or_default(),
            notices: v.get("notices") != Some(&Value::Bool(false)),
        }
    }

    fn kept(&self) -> Value {
        json!({
            "on": self.on, "host": self.host, "port": self.port, "security": self.security,
            "user": self.user, "password": self.password, "from": self.from, "to": self.to,
            "notices": self.notices,
        })
    }

    /// What the web page is shown: never the password.
    fn shown(&self) -> Value {
        json!({
            "on": self.on, "host": self.host, "port": self.port, "security": self.security,
            "user": self.user, "hasPassword": !self.password.is_empty(), "from": self.from,
            "to": self.to, "notices": self.notices, "default": "off",
        })
    }
}

/// The email link (off and empty until an admin sets it up).
pub fn link(s: &Store) -> Result<Link, HttpError> {
    let v = s.meta_get("mail")?.unwrap_or(Value::Null);
    Ok(Link::read(&v))
}

/// Whether `a` looks like an email address (something@a.name), with nothing that could start a new header.
fn address(a: &str) -> bool {
    let Some((user, domain)) = a.rsplit_once('@') else {
        return false;
    };
    let bad = |c: char| c.is_whitespace() || c.is_control() || "<>,;\"".contains(c);
    !user.is_empty() && domain.contains('.') && a.len() <= 254 && !a.chars().any(bad)
}

/// Standard base64 with padding (SMTP's AUTH PLAIN).
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk.first().copied().unwrap_or(0),
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i > chunk.len() {
                out.push('=');
            } else {
                let at = usize::try_from((n >> (18 - 6 * i)) & 63).unwrap_or(0);
                out.push(char::from(ABC.get(at).copied().unwrap_or(b'A')));
            }
        }
    }
    out
}

/// A header's words: as they are in plain ASCII, else RFC 2047's UTF-8 base64.
fn header_words(text: &str) -> String {
    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
    if clean.is_ascii() {
        clean
    } else {
        format!("=?UTF-8?B?{}?=", base64(clean.as_bytes()))
    }
}

/// The email itself: headers, then the body with lines starting with a dot doubled, ending in CRLF.
fn message(from: &str, to: &[String], subject: &str, body: &str, now: i64) -> String {
    let date = jiff::Timestamp::from_millisecond(now)
        .map(|t| t.strftime("%a, %d %b %Y %H:%M:%S +0000").to_string())
        .unwrap_or_default();
    let id = crate::people::new_id("plenty", 12);
    let domain = from.rsplit_once('@').map_or("localhost", |(_, d)| d);
    let subject = header_words(subject);
    let mut out = format!("From: Plenty Connect <{from}>\r\nTo: {}\r\n", to.join(", "));
    out.push_str(&format!("Subject: {subject}\r\nDate: {date}\r\n"));
    out.push_str(&format!("Message-ID: <{id}@{domain}>\r\n"));
    out.push_str("MIME-Version: 1.0\r\n");
    out.push_str("Content-Type: text/plain; charset=utf-8\r\n");
    out.push_str("Content-Transfer-Encoding: 8bit\r\n\r\n");
    for line in body.replace("\r\n", "\n").split('\n') {
        if line.starts_with('.') {
            out.push('.');
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out
}

/// The connection to the mail server, before and after TLS.
enum Conn {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

impl Conn {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let r = match self {
            Conn::Plain(t) => t.write_all(line.as_bytes()),
            Conn::Tls(t) => t.write_all(line.as_bytes()),
        };
        r.map_err(|_| "The mail server stopped answering.".to_string())
    }

    fn byte(&mut self) -> Result<u8, String> {
        let mut b = [0u8; 1];
        let n = match self {
            Conn::Plain(t) => t.read(&mut b),
            Conn::Tls(t) => t.read(&mut b),
        };
        match n {
            Ok(1) => Ok(b[0]),
            _ => Err("The mail server stopped answering.".to_string()),
        }
    }

    /// One reply (every line of it): its code and its last line's words.
    fn reply(&mut self) -> Result<(u16, String), String> {
        loop {
            let mut line = Vec::new();
            while !line.ends_with(b"\r\n") {
                line.push(self.byte()?);
                if line.len() > 4096 {
                    return Err("The mail server's answer was too long.".to_string());
                }
            }
            let text = String::from_utf8_lossy(&line).trim_end().to_string();
            let code = text.get(..3).and_then(|c| c.parse::<u16>().ok());
            let Some(code) = code else {
                return Err("That doesn't sound like a mail server.".to_string());
            };
            if text.get(3..4) != Some("-") {
                return Ok((code, text.get(4..).unwrap_or("").to_string()));
            }
        }
    }

    /// Sends `line` and wants a reply in `want` (the hundreds: 2 for 2xx, 3 for 3xx).
    fn ask(&mut self, line: &str, want: u16, what: &str) -> Result<(), String> {
        self.send(line)?;
        let (code, words) = self.reply()?;
        if code / 100 == want {
            Ok(())
        } else {
            Err(format!("The mail server said no to {what}: {code} {words}"))
        }
    }
}

/// TLS over `tcp` to `host`, checked against the usual public certificate authorities.
fn tls(host: &str, tcp: TcpStream) -> Result<Conn, String> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| "Couldn't encrypt the link.".to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|_| "That isn't a mail server's name.".to_string())?;
    let conn = rustls::ClientConnection::new(Arc::new(cfg), name)
        .map_err(|_| "Couldn't encrypt the link.".to_string())?;
    let stream = rustls::StreamOwned::new(conn, tcp);
    Ok(Conn::Tls(Box::new(stream)))
}

/// Sends one email through the link: `Err` says what went wrong, in words.
pub fn send(l: &Link, to: &[String], subject: &str, body: &str, now: i64) -> Result<(), String> {
    if to.is_empty() {
        return Err("Say who the email goes to.".to_string());
    }
    let at = (l.host.as_str(), l.port)
        .to_socket_addrs()
        .map_err(|_| format!("Couldn't find {}.", l.host))?
        .next()
        .ok_or_else(|| format!("Couldn't find {}.", l.host))?;
    let tcp = TcpStream::connect_timeout(&at, WAIT)
        .map_err(|_| format!("Couldn't reach {} on {}.", l.host, l.port))?;
    let _ = tcp.set_read_timeout(Some(WAIT));
    let _ = tcp.set_write_timeout(Some(WAIT));
    let mut c = if l.security == "tls" {
        tls(&l.host, tcp)?
    } else {
        Conn::Plain(tcp)
    };
    let (code, words) = c.reply()?;
    if code != 220 {
        return Err(format!("The mail server isn't ready: {code} {words}"));
    }
    c.ask("EHLO plenty-connect\r\n", 2, "hello")?;
    if l.security == "starttls" {
        c.ask("STARTTLS\r\n", 2, "an encrypted link")?;
        let Conn::Plain(tcp) = c else {
            return Err("The link was encrypted already.".to_string());
        };
        c = tls(&l.host, tcp)?;
        c.ask("EHLO plenty-connect\r\n", 2, "hello")?;
    }
    if !l.user.is_empty() {
        let plain = format!("\0{}\0{}", l.user, l.password);
        let line = format!("AUTH PLAIN {}\r\n", base64(plain.as_bytes()));
        c.ask(&line, 2, "signing in (check the user name and password)")?;
    }
    c.ask(&format!("MAIL FROM:<{}>\r\n", l.from), 2, "the sender")?;
    for t in to {
        c.ask(&format!("RCPT TO:<{t}>\r\n"), 2, "the address")?;
    }
    c.ask("DATA\r\n", 3, "the email")?;
    let text = message(&l.from, to, subject, body, now);
    c.ask(&format!("{text}.\r\n"), 2, "the email")?;
    let _ = c.send("QUIT\r\n");
    Ok(())
}

/// The link checked before it's kept: words saying what's wrong, if anything.
fn problem(l: &Link) -> Option<&'static str> {
    if !l.on {
        return None;
    }
    if l.host.is_empty() || l.host.contains(char::is_whitespace) {
        return Some("Type the mail server's name, like smtp.example.org.");
    }
    if !matches!(l.security.as_str(), "tls" | "starttls" | "none") {
        return Some("Choose TLS (port 465), STARTTLS (port 587) or none.");
    }
    if l.security == "none" && !crate::addr::home_name(&l.host) {
        return Some("Without encryption, the mail server has to be at home.");
    }
    if !address(&l.from) {
        return Some("Type the address the email comes from.");
    }
    if l.to.is_empty() || l.to.len() > MOST_TO || !l.to.iter().all(|a| address(a)) {
        return Some("Type up to 10 addresses for the admins' notices.");
    }
    None
}

/// `GET /api/v1/web/mail`: the email link, without its password.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    Ok(Answer::Json(link(&s)?.shown()))
}

/// `PUT /api/v1/web/mail`: `{ on, host, port, security, user, password?, from, to, notices }`; a password left out
/// keeps the one kept.
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let was = link(&s)?;
    let mut v = was.kept();
    if let (Some(m), Some(b)) = (v.as_object_mut(), c.body.as_object()) {
        for (k, x) in b {
            let known = [
                "on", "host", "port", "security", "user", "from", "to", "notices",
            ];
            if known.contains(&k.as_str()) || (k == "password" && x.is_string()) {
                m.insert(k.clone(), x.clone());
            }
        }
    }
    let now = Link::read(&v);
    if let Some(words) = problem(&now) {
        return Err(HttpError::new(400, "mail", words));
    }
    s.meta_set("mail", &now.kept())?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("mail-changed", &json!({ "on": now.on, "by": by }))?;
    Ok(Answer::Json(now.shown()))
}

/// `POST /api/v1/web/mail/test`: `{ to? }`, a test email now (to the notices' first address unless one is given).
pub fn web_test(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let l = link(&s)?;
    drop(s);
    if !l.on {
        return Err(HttpError::new(
            409,
            "mail-off",
            "Turn on the email link first, then send a test.",
        ));
    }
    let asked = crate::jsstr::js_string(c.body.get("to"));
    let to = if address(&asked) {
        vec![asked]
    } else {
        l.to.iter().take(1).cloned().collect()
    };
    let subject = "A test from Plenty Connect";
    let body = "Your Plenty Connect server can send email. Admins' notices will arrive like this.";
    let now = app.clock.now();
    match send(&l, &to, subject, body, now) {
        Ok(()) => Ok(Answer::Json(json!({ "ok": true, "to": to }))),
        Err(words) => Err(HttpError::new(502, "mail", words)),
    }
}

/// An admins' notice by email, when the link and its notices are on: sent off the request's thread, and a failure
/// goes in the activity log.
pub fn to_admins(app: &Arc<App>, s: &Store, subject: &str, body: &str) {
    let Ok(l) = link(s) else {
        return;
    };
    if !l.on || !l.notices || l.to.is_empty() {
        return;
    }
    let app = app.clone();
    let (subject, body) = (subject.to_string(), body.to_string());
    std::thread::spawn(move || {
        let now = app.clock.now();
        if let Err(words) = send(&l, &l.to, &subject, &body, now) {
            if let Ok(mut s) = app.store() {
                let _ = s.note("mail-failed", &json!({ "message": words }));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    #[test]
    fn base64_is_the_standard_one() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"\0alex\0pass"), "AGFsZXgAcGFzcw==");
        assert_eq!(header_words("Hi"), "Hi");
        assert_eq!(header_words("Café"), "=?UTF-8?B?Q2Fmw6k=?=");
    }

    #[test]
    fn addresses_and_links_are_checked() {
        assert!(address("alex@example.org"));
        for bad in ["alex", "a@b", "a b@example.org"] {
            assert!(!address(bad), "{bad}");
        }
        assert!(!address("a@example.org\r\nBcc: x@example.org"));
        let mut l = Link {
            on: true,
            host: "smtp.example.org".into(),
            port: 587,
            security: "starttls".into(),
            from: "connect@example.org".into(),
            to: vec!["alex@example.org".into()],
            ..Link::default()
        };
        assert_eq!(problem(&l), None);
        l.security = "none".into();
        assert!(problem(&l).is_some(), "no encryption away from home");
        l.host = "192.168.1.20".into();
        assert_eq!(problem(&l), None);
        l.on = false;
        l.host = String::new();
        assert_eq!(problem(&l), None, "an empty link that's off is fine");
    }

    #[test]
    fn a_message_has_its_headers_and_dots_doubled() {
        let to = vec!["alex@example.org".to_string()];
        let m = message("connect@example.org", &to, "Hello", "one\n.two", 0);
        let from = "From: Plenty Connect <connect@example.org>\r\n";
        assert!(m.starts_with(from));
        assert!(m.contains("\r\nTo: alex@example.org\r\n"));
        let date = "\r\nDate: Thu, 01 Jan 1970 00:00:00 +0000\r\n";
        assert!(m.contains("Subject: Hello") && m.contains(date));
        assert!(m.ends_with("\r\n\r\none\r\n..two\r\n"));
    }

    /// The whole conversation with a pretend mail server at home, with no encryption.
    #[test]
    fn an_email_goes_through_a_mail_server() {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
            return;
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        let server = std::thread::spawn(move || {
            let mut said = Vec::new();
            let Ok((stream, _)) = listener.accept() else {
                return said;
            };
            let mut out = stream.try_clone().ok();
            let mut lines = BufReader::new(stream);
            let mut answer = |w: &str| {
                if let Some(o) = out.as_mut() {
                    let _ = o.write_all(w.as_bytes());
                }
            };
            answer("220 home ready\r\n");
            let mut data = false;
            loop {
                let mut line = String::new();
                if lines.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                said.push(line.clone());
                if data {
                    if line == ".\r\n" {
                        data = false;
                        answer("250 queued\r\n");
                    }
                    continue;
                }
                match line.get(..4).unwrap_or("") {
                    "EHLO" => answer("250-home\r\n250 AUTH PLAIN\r\n"),
                    "DATA" => {
                        data = true;
                        answer("354 go on\r\n");
                    }
                    "QUIT" => break,
                    _ => answer("250 ok\r\n"),
                }
            }
            said
        });
        let l = Link {
            on: true,
            host: "127.0.0.1".into(),
            port,
            security: "none".into(),
            user: "alex".into(),
            password: "pass".into(),
            from: "connect@example.org".into(),
            to: vec!["alex@example.org".into()],
            notices: true,
        };
        let sent = send(&l, &l.to, "Test", "Hello", 0);
        assert_eq!(sent, Ok(()));
        let said = server.join().unwrap_or_default().concat();
        assert!(said.contains("AUTH PLAIN AGFsZXgAcGFzcw==\r\n"), "{said}");
        let envelope = "MAIL FROM:<connect@example.org>\r\nRCPT TO:<alex@example.org>\r\n";
        assert!(said.contains(envelope), "{said}");
        assert!(said.contains("Subject: Test\r\n"), "{said}");
        assert!(said.contains("\r\nHello\r\n.\r\n"), "{said}");
    }
}
