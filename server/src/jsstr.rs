//! Strings as JavaScript measures and trims them, where the Node server's limits and words depend on it.

/// `s.length`: UTF-16 code units (an emoji is 2).
pub fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// JavaScript's `\s` and what `trim()` takes off: WhiteSpace and LineTerminator (ECMA-262).
pub fn js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `s.trim()`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_space)
}

/// `s.replace(/\s+/g, ' ').trim()`.
pub fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if js_space(c) {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    out
}

/// `s.slice(0, n)` in UTF-16 code units (a surrogate pair cut in half is left out, as it can't be held in Rust).
pub fn js_slice(s: &str, n: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in s.chars() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        out.push(c);
    }
    out
}

/// `String(v ?? '')` for a JSON value (what the Node server does with whatever a phone sent).
pub fn js_string(v: Option<&serde_json::Value>) -> String {
    use serde_json::Value;
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => crate::json::stringify(&Value::Number(n.clone())),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    js_string(Some(x))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_javascript_does() {
        assert_eq!(js_len("a😀"), 3);
        assert_eq!(collapse("  Big \u{a0}\t Kitchen\u{feff} "), "Big Kitchen");
        assert_eq!(js_trim("\u{feff} x \u{2028}"), "x");
        assert_eq!(js_slice("ab😀c", 3), "ab");
        assert_eq!(js_string(Some(&serde_json::json!([1, null, "x"]))), "1,,x");
        assert_eq!(
            js_string(Some(&serde_json::json!({"a": 1}))),
            "[object Object]"
        );
    }
}
