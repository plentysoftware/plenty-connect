//! Plenty News 0.1.0 (its design handover §9.2 and §12.2, and Declan's answer 2): the `news` collection. Feeds
//! (`kind: feed`, in `folder`) follow their folder's share; `read`, `like`, `history`, `today` and `saved` records
//! are each person's own and always private (read marks, likes and history are never shared). A feed's `login` comes
//! sealed end to end and is kept as it came. Nothing of News is ever named or shown on the web page: only Download,
//! which holds the records and an OPML file of the person's feeds in their folders.

use serde_json::Value;

/// The collection.
pub const COLL: &str = "news";

/// Kinds that are always private, whatever share they're sent with.
pub const PRIVATE_KINDS: [&str; 5] = ["read", "like", "history", "today", "saved"];

/// Whether a record must stay private (`news` and one of [`PRIVATE_KINDS`]).
pub fn always_private(coll: &str, kind: Option<&str>) -> bool {
    coll == COLL && kind.is_some_and(|k| PRIVATE_KINDS.contains(&k))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn text(d: &Value, k: &str) -> String {
    d.get(k)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

/// The feeds as OPML 2.0 (`news.opml`): feeds not in a folder first, then each folder with its feeds, in the
/// order they were given. Logins are never in it.
pub fn opml(rows: &[(String, Value)]) -> String {
    let folders: Vec<(&str, String)> = rows
        .iter()
        .filter(|(_, d)| d.get("kind").and_then(Value::as_str) == Some("folder"))
        .map(|(id, d)| (id.as_str(), text(d, "name")))
        .collect();
    let feeds: Vec<&Value> = rows
        .iter()
        .filter(|(_, d)| d.get("kind").and_then(Value::as_str) == Some("feed"))
        .map(|(_, d)| d)
        .filter(|d| !text(d, "url").is_empty())
        .collect();
    let line = |d: &Value, indent: &str| {
        let url = text(d, "url");
        let name = text(d, "name");
        let name = esc(if name.is_empty() { &url } else { &name });
        let site = text(d, "site");
        let site = if site.is_empty() {
            String::new()
        } else {
            format!(" htmlUrl=\"{}\"", esc(&site))
        };
        format!(
            "{indent}<outline type=\"rss\" text=\"{name}\" title=\"{name}\" xmlUrl=\"{}\"{site}/>\n",
            esc(&url)
        )
    };
    let folder_of = |d: &Value| {
        let f = text(d, "folder");
        folders.iter().any(|(id, _)| *id == f).then_some(f)
    };
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n  <head>\n    <title>Plenty News</title>\n  </head>\n  <body>\n",
    );
    for d in feeds.iter().filter(|d| folder_of(d).is_none()) {
        s.push_str(&line(d, "    "));
    }
    for (id, name) in &folders {
        let inside: Vec<&&Value> = feeds
            .iter()
            .filter(|d| folder_of(d).as_deref() == Some(*id))
            .collect();
        if inside.is_empty() {
            continue;
        }
        let n = esc(name);
        s.push_str(&format!("    <outline text=\"{n}\" title=\"{n}\">\n"));
        for d in inside {
            s.push_str(&line(d, "      "));
        }
        s.push_str("    </outline>\n");
    }
    s.push_str("  </body>\n</opml>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn private_kinds() {
        assert!(always_private("news", Some("read")));
        assert!(always_private("news", Some("today")));
        assert!(!always_private("news", Some("feed")));
        assert!(!always_private("news", Some("folder")));
        assert!(!always_private("notes", Some("read")));
        assert!(!always_private("news", None));
    }

    #[test]
    fn opml_has_every_feed_in_its_folder_and_never_a_login() {
        let rows = vec![
            (
                "p.folder.d1".to_string(),
                json!({"kind": "folder", "name": "Open source", "icon": "globe", "colour": "#C0432F"}),
            ),
            (
                "p.feed.a".to_string(),
                json!({"kind": "feed", "url": "https://lwn.net/headlines/rss", "name": "LWN.net", "folder": "p.folder.d1"}),
            ),
            (
                "p.feed.b".to_string(),
                json!({"kind": "feed", "url": "https://e.com/rss?a=1&b=2", "name": "A & B", "folder": null, "login": "pcl1:sealed"}),
            ),
            (
                "p.feed.c".to_string(),
                json!({"kind": "feed", "url": "https://f-droid.org/feed.xml", "name": "", "folder": "p.folder.gone"}),
            ),
            (
                "p.read.a.202612".to_string(),
                json!({"kind": "read", "keys": ["k1"]}),
            ),
        ];
        let o = opml(&rows);
        assert!(o.contains("<outline text=\"Open source\" title=\"Open source\">\n      <outline type=\"rss\" text=\"LWN.net\""));
        assert!(o.contains("xmlUrl=\"https://e.com/rss?a=1&amp;b=2\""));
        assert!(o.contains("text=\"A &amp; B\""));
        // a feed whose folder is gone is shown outside any folder, named by its address
        assert!(o.contains("    <outline type=\"rss\" text=\"https://f-droid.org/feed.xml\""));
        assert!(!o.contains("pcl1"));
        assert!(!o.contains("k1"));
    }
}
