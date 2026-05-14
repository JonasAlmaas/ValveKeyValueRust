use std::iter::Peekable;
use std::slice::Iter;

use indexmap::IndexMap;

use crate::kv3::kv3_text::tokenizer::{Token, tokenize};
use crate::{Object, ParserError};

fn consume_comments(it: &mut Peekable<Iter<Token>>) {
    while let Some(t) = it.peek() {
        match t {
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

fn parse_map(it: &mut Peekable<Iter<Token>>) -> Result<Object, ParserError> {
    let mut result = IndexMap::new();

    consume_comments(it);

    while let Some(t) = it.next() {
        match t {
            Token::RightCurly => return Ok(Object::Map(result)),
            Token::Identifier(key) => {
                if result.contains_key(key) {
                    return Err(ParserError::DuplicateKey(key.clone()));
                }

                consume_comments(it);

                let t = it.next().ok_or(ParserError::EarlyEnd)?;
                if matches!(t, Token::Equal) {
                    let mut flag = None;

                    // Check for flags
                    if let Some(Token::Identifier(flag_id)) = it.peek()
                        && !is_keyword(flag_id)
                    {
                        _ = it.next();
                        let t = it.next().ok_or(ParserError::EarlyEnd)?;
                        if matches!(t, Token::Colon) {
                            flag = Some(flag_id.clone());
                        } else {
                            return Err(ParserError::UnexpectedToken(format!(
                                "Expected<:>  Actual<{t:?}>"
                            )));
                        }
                    }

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

fn parse_array(it: &mut Peekable<Iter<Token>>) -> Result<Object, ParserError> {
    let mut result = Vec::new();

    while matches!(it.peek(), Some(_)) {
        consume_comments(it);

        if matches!(it.peek(), Some(Token::RightSquare)) {
            it.next();
            return Ok(Object::Array(result));
        }

        result.push(parse_obj(it)?);

        consume_comments(it);
        if matches!(it.peek(), Some(Token::Comma)) {
            _ = it.next();
        }
    }

    Err(ParserError::UnterminatedArray)
}

fn parse_obj(it: &mut Peekable<Iter<Token>>) -> Result<Object, ParserError> {
    consume_comments(it);

    let t = it.next().ok_or(ParserError::EarlyEnd)?;
    match t {
        Token::LeftCurly => parse_map(it),
        Token::LeftSquare => parse_array(it),
        Token::String(v) => Ok(Object::String(v.clone())),
        Token::Int(v) => Ok(Object::Int(*v)),
        Token::Float(v) => Ok(Object::Float(*v)),
        Token::Identifier(id) => {
            if is_keyword(id) {
                match id.as_str() {
                    "null" => Ok(Object::Null),
                    "true" => Ok(Object::Bool(true)),
                    "false" => Ok(Object::Bool(false)),
                    _ => Err(ParserError::UnexpectedToken(format!(
                        "Unknown keyword \"{id}\""
                    ))),
                }
            } else {
                Err(ParserError::UnexpectedToken(format!(
                    "Expected<keyword>  Actual<{id}>"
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
    use indexmap::indexmap;

    use crate::MapEntry;

    use super::*;

    #[test]
    fn parse_empty_object() -> Result<(), ParserError> {
        let input = "{}";
        let expected = Object::Map(IndexMap::new());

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

        let expected = Object::Map(indexmap! {
            "foo".to_string() => MapEntry::new(Object::Int(1)),
            "bar".to_string() => MapEntry::new(Object::Float(3.14)),
            "baz".to_string() => MapEntry::new(Object::String("my string".to_string())),
        });

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_map_with_array() -> Result<(), ParserError> {
        let input = "{ foo = [ 1, 2, 3 ] }";
        let expected = Object::Map(indexmap! {
            "foo".to_string() => MapEntry::new(Object::Array(vec![
                Object::Int(1),
                Object::Int(2),
                Object::Int(3),
            ]))
        });

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_simple_array() -> Result<(), ParserError> {
        let input = "[ 1, 2, 3 ]";
        let expected = Object::Array(vec![Object::Int(1), Object::Int(2), Object::Int(3)]);

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn parse_nested_array() -> Result<(), ParserError> {
        let input = "[ [ 1, 2 ], 3 ]";
        let expected = Object::Array(vec![
            Object::Array(vec![Object::Int(1), Object::Int(2)]),
            Object::Int(3),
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
        let expected = Object::Map(indexmap! {
            "foo".to_string() => MapEntry::new(Object::Bool(true)),
            "bar".to_string() => MapEntry::new(Object::Bool(false)),
            "baz".to_string() => MapEntry::new(Object::String("my string".to_string())),
            "aa".to_string() => MapEntry::new(Object::Map(indexmap! {
                "foo".to_string() => MapEntry::new(Object::Int(12)),
                "bar".to_string() => MapEntry::new(Object::Float(3.14)),
            })),
            "bb".to_string() => MapEntry::new(Object::Array(vec![
                Object::Int(0),
                Object::Int(1),
                Object::Int(2),
            ])),
            "cc".to_string() => MapEntry::new(Object::Array(vec![
                Object::Map(indexmap! {
                    "inner".to_string() => MapEntry::new(Object::Bool(true))
                })
            ])),
        });

        let actual = parse(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }
}
