//! The JSON texts of the resolver: one value has one text on every host, with the members of an object in the order of their names and
//! each number as JavaScript writes it.

use serde_json::Value;

/// number is the text that JavaScript gives a number: the shortest digits that read back as it, with an exponent from 1e21 and below 1e-6.
pub fn number(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".into();
    }
    let short = format!("{:e}", value.abs());
    let (mantissa, exponent) = short.split_once('e').unwrap_or((&short, "0")); // default: {:e} always writes an exponent
    let digits = mantissa.replace('.', "");
    // point is the place of the decimal point after the first digit of digits.
    let point = exponent.parse::<i32>().unwrap_or(0) + 1; // default: the exponent of {:e} is always an integer
    let count = digits.len() as i32;
    let body = if count <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - count) as usize))
    } else if 0 < point && point <= 21 {
        format!(
            "{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        )
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat(-point as usize))
    } else {
        let sign = if point > 0 { '+' } else { '-' };
        let rest = if count > 1 {
            format!(".{}", &digits[1..])
        } else {
            String::new()
        };
        format!("{}{rest}e{sign}{}", &digits[..1], (point - 1).abs())
    };
    if value < 0.0 {
        format!("-{body}")
    } else {
        body
    }
}

/// word is the text of a value: a text, a number, true or false, and the empty text for null; none for an array or an object.
pub fn word(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some(String::new()),
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(each) => Some(number(each.as_f64().unwrap_or(0.0))), // default: a number of JSON always reads as a double
        Value::Array(_) | Value::Object(_) => None,
    }
}

/// equal reports whether a and b are equal JSON values: numbers by value and objects by members.
pub fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(name, a)| b.get(name).is_some_and(|b| equal(a, b)))
        }
        _ => a == b,
    }
}

/// write_text writes text as a JSON text.
pub fn write_text(out: &mut String, text: &str) {
    out.push('"');
    let mut from = 0;
    for (at, byte) in text.bytes().enumerate() {
        if byte >= 0x20 && byte != b'"' && byte != b'\\' {
            continue;
        }
        out.push_str(&text[from..at]);
        match byte {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            _ => out.push_str(&format!("\\u{byte:04x}")),
        }
        from = at + 1;
    }
    out.push_str(&text[from..]);
    out.push('"');
}

/// write_value writes value as JSON, the members of each object by name.
pub fn write_value(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(each) => out.push_str(&number(each.as_f64().unwrap_or(0.0))), // default: a number of JSON always reads as a double
        Value::String(text) => write_text(out, text),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Object(members) => {
            // A build of the workspace can keep the members in the order of the text, so the order is made here.
            let mut names: Vec<&String> = members.keys().collect();
            names.sort_unstable();
            out.push('{');
            for (i, name) in names.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_text(out, name);
                out.push(':');
                write_value(out, &members[name]);
            }
            out.push('}');
        }
    }
}

/// token is name as a token of a JSON pointer.
pub fn token(name: &str) -> String {
    if name.contains(['~', '/']) {
        name.replace('~', "~0").replace('/', "~1")
    } else {
        name.into()
    }
}

/// tokens are the tokens of a JSON pointer, none of them for the empty one.
pub fn tokens(pointer: &str) -> Vec<String> {
    pointer
        .split('/')
        .skip(1)
        .map(|each| each.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// step is the member or the element of value that a token names: an index is 0 or a decimal without a leading zero.
pub fn step<'a>(value: &'a Value, token: &str) -> Option<&'a Value> {
    match value {
        Value::Object(members) => members.get(token),
        Value::Array(items) => {
            let digits = !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_digit());
            if !digits || token.len() > 1 && token.starts_with('0') {
                return None;
            }
            items.get(token.parse::<usize>().ok()?)
        }
        _ => None,
    }
}
