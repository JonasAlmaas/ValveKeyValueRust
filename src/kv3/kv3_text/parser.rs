use std::iter::Peekable;
use std::slice::Iter;

use indexmap::IndexMap;

use crate::kv3::kv3_text::tokenizer::{Token, TokenSpan, tokenize};
use crate::{Object, ParserError};

fn consume_comments(it: &mut Peekable<Iter<TokenSpan>>) {
    while let Some(t) = it.peek() {
        match &t.token {
            Token::Comment(_) => _ = it.next(),
            _ => return,
        }
    }
}

fn is_keyword(id: &str) -> bool {
    match id {
        "null" | "true" | "false" => true,
        _ => false,
    }
}

fn parse_flag(it: &mut Peekable<Iter<TokenSpan>>) -> Result<Option<String>, ParserError> {
    // Check for flags
    if let Some(TokenSpan {
        token: Token::Identifier(flag_name),
        ..
    }) = it.peek()
        && !is_keyword(flag_name)
    {
        _ = it.next();
        let t = it.next().ok_or(ParserError::EarlyEnd)?;
        if matches!(
            t,
            TokenSpan {
                token: Token::Colon,
                ..
            }
        ) {
            Ok(Some(flag_name.clone()))
        } else {
            Err(ParserError::UnexpectedToken(format!(
                "Expected<:>  Actual<{t:?}>"
            )))
        }
    } else {
        Ok(None)
    }
}

fn parse_map(it: &mut Peekable<Iter<TokenSpan>>) -> Result<Object, ParserError> {
    let mut result = IndexMap::new();

    consume_comments(it);

    while let Some(t) = it.next() {
        match &t.token {
            Token::RightCurly => return Ok(Object::Map(result)),
            Token::Identifier(key) | Token::String(key) => {
                if result.contains_key(key) {
                    return Err(ParserError::DuplicateKey(key.clone()));
                }

                consume_comments(it);

                let t = it.next().ok_or(ParserError::EarlyEnd)?;
                if matches!(t.token, Token::Equal) {
                    let flag = parse_flag(it)?;
                    let value = parse_obj(it)?;
                    result.insert(key.clone(), crate::MapEntry { value, flag });
                } else {
                    return Err(ParserError::UnexpectedToken(format!(
                        "Expected<=>  Actual<{t:?}>"
                    )));
                }
            }
            Token::Comment(_) => unreachable!(),
            _ => {
                return Err(ParserError::UnexpectedToken(format!(
                    "Expected<'}}' | Identifier>  Actual<{t:?}>"
                )));
            }
        }

        consume_comments(it);
    }

    Err(ParserError::UnterminatedMap)
}

fn parse_array(it: &mut Peekable<Iter<TokenSpan>>) -> Result<Object, ParserError> {
    let mut result = Vec::new();

    while matches!(it.peek(), Some(_)) {
        consume_comments(it);

        if matches!(
            it.peek(),
            Some(TokenSpan {
                token: Token::RightSquare,
                ..
            })
        ) {
            it.next();
            return Ok(Object::Array(result));
        }

        result.push(parse_obj(it)?);

        consume_comments(it);
        if matches!(
            it.peek(),
            Some(TokenSpan {
                token: Token::Comma,
                ..
            })
        ) {
            _ = it.next();
        }
    }

    Err(ParserError::UnterminatedArray)
}

fn parse_obj(it: &mut Peekable<Iter<TokenSpan>>) -> Result<Object, ParserError> {
    consume_comments(it);

    let t = it.next().ok_or(ParserError::EarlyEnd)?;
    match &t.token {
        Token::String(v) => Ok(Object::String(v.clone())),
        Token::Int(v) => Ok(Object::Int(*v)),
        Token::Float(v) => Ok(Object::Float(*v)),
        Token::Blob(v) => Ok(Object::Blob(v.clone())),
        Token::LeftCurly => parse_map(it),
        Token::LeftSquare => parse_array(it),
        Token::Identifier(v) => {
            if is_keyword(&v) {
                match v.as_str() {
                    "null" => Ok(Object::Null),
                    "true" => Ok(Object::Bool(true)),
                    "false" => Ok(Object::Bool(false)),
                    _ => Err(ParserError::UnexpectedToken(format!(
                        "Unknown keyword \"{v}\""
                    ))),
                }
            } else {
                Err(ParserError::UnexpectedToken(format!(
                    "Expected<keyword>  Actual<{v}>"
                )))
            }
        }
        Token::RightCurly | Token::RightSquare | Token::Comma | Token::Equal | Token::Colon => {
            Err(ParserError::UnexpectedToken(format!("{t:?}")))
        }
        Token::Comment(_) => unreachable!(),
    }
}

pub fn parse(input: &str) -> Result<Object, ParserError> {
    let tokens = tokenize(input)?;
    let mut it = tokens.iter().peekable();
    parse_obj(&mut it)
}

#[cfg(test)]
mod tests {
    use crate::map;

    use super::*;

    #[test]
    fn parse_empty_object() -> Result<(), ParserError> {
        let input = "{}";
        let expected = map! {};

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_empty_array() -> Result<(), ParserError> {
        let input = "[]";
        let expected = Object::Array(Vec::new());

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_simple_object() -> Result<(), ParserError> {
        let input = r#"
{
    foo = 1
    bar = 3.14
    baz = "my string"
}
"#;
        let expected = map! {
            "foo" => 1,
            "bar" => 3.14,
            "baz" => "my string",
        };

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_map_with_array() -> Result<(), ParserError> {
        let input = "{ foo = [ 1, 2, 3 ] }";
        let expected = map! {
            "foo" => vec![1, 2, 3]
        };

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_simple_array() -> Result<(), ParserError> {
        let input = "[ 1, 2, 3 ]";
        let expected = vec![1, 2, 3].into();

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_nested_array() -> Result<(), ParserError> {
        let input = "[ [ 1, 2 ], 3 ]";
        let expected = Object::Array(vec![vec![1, 2].into(), 3.into()]);

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_blob() -> Result<(), ParserError> {
        let input = "#[ 89 50 4E 47 0D 0A 1A 0A 00 00 00 0D ]";
        let expected = Object::Blob(vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D,
        ]);

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_complex_map() -> Result<(), ParserError> {
        let input = r#"
<!-- Header -->
{
    // This is a comment
    foo = true
    bar=false
    baz = "my string"
    aa =
    {
        foo = 12
        bar = 3.14
    }
    bb = /* Inner comment */ [ 0, 1, 2 ]
    cc =
    [
        {
            inner = true
        }
    ]
}
"#;
        let expected = map! {
            "foo" => true,
            "bar" => false,
            "baz" => "my string",
            "aa" => map! {
                "foo" => 12,
                "bar" => 3.14,
            },
            "bb" => vec![0, 1, 2],
            "cc" => vec![
                map! {
                    "inner" => true
                }
            ],
        };

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }
}
