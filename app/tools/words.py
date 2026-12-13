#!/usr/bin/env python3
"""Makes app/crates/app/src/words_table.rs from today's app's strings (android/app/src/main/res/values/strings.xml):
every <string> by its name, with Android's escapes undone, and every <plurals> as its "one" and "other" forms.
Run it again whenever strings.xml changes (until the Kotlin app is gone, then the table is the source)."""
import html, pathlib, re, sys

root = pathlib.Path(__file__).resolve().parents[2]
xml = (root / "android/app/src/main/res/values/strings.xml").read_text(encoding="utf-8")

def clean(v):
    v = re.sub(r"<[^>]+>", "", v)          # no markup in these strings, but be safe
    v = html.unescape(v)
    v = v.replace("\\'", "'").replace('\\"', '"').replace("\\n", "\n").replace("\\@", "@").replace("\\?", "?")
    return v

strings = {m.group(1): clean(m.group(2)) for m in re.finditer(r'<string name="([a-z0-9_]+)"[^>]*>(.*?)</string>', xml, re.S)}
plurals = {}
for m in re.finditer(r'<plurals name="([a-z0-9_]+)">(.*?)</plurals>', xml, re.S):
    items = {q: clean(v) for q, v in re.findall(r'<item quantity="(\w+)">(.*?)</item>', m.group(2), re.S)}
    plurals[m.group(1)] = (items.get("one", items.get("other", "")), items.get("other", items.get("one", "")))

def lit(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'

out = ["// Made by app/tools/words.py from android/app/src/main/res/values/strings.xml. Don't edit by hand.", "",
       "/// Today's app's word called `name`; \"\" when there isn't one.", "pub fn string(name: &str) -> &'static str {", "    match name {"]
out += [f"        {lit(k)} => {lit(v)}," for k, v in sorted(strings.items())]
out += ["        _ => \"\",", "    }", "}", "",
        "/// Today's app's plural called `name`: its \"one\" and \"other\" forms (with `%d`).",
        "pub fn plural(name: &str) -> (&'static str, &'static str) {", "    match name {"]
out += [f"        {lit(k)} => ({lit(a)}, {lit(b)})," for k, (a, b) in sorted(plurals.items())]
out += ["        _ => (\"\", \"\"),", "    }", "}", ""]
(root / "app/crates/app/src/words_table.rs").write_text("\n".join(out), encoding="utf-8")
print(len(strings), "strings,", len(plurals), "plurals")
