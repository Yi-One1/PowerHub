//! 配置里那些"数字既可能是数字也可能是字符串"的字段的小工具。

use serde_json::{Map, Value};

/// 按 Python `int(str(value), 0)` 的语义取整数：支持 `16`、`"16"`、`"0x10"`。
#[must_use]
pub fn value_to_int(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| {
            number
                .as_u64()
                .and_then(|n| i64::try_from(n).ok())
                .or_else(|| number.as_f64().map(|f| f.trunc() as i64))
        }),
        Value::String(text) => parse_int_literal(text),
        Value::Bool(flag) => Some(i64::from(*flag)),
        _ => None,
    }
}

/// 解析 `123` / `0x7B` 这类字面量。
#[must_use]
pub fn parse_int_literal(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Some(rest) = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
    {
        return i64::from_str_radix(rest, 16).ok();
    }
    text.parse::<i64>().ok()
}

/// 取列表字段：单个值也算一元列表（对应 Python 的 `_as_list`）。
#[must_use]
pub fn value_list(value: Option<&Value>) -> Vec<&Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().collect(),
        Some(other) => vec![other],
    }
}

/// 取整数列表；无法解析的项直接跳过。
#[must_use]
pub fn int_list(value: Option<&Value>) -> Vec<i64> {
    value_list(value)
        .into_iter()
        .filter_map(value_to_int)
        .collect()
}

/// 取字符串列表。
#[must_use]
pub fn string_list(value: Option<&Value>) -> Vec<String> {
    value_list(value)
        .into_iter()
        .filter_map(|item| match item {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        })
        .collect()
}

/// 取字符串字段。
#[must_use]
pub fn string_field<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

/// 取整数字段。
#[must_use]
pub fn int_field(map: &Map<String, Value>, key: &str) -> Option<i64> {
    map.get(key).and_then(value_to_int)
}

/// 取布尔字段（只认真正的布尔值，与 Python 的 `bool(...)` 保持宽松差异最小）。
#[must_use]
pub fn bool_field(map: &Map<String, Value>, key: &str) -> Option<bool> {
    map.get(key).and_then(Value::as_bool)
}

/// 把十六进制文本解成字节；允许用空白分隔（对应 `bytes.fromhex`）。
#[must_use]
pub fn decode_hex(text: &str) -> Option<Vec<u8>> {
    let compact: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    if compact.is_empty() {
        return Some(Vec::new());
    }
    if compact.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(compact.len() / 2);
    let bytes = compact.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let pair = std::str::from_utf8(&bytes[index..index + 2]).ok()?;
        out.push(u8::from_str_radix(pair, 16).ok()?);
        index += 2;
    }
    Some(out)
}

/// 十六进制展示：`13 4A 60`。
#[must_use]
pub fn hex_upper(data: &[u8]) -> String {
    data.iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 把字符串补成以 0 结尾的 UTF-16 缓冲。
#[must_use]
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn int_literals_follow_python_base_zero() {
        assert_eq!(parse_int_literal("16"), Some(16));
        assert_eq!(parse_int_literal("0x10"), Some(16));
        assert_eq!(parse_int_literal(" 0X0A "), Some(10));
        assert_eq!(parse_int_literal("x"), None);
    }

    #[test]
    fn value_to_int_accepts_numbers_strings_and_bools() {
        assert_eq!(value_to_int(&json!(46)), Some(46));
        assert_eq!(value_to_int(&json!("0x2e")), Some(46));
        assert_eq!(value_to_int(&json!(true)), Some(1));
        assert_eq!(value_to_int(&json!(1.9)), Some(1));
    }

    #[test]
    fn lists_flatten_single_values() {
        assert_eq!(int_list(Some(&json!(100))), vec![100]);
        assert_eq!(int_list(Some(&json!([0x100, "0x101"]))), vec![0x100, 0x101]);
        assert_eq!(string_list(Some(&json!("abc"))), vec!["abc"]);
        assert!(int_list(None).is_empty());
    }

    #[test]
    fn decode_hex_allows_whitespace() {
        assert_eq!(decode_hex("13 4A 01").unwrap(), vec![0x13, 0x4A, 0x01]);
        assert_eq!(decode_hex("").unwrap(), Vec::<u8>::new());
        assert!(decode_hex("123").is_none());
        assert!(decode_hex("zz").is_none());
    }

    #[test]
    fn hex_upper_is_space_separated() {
        assert_eq!(hex_upper(&[0x13, 0x4A, 0x01]), "13 4A 01");
    }
}
