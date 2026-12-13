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

/// `Number(v)` for a JSON value (NaN for what JavaScript can't read as one).
pub fn js_number(v: &serde_json::Value) -> f64 {
    use serde_json::Value;
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = js_trim(s);
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>()
                    .ok()
                    .filter(|f| f.is_finite() || t.contains("Infinity"))
                    .unwrap_or(f64::NAN)
            }
        }
        Value::Array(a) if a.is_empty() => 0.0,
        Value::Array(a) if a.len() == 1 => a.first().map_or(f64::NAN, js_number),
        _ => f64::NAN,
    }
}

/// `a.localeCompare(b)` as Node's ICU root collation orders plain names: spaces, then punctuation and symbols, then
/// digits, then letters; letters by their lower-case form first, lower case before upper case only to break a tie.
pub fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn class(c: char) -> u8 {
        if c.is_whitespace() {
            0
        } else if c.is_ascii_digit() {
            3
        } else if c.is_alphabetic() {
            4
        } else if c.is_ascii_punctuation() && !"$+<=>^`|~".contains(c) {
            1
        } else {
            2
        }
    }
    let primary = |s: &str| -> Vec<(u8, String)> {
        s.chars()
            .map(|c| (class(c), c.to_lowercase().collect()))
            .collect()
    };
    primary(a).cmp(&primary(b)).then_with(|| {
        // the same letters: lower case first (ICU's tertiary difference)
        let t = |s: &str| -> Vec<bool> { s.chars().map(char::is_uppercase).collect() };
        t(a).cmp(&t(b))
    })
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
