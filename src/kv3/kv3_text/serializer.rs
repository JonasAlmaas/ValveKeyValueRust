use std::io::Write;

use indexmap::IndexMap;

use crate::kv3::kv3_text::NEW_LINE;
use crate::{MapEntry, Object};

fn write_indent(out: &mut impl Write, indent: usize) -> Result<(), std::io::Error> {
    for _ in 0..indent {
        out.write_all(b"\t")?;
    }
    Ok(())
}

fn escape_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_multiline(obj: &Object) -> bool {
    match obj {
        Object::Null => false,
        Object::String(_) => false,
        Object::Int(_) => false,
        Object::Float(_) => false,
        Object::Bool(_) => false,
        Object::Map(_) => true,
        Object::Array(arr) => {
            !arr.is_empty() && matches!(arr[0], Object::Array(_) | Object::Map(_))
        }
        Object::Blob(_) => true,
    }
}

fn is_complex_identifier(s: &str) -> bool {
    matches!(s.chars().next(), Some('0'..='9'))
        || s.chars()
            .any(|r| !matches!(r, 'a'..='z' | 'A'..='Z' | '_' | '0'..='9'))
}

fn serialize_map(
    out: &mut impl Write,
    map: &IndexMap<String, MapEntry>,
    indent: usize,
) -> Result<(), std::io::Error> {
    out.write_all(b"{")?;
    out.write_all(NEW_LINE)?;

    {
        let indent = indent + 1;

        for (k, v) in map {
            write_indent(out, indent)?;

            if is_complex_identifier(k) {
                out.write_fmt(format_args!("\"{}\"", escape_string(k)))?;
            } else {
                out.write_fmt(format_args!("{}", k))?;
            }

            out.write_all(b" = ")?;

            if let Some(flag) = &v.flag {
                out.write_fmt(format_args!("{}:", flag))?;
            }

            if is_multiline(&v.value) {
                out.write_all(NEW_LINE)?;
                if !matches!(v.value, Object::Blob(_)) {
                    write_indent(out, indent)?;
                }
            }

            serialize_object(out, &v.value, indent)?;
            out.write_all(NEW_LINE)?;
        }
    }

    write_indent(out, indent)?;
    out.write_all(b"}")?;

    Ok(())
}

fn serialize_array(
    out: &mut impl Write,
    arr: &[Object],
    indent: usize,
) -> Result<(), std::io::Error> {
    let multiline = !arr.is_empty() && matches!(arr[0], Object::Array(_) | Object::Map(_));

    out.write_all(b"[")?;

    {
        let indent = indent + 1;

        if multiline {
            out.write_all(NEW_LINE)?;
            write_indent(out, indent)?;
        } else {
            out.write_all(b" ")?;
        }

        for (ix, v) in arr.iter().enumerate() {
            serialize_object(out, v, indent)?;

            if ix < arr.len() - 1 {
                out.write_all(b",")?;
                if multiline {
                    out.write_all(NEW_LINE)?;
                    write_indent(out, indent)?;
                } else {
                    out.write_all(b" ")?;
                }
            } else if !multiline {
                out.write_all(b" ")?;
            }
        }
    }

    if multiline {
        out.write_all(NEW_LINE)?;
        write_indent(out, indent)?;
    }

    out.write_all(b"]")?;

    Ok(())
}

fn serialize_blob(out: &mut impl Write, blob: &[u8], indent: usize) -> Result<(), std::io::Error> {
    out.write_all(b"#[")?;
    out.write_all(NEW_LINE)?;

    {
        let indent = indent + 1;

        for (ix, b) in blob.iter().enumerate() {
            out.write_fmt(format_args!("{b:02X}"))?;

            if (ix + 1) % 32 == 0 {
                out.write_all(NEW_LINE)?;
                write_indent(out, indent)?;
            } else if ix < blob.len() - 1 {
                out.write_all(b" ")?;
            }
        }
    }

    out.write_all(NEW_LINE)?;
    write_indent(out, indent)?;
    out.write_all(b"]")?;

    Ok(())
}

pub fn serialize_object(
    out: &mut impl Write,
    obj: &Object,
    indent: usize,
) -> Result<(), std::io::Error> {
    match obj {
        Object::Null => out.write_all(b"null"),
        Object::String(v) => out.write_fmt(format_args!("\"{}\"", escape_string(v))),
        Object::Int(v) => out.write_all(v.to_string().as_bytes()),
        Object::Float(v) => {
            let s = v.to_string();
            if s.contains('.') || s.contains('e') {
                out.write_all(s.as_bytes())
            } else {
                out.write_fmt(format_args!("{v}.0"))
            }
        }
        Object::Bool(v) => out.write_all(v.to_string().as_bytes()),
        Object::Map(map) => serialize_map(out, map, indent),
        Object::Array(arr) => serialize_array(out, arr, indent),
        Object::Blob(blob) => serialize_blob(out, blob, indent),
    }
}

#[cfg(test)]
mod tests {
    use crate::map;

    use super::*;
    use indexmap::indexmap;

    #[test]
    fn test_null() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &Object::Null, 0).unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(str, "null");
    }

    #[test]
    fn test_string() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &"test string".into(), 0).unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(str, "\"test string\"");
    }

    #[test]
    fn test_string_escape_quote() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &"say \"hello\"".into(), 0).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), r#""say \"hello\"""#);
    }

    #[test]
    fn test_string_escape_backslash() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &"a\\b".into(), 0).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), r#""a\\b""#);
    }

    #[test]
    fn test_string_escape_newline() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &"line1\nline2".into(), 0).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "\"line1\\nline2\"");
    }

    #[test]
    fn test_string_escape_tab() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &"a\tb".into(), 0).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "\"a\\tb\"");
    }

    #[test]
    fn test_int() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &1234567890.into(), 0).unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(str, "1234567890");
    }

    #[test]
    fn test_bool_true() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &true.into(), 0).unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(str, "true");
    }

    #[test]
    fn test_bool_false() {
        let mut buf = Vec::new();
        serialize_object(&mut buf, &false.into(), 0).unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(str, "false");
    }

    #[test]
    fn test_serialize_map() {
        let mut buf = Vec::new();
        serialize_map(
            &mut buf,
            &indexmap! {
               "foo".to_string() => Object::Null.into(),
               "bar".to_string() => 1234.into(),
               "baz".to_string() => MapEntry {
                   value: "my string".into(),
                   flag: Some("flag1".to_string()),
               },
            },
            0,
        )
        .unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(
            str,
            "{\r
\tfoo = null\r
\tbar = 1234\r
\tbaz = flag1:\"my string\"\r
}"
        );
    }

    #[test]
    fn test_serialize_array() {
        let mut buf = Vec::new();
        serialize_array(&mut buf, &vec![1234.into(), 5678.into(), 9012.into()], 0).unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(str, "[ 1234, 5678, 9012 ]");
    }

    #[test]
    fn test_serialize_multiline_array() {
        let mut buf = Vec::new();
        serialize_array(
            &mut buf,
            &vec![
                map! {
                    "foo" => 1,
                    "bar" => 2,
                },
                map! {
                    "foo" => 3,
                    "bar" => 4,
                },
            ],
            0,
        )
        .unwrap();
        let str = String::from_utf8(buf).unwrap();
        assert_eq!(
            str,
            "[\r
\t{\r
\t\tfoo = 1\r
\t\tbar = 2\r
\t},\r
\t{\r
\t\tfoo = 3\r
\t\tbar = 4\r
\t}\r
]"
        );
    }
}
