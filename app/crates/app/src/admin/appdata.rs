//! Delete an app's data, from its page (0.36.4, A22; the redesign's page 42): "Yours or the household's; asks
//! first". The same routes as the web page's Download or delete data (`webdelete.rs` on the server): pick whose,
//! see exactly how many things go, pick from Plenty Connect only or everywhere, then type DELETE. Never another
//! person's things: only a thing's owner deletes it (the household's belong to every admin together).

use std::rc::Rc;

use serde_json::{json, Value};

use super::{change, form, Call, OVERVIEW};
use crate::dialog::{self, Field};
use crate::App;

const PREVIEW: &str = "/api/v1/web/delete/preview";
const DELETE: &str = "/api/v1/web/delete";
const CONFIRM: &str = "DELETE";

const WORDS: &[(&str, &str)] = &[
    ("title", "Delete %1$s's data"),
    ("line", "Yours or the household's; asks first"),
    ("whose", "Whose %1$s things go?"),
    (
        "whose_body",
        "Only a thing's owner can delete it. The household's things belong to every admin.",
    ),
    ("mine", "Yours"),
    ("mine_info", "What you made in %1$s"),
    ("household", "The household's"),
    ("household_info", "What's shared with everyone in %1$s"),
    ("none", "There's nothing of that to delete."),
    ("where", "Delete %1$s things?"),
    (
        "where_body",
        "%1$s things go. Download a copy first. They wait in Recently deleted for 30 days, then they're gone.",
    ),
    ("copy", "Download a copy first"),
    ("copy_info", "Keeps a copy on this phone before anything goes"),
    ("connect", "From Plenty Connect only"),
    (
        "connect_info",
        "Phones keep their copies, and never send them again",
    ),
    ("everywhere", "Everywhere"),
    (
        "everywhere_info",
        "Every phone takes them off at its next sync",
    ),
    ("type", "Type DELETE"),
    ("type_intro", "%1$s things go. Type DELETE to go ahead."),
    ("go", "Delete"),
    (
        "done",
        "Deleted %1$s things. They're in Recently deleted for 30 days.",
    ),
];

fn dw(name: &str) -> String {
    WORDS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_default()
}

fn dfill(name: &str, values: &[&str]) -> String {
    let mut out = dw(name);
    for (i, v) in values.iter().enumerate() {
        out = out.replace(&format!("%{}$s", i + 1), v);
    }
    out
}

/// The row's words: its title and the line under it.
pub fn row_words(name: &str) -> (String, String) {
    (dfill("title", &[name]), dw("line"))
}

/// Starts it: whose, then how many and where, then DELETE.
pub fn start(app: &Rc<App>, name: String, colls: Vec<String>) {
    if colls.is_empty() {
        return;
    }
    let pick = |whose: &'static str, name: String, colls: Vec<String>| -> dialog::Then {
        Box::new(move |app: &Rc<App>| preview(app, name, colls, whose))
    };
    dialog::choose(
        app,
        dfill("whose", &[&name]),
        dw("whose_body"),
        vec![
            (
                dw("mine"),
                dfill("mine_info", &[&name]),
                false,
                pick("mine", name.clone(), colls.clone()),
            ),
            (
                dw("household"),
                dfill("household_info", &[&name]),
                false,
                pick("household", name.clone(), colls),
            ),
        ],
    );
}

fn preview(app: &Rc<App>, name: String, colls: Vec<String>, whose: &'static str) {
    let body = json!({ "colls": colls, "whose": whose });
    change(
        app,
        "POST",
        PREVIEW.into(),
        Some(body.clone()),
        &[],
        move |app, out| {
            let total = out.get("total").and_then(Value::as_u64).unwrap_or(0);
            if total == 0 {
                dialog::problem(app, &dfill("title", &[&name]), &dw("none"));
                return;
            }
            let n = total.to_string();
            let go = |reach: &'static str, body: Value, n: String| -> dialog::Then {
                Box::new(move |app: &Rc<App>| confirm(app, body, reach, n))
            };
            // the approved warning (design handover 2.1.0, pattern 5): "Download a copy first" comes first, as its
            // own choice: the household's through Download data, your own through My data's Download everything
            let copy: dialog::Then = Box::new(move |app: &Rc<App>| {
                if whose == "household" {
                    super::open(app, super::DOWNLOAD.to_string());
                } else {
                    crate::settings::open_page(app, crate::settings::MY_DATA);
                }
            });
            dialog::choose(
                app,
                dfill("where", &[&n]),
                dfill("where_body", &[&n]),
                vec![
                    (dw("copy"), dw("copy_info"), false, copy),
                    (
                        dw("connect"),
                        dw("connect_info"),
                        false,
                        go("connect", body.clone(), n.clone()),
                    ),
                    (
                        dw("everywhere"),
                        dw("everywhere_info"),
                        true,
                        go("everywhere", body, n),
                    ),
                ],
            );
        },
    );
}

fn confirm(app: &Rc<App>, body: Value, reach: &'static str, n: String) {
    let fields = vec![Field {
        help: CONFIRM.into(),
        ..Field::new("confirm", dw("type"))
    }];
    form(
        app,
        dw("go"),
        Some(dfill("type_intro", &[&n])),
        fields,
        dw("go"),
        Call {
            method: "POST",
            path: DELETE.into(),
            reload: vec![OVERVIEW.to_string()],
            codes: Vec::new(),
        },
        move |v| {
            let mut b = body.clone();
            if let Some(o) = b.as_object_mut() {
                o.insert("where".into(), json!(reach));
                o.insert(
                    "confirm".into(),
                    json!(v.first().cloned().unwrap_or_default()),
                );
            }
            b
        },
        |app, out| {
            let gone = out
                .get("deleted")
                .or_else(|| out.get("total"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            super::say(app, &dfill("done", &[&gone.to_string()]));
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_there() {
        for (k, v) in WORDS {
            assert!(!v.is_empty() && !v.contains('_'), "{k}");
        }
        assert_eq!(row_words("Talk").0, "Delete Talk's data");
    }
}
