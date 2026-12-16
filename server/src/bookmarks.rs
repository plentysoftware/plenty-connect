//! Plenty Bookmarks (the `bookmarks` collection and the `public-folders` feature, Rust only): its folders are
//! containers (a link sits in its `folder`, a folder in its `parent`, and both follow a shared folder's share);
//! each person's own records (`mine`: their reading list, favourites and where they're up to; `lock`: their locked
//! folders' salt and check) are always private; and a shared folder's public view-only page and RSS feed show the
//! folder's links (title, address, site, tags, the date added; never notes, never page copies). A locked folder's
//! records arrive sealed end to end and are kept as they came: they never have a public link.

use serde_json::{json, Value};

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::jsstr::{js_slice, js_string};
use crate::records::{RecordRow, HOUSEHOLD};
use crate::store::Store;

/// Bookmarks' Unsorted: every person has one, so it's never a container on the server.
pub const UNSORTED: &str = "unsorted";
/// The RSS feed's newest links.
pub const RSS_NEWEST: usize = 50;
/// Links on a public page at most.
pub const PAGE_MOST: usize = 2000;
/// Folders deep, at most (the app's limit).
const DEPTH: usize = 20;

fn kind(data: &Value) -> Option<&str> {
    data.get("kind").and_then(Value::as_str)
}

/// The folder a Bookmarks folder sits in (its `parent`), for a folder record; None otherwise.
pub fn folder_parent(coll: &str, data: &Value) -> Option<String> {
    if coll != "bookmarks" || kind(data) != Some("folder") {
        return None;
    }
    data.get("parent")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty() && *p != UNSORTED)
        .map(str::to_string)
}

/// A Bookmarks record in Unsorted (or with no folder): it isn't inside anything on the server.
pub fn in_unsorted(coll: &str, data: &Value) -> bool {
    coll == "bookmarks"
        && kind(data) != Some("folder")
        && data
            .get("folder")
            .and_then(Value::as_str)
            .is_none_or(|f| f.is_empty() || f == UNSORTED)
}

/// Records that are always their person's own, whatever share is asked for.
pub fn always_private(coll: &str, kind: Option<&str>) -> bool {
    coll == "bookmarks" && matches!(kind, Some("mine" | "lock" | "rule" | "smart"))
}

fn sealed(data: &Value) -> bool {
    data.get("sealed").is_some_and(Value::is_string)
}

/// Why a Bookmarks record can't have a public link, or None when it may: only a folder, never Unsorted, never a
/// locked (or sealed) one.
pub fn public_problem(id: &str, data: &Value) -> Option<&'static str> {
    if kind(data) != Some("folder") || id == UNSORTED {
        return Some("not-found");
    }
    if sealed(data) || data.get("locked").is_some_and(crate::web::truthy) {
        return Some("locked");
    }
    None
}

/// A folder and every folder inside it (folders inside a locked one are left out).
fn tree(s: &Store, id: &str) -> Result<Vec<String>, HttpError> {
    let folders: Vec<(RecordRow, Value)> = s
        .all_live("bookmarks")?
        .into_iter()
        .filter(|(_, d)| kind(d) == Some("folder"))
        .collect();
    let mut out = vec![id.to_string()];
    let mut at = 0;
    let mut rounds = 0;
    while at < out.len() && rounds < DEPTH * 200 {
        rounds += 1;
        let p = out.get(at).cloned().unwrap_or_default();
        at += 1;
        for (r, d) in &folders {
            if folder_parent("bookmarks", d).as_deref() == Some(p.as_str())
                && public_problem(&r.id, d).is_none()
                && !out.contains(&r.id)
            {
                out.push(r.id.clone());
            }
        }
    }
    Ok(out)
}

fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .map(|h| h.strip_prefix("www.").map(str::to_string).unwrap_or(h))
        .unwrap_or_default()
}

/// The links a public folder shows, newest first: only what it shares (never notes or page copies).
fn links(s: &Store, folder: &RecordRow) -> Result<Vec<Value>, HttpError> {
    let inside = tree(s, &folder.id)?;
    let mut rows: Vec<(i64, Value)> = Vec::new();
    for (r, d) in s.all_live("bookmarks")? {
        if kind(&d) != Some("link") || sealed(&d) {
            continue;
        }
        let Some(f) = d.get("folder").and_then(Value::as_str) else {
            continue;
        };
        if !inside.iter().any(|x| x == f) {
            continue;
        }
        // only what the folder's own share reaches: its owner's, or put there by someone who may
        if r.owner != folder.owner && !s.can_edit(&r.owner, &folder.owner, &folder.share)? {
            continue;
        }
        let url = js_slice(&js_string(d.get("url")), 4000);
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            continue;
        }
        let title = js_slice(&js_string(d.get("title")), 500);
        let added = d.get("added").and_then(Value::as_i64).unwrap_or(r.updated);
        let tags: Vec<String> = d
            .get("tags")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .take(50)
                    .map(|t| js_slice(t, 60))
                    .collect()
            })
            .unwrap_or_default();
        let site = d
            .get("site")
            .and_then(Value::as_str)
            .filter(|x| !x.is_empty())
            .map(|x| js_slice(x, 200))
            .unwrap_or_else(|| host_of(&url));
        rows.push((
            added,
            json!({ "title": if title.is_empty() { url.clone() } else { title }, "url": url, "site": site, "tags": tags, "added": added }),
        ));
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    Ok(rows.into_iter().take(PAGE_MOST).map(|(_, v)| v).collect())
}

/// What a public folder's page shows.
pub fn public_view(s: &Store, r: &RecordRow, d: &Value) -> Result<Value, HttpError> {
    let name = d
        .get("name")
        .filter(|v| !v.is_null())
        .map_or_else(|| "Bookmarks".into(), |v| js_string(Some(v)));
    Ok(
        json!({ "kind": "bookmarks", "name": js_slice(&name, 200), "write": false, "links": links(s, r)? }),
    )
}

fn xml(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn rfc822(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.strftime("%a, %d %b %Y %H:%M:%S +0000").to_string())
        .unwrap_or_default()
}

/// `GET /api/v1/feed/:token.rss`: a public folder's newest links as RSS 2.0.
pub fn rss(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let gone = || HttpError::new(404, "not-found", "This link has been turned off.");
    let token = c.m.first().cloned().unwrap_or_default();
    let f = s.feed(&token)?.ok_or_else(gone)?;
    if f.coll != "bookmarks" {
        return Err(gone());
    }
    let r = s
        .get_record(&f.coll, &f.id)?
        .filter(|r| !r.deleted)
        .ok_or_else(gone)?;
    if f.owner != HOUSEHOLD && !s.feeds_allowed(&f.owner)? {
        return Err(gone());
    }
    let house = s.house()?;
    if !crate::apps::is_on(house.as_ref(), "bookmarks") {
        return Err(gone());
    }
    let d = s.read_data(&r).unwrap_or(Value::Null);
    if public_problem(&r.id, &d).is_some() {
        return Err(gone());
    }
    let view = public_view(&s, &r, &d)?;
    let name = view
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Bookmarks")
        .to_string();
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\">\n<channel>\n",
    );
    out.push_str(&format!(
        "<title>{}</title>\n<link>{}</link>\n<description>{}</description>\n",
        xml(&name),
        xml(&format!(
            "{}/link#{token}",
            crate::publiclinks::base_of(house.as_ref()).unwrap_or_default()
        )),
        xml(&name)
    ));
    for l in view
        .get("links")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(RSS_NEWEST)
    {
        let g = |k: &str| l.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let tags: Vec<String> = l
            .get("tags")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        out.push_str("<item>\n");
        out.push_str(&format!(
            "<title>{}</title>\n<link>{}</link>\n<guid isPermaLink=\"false\">{}</guid>\n",
            xml(&g("title")),
            xml(&g("url")),
            xml(&g("url"))
        ));
        out.push_str(&format!("<description>{}</description>\n", xml(&g("site"))));
        for t in tags {
            out.push_str(&format!("<category>{}</category>\n", xml(&t)));
        }
        if let Some(a) = l.get("added").and_then(Value::as_i64) {
            out.push_str(&format!("<pubDate>{}</pubDate>\n", rfc822(a)));
        }
        out.push_str("</item>\n");
    }
    out.push_str("</channel>\n</rss>\n");
    Ok(Answer::File {
        bytes: out.into_bytes(),
        content_type: "application/rss+xml; charset=utf-8".into(),
        name: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_their_parents() {
        assert_eq!(
            folder_parent("bookmarks", &json!({"kind":"folder","parent":"f1"})).as_deref(),
            Some("f1")
        );
        assert_eq!(
            folder_parent("bookmarks", &json!({"kind":"folder","parent":"unsorted"})),
            None
        );
        assert_eq!(
            folder_parent("bookmarks", &json!({"kind":"link","folder":"f1"})),
            None
        );
        assert_eq!(
            folder_parent("notes", &json!({"kind":"folder","parent":"f1"})),
            None
        );
        assert!(in_unsorted(
            "bookmarks",
            &json!({"kind":"link","folder":"unsorted"})
        ));
        assert!(!in_unsorted(
            "bookmarks",
            &json!({"kind":"link","folder":"f1"})
        ));
        assert!(always_private("bookmarks", Some("mine")));
        assert!(!always_private("bookmarks", Some("link")));
        assert_eq!(
            public_problem("unsorted", &json!({"kind":"folder"})),
            Some("not-found")
        );
        assert_eq!(
            public_problem("f", &json!({"kind":"folder","locked":true})),
            Some("locked")
        );
        assert_eq!(
            public_problem("f", &json!({"kind":"folder","sealed":"pcl1:x"})),
            Some("locked")
        );
        assert_eq!(
            public_problem("f", &json!({"kind":"link"})),
            Some("not-found")
        );
        assert_eq!(public_problem("f", &json!({"kind":"folder"})), None);
        assert_eq!(xml("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
        assert_eq!(host_of("https://www.e.com/x"), "e.com");
    }
}
