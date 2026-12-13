//! JSON exactly as the Node server reads and writes it: keys in the order they came (serde_json `preserve_order`),
//! numbers as JavaScript numbers (`JSON.stringify(1.0)` is `1`, `1e21` is `1e+21`, integers past 2^53 lose their
//! last digits), and the three names JavaScript objects already have refused wherever JSON comes in.

use serde_json::{Map, Number, Value};
use std::fmt::Write as _;

/// The names the Node server refuses in anything sent (`api.mjs` `BAD_KEYS`, 0.20.0).
pub const BAD_KEYS: [&str; 3] = ["__proto__", "constructor", "prototype"];

/// Why a body isn't taken.
#[derive(Debug, PartialEq, Eq)]
pub enum BodyProblem {
    /// Not JSON at all.
    NotJson,
    /// It has one of [`BAD_KEYS`] in it, anywhere.
    BadKey,
}

/// Reads a request body as `JSON.parse` would, numbers made JavaScript numbers. Not an object (or `null`, a number,
/// a list): an empty object, as the Node server treats it.
pub fn parse_body(raw: &[u8]) -> Result<Value, BodyProblem> {
    let text = std::str::from_utf8(raw).map_err(|_| BodyProblem::NotJson)?;
    let v: Value = serde_json::from_str(text).map_err(|_| BodyProblem::NotJson)?;
    if has_bad_key(&v) {
        return Err(BodyProblem::BadKey);
    }
    let v = js_numbers(v);
    Ok(if v.is_object() {
        v
    } else {
        Value::Object(Map::new())
    })
}

fn has_bad_key(v: &Value) -> bool {
    match v {
        Value::Object(m) => m
            .iter()
            .any(|(k, v)| BAD_KEYS.contains(&k.as_str()) || has_bad_key(v)),
        Value::Array(a) => a.iter().any(has_bad_key),
        _ => false,
    }
}

/// Every number made what JavaScript holds: a double. Whole numbers that fit exactly stay whole.
pub fn js_numbers(v: Value) -> Value {
    match v {
        Value::Number(n) => Value::Number(js_number(&n)),
        Value::Array(a) => Value::Array(a.into_iter().map(js_numbers).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k, js_numbers(v))).collect()),
        other => other,
    }
}

fn js_number(n: &Number) -> Number {
    const SAFE: i64 = 9_007_199_254_740_992; // 2^53
    if let Some(i) = n.as_i64() {
        if (-SAFE..=SAFE).contains(&i) {
            return Number::from(i);
        }
    }
    let f = n.as_f64().unwrap_or(0.0);
    whole(f).map_or_else(
        || Number::from_f64(f).unwrap_or_else(|| Number::from(0)),
        Number::from,
    )
}

/// A double that's a whole number small enough to hold exactly, as an integer.
fn whole(f: f64) -> Option<i64> {
    if f.is_finite() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_992.0 {
        #[allow(clippy::cast_possible_truncation)]
        Some(f as i64)
    } else {
        None
    }
}

/// `JSON.stringify(v)`: no spaces, keys in order, numbers as JavaScript prints them.
pub fn stringify(v: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, v);
    out
}

fn write_value(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number_text(n)),
        Value::String(s) => {
            out.push_str(&serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()))
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, x);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".into()));
                out.push(':');
                write_value(out, x);
            }
            out.push('}');
        }
    }
}

fn number_text(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return js_double(u as f64);
    }
    js_double(n.as_f64().unwrap_or(0.0))
}

/// A double as JavaScript's `Number.prototype.toString` writes it (ECMA-262 Number::toString), from the shortest
/// digits that read back to the same double.
pub fn js_double(f: f64) -> String {
    if !f.is_finite() {
        return "null".into(); // JSON.stringify(NaN) and Infinity
    }
    if f == 0.0 {
        return "0".into();
    }
    let sign = if f < 0.0 { "-" } else { "" };
    // "d.ddde±x": Rust's shortest round-trip digits
    let sci = format!("{:e}", f.abs());
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mant.chars().filter(char::is_ascii_digit).collect();
    let e: i64 = exp.parse().unwrap_or(0);
    let k = digits.len() as i64;
    let n = e + 1; // where the point goes
    let mut s = String::from(sign);
    if k <= n && n <= 21 {
        s.push_str(&digits);
        s.push_str(&"0".repeat((n - k) as usize));
    } else if 0 < n && n <= 21 {
        let (a, b) = digits.split_at(n as usize);
        let _ = write!(s, "{a}.{b}");
    } else if -6 < n && n <= 0 {
        let _ = write!(s, "0.{}{digits}", "0".repeat((-n) as usize));
    } else {
        let (first, rest) = digits.split_at(1);
        s.push_str(first);
        if !rest.is_empty() {
            s.push('.');
            s.push_str(rest);
        }
        let _ = write!(s, "e{}{}", if n > 0 { "+" } else { "-" }, (n - 1).abs());
    }
    s
}

/// `JSON.stringify(v, null, 2)`: two spaces, keys in order, JavaScript's numbers, `{}` and `[]` when empty.
pub fn stringify_pretty(v: &Value) -> String {
    let mut out = String::new();
    pretty(&mut out, v, 0);
    out
}

fn pretty(out: &mut String, v: &Value, depth: usize) {
    let pad = |n: usize| "  ".repeat(n);
    match v {
        Value::Array(a) if !a.is_empty() => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                pretty(out, x, depth + 1);
                if i + 1 < a.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        Value::Object(m) if !m.is_empty() => {
            out.push_str("{\n");
            for (i, (k, x)) in m.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".into()));
                out.push_str(": ");
                pretty(out, x, depth + 1);
                if i + 1 < m.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        other => write_value(out, other),
    }
}

/// `{ id, ...data }`: the id first, then the data's keys (a key `id` in the data keeps the first place, its value
/// the data's), as a JavaScript spread makes it.
pub fn with_first(key: &str, first: Value, data: &Value) -> Value {
    let mut m = Map::new();
    m.insert(key.to_string(), first);
    if let Some(d) = data.as_object() {
        for (k, v) in d {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

/// `obj[key] = v` for an object (anything else is left as it is: never a panic).
pub fn set(obj: &mut Value, key: &str, v: Value) {
    if let Value::Object(m) = obj {
        m.insert(key.to_string(), v);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_javascript_writes_them() {
        for (f, js) in [
            (1.0, "1"),
            (-0.5, "-0.5"),
            (0.1, "0.1"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (1.5e-7, "1.5e-7"),
            (0.000001, "0.000001"),
            (123.456, "123.456"),
            (1796428800000.0, "1796428800000"),
            (2.5e300, "2.5e+300"),
        ] {
            assert_eq!(js_double(f), js, "{f}");
        }
        let v: Value =
            serde_json::from_str(r#"{"a":1.0,"b":9007199254740993,"c":[2.50,-0.0]}"#).unwrap();
        assert_eq!(
            stringify(&js_numbers(v)),
            r#"{"a":1,"b":9007199254740992,"c":[2.5,0]}"#
        );
    }

    #[test]
    fn keys_keep_their_order_and_a_repeated_key_keeps_its_place() {
        let v = parse_body(br#"{"z":1,"a":2,"z":3}"#).unwrap();
        assert_eq!(stringify(&v), r#"{"z":3,"a":2}"#);
    }

    #[test]
    fn bodies_as_the_node_server_takes_them() {
        assert_eq!(parse_body(b"nope"), Err(BodyProblem::NotJson));
        assert_eq!(
            parse_body(br#"{"a":{"constructor":{}}}"#),
            Err(BodyProblem::BadKey)
        );
        assert_eq!(
            parse_body(br#"[{"__proto__":1}]"#),
            Err(BodyProblem::BadKey)
        );
        assert_eq!(stringify(&parse_body(b"null").unwrap()), "{}");
        assert_eq!(stringify(&parse_body(b"[1]").unwrap()), "{}");
        assert_eq!(
            stringify(&serde_json::json!({"s":"a\"b\n\u{1}é/"})),
            r#"{"s":"a\"b\n\u0001é/"}"#
        );
    }
}
