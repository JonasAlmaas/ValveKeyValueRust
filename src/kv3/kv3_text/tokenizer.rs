use std::iter::Peekable;
use std::str::Chars;

use crate::ParserError;

#[derive(Debug)]
struct Cursor {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, PartialEq)]
pub enum Token {
    // `{`
    LeftCurly,
    /// `}`
    RightCurly,
    /// `[`
    LeftSquare,
    /// `]`
    RightSquare,
    /// `,`
    Comma,
    /// `=`
    Equal,
    /// `'`
    Colon,

    /// `//` | `/*` .. `*/` | `<!--` ... `-->`
    Comment(String),

    /// `"hello"` | `"""\n` ... `\n"""`
    String(String),
    /// `3`
    Int(i64),
    /// `3.14`
    Float(f64),
    /// `#[` `]`
    Blob(Vec<u8>),

    Identifier(String),
}

#[derive(Debug)]
#[allow(unused)]
pub struct TokenWrapper {
    pub token: Token,
    pub text: String,
    pub line: usize,
    pub column: usize,
}

impl PartialEq<Token> for TokenWrapper {
    fn eq(&self, token: &Token) -> bool {
        &self.token == token
    }
}

fn get_xml_comment(
    it: &mut Peekable<Chars>,
    cursor: &mut Cursor,
) -> Result<TokenWrapper, ParserError> {
    let mut text = String::new();

    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    if !matches!(it.next(), Some('<'))
        || !matches!(it.next(), Some('!'))
        || !matches!(it.next(), Some('-'))
        || !matches!(it.next(), Some('-'))
    {
        return Err(ParserError::UnexpectedSymbol(
            "XML style comments must start with <!--".to_string(),
        ));
    }

    text.push_str("<!--");
    cursor.column += 4;

    while let Some(c) = it.next() {
        text.push(c);

        if c == '\n' {
            cursor.line += 1;
            cursor.column = 1;
        } else {
            cursor.column += 1;
        }

        if text.ends_with("-->") {
            return Ok(TokenWrapper {
                token: Token::Comment(text[4..text.len() - 3].trim().to_string()),
                text,
                line: token_cursor.line,
                column: token_cursor.column,
            });
        }
    }

    Err(ParserError::UnterminatedComment)
}

fn get_single_line_comment(
    it: &mut Peekable<Chars>,
    cursor: &mut Cursor,
) -> Result<TokenWrapper, ParserError> {
    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    let mut text = String::from("//");

    while let Some(&c) = it.peek() {
        match c {
            '\n' => {
                cursor.line += 1;
                cursor.column = 1;
                break;
            }
            _ => {
                text.push(c);
                it.next();
                cursor.column += 1;
            }
        }
    }

    Ok(TokenWrapper {
        token: Token::Comment(text[2..].trim().to_string()),
        text,
        line: token_cursor.line,
        column: token_cursor.column,
    })
}

fn get_multiline_comment(
    it: &mut Peekable<Chars>,
    cursor: &mut Cursor,
) -> Result<TokenWrapper, ParserError> {
    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    let mut text = String::from("/*");
    let mut prev = ' ';

    while let Some(c) = it.next() {
        match c {
            '/' if prev == '*' => {
                return Ok(TokenWrapper {
                    token: Token::Comment(text[2..text.len() - 2].trim().to_string()),
                    text,
                    line: token_cursor.line,
                    column: token_cursor.column,
                });
            }
            _ => {
                text.push(c);
                prev = c;
            }
        }
    }
    Err(ParserError::UnterminatedComment)
}

fn get_multiline_string(
    it: &mut Peekable<Chars>,
    cursor: &mut Cursor,
) -> Result<TokenWrapper, ParserError> {
    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    if !matches!(it.next(), Some('\n')) {
        return Err(ParserError::UnexpectedSymbol(
            "Multiline string must start with \"\"\"\\n".to_string(),
        ));
    }

    let mut text = String::from("\"\"\"\n");

    cursor.line += 1;
    cursor.column = 1;

    while let Some(c) = it.next() {
        text.push(c);

        if c == '\n' {
            cursor.line += 1;
            cursor.column = 1;
        } else {
            cursor.column += 1;
        }

        if text.ends_with("\n\"\"\"") {
            return Ok(TokenWrapper {
                token: Token::String(text[4..text.len() - 4].to_string()),
                text,
                line: token_cursor.line,
                column: token_cursor.column,
            });
        }
    }

    Err(ParserError::UnterminatedString)
}

fn get_string(it: &mut Peekable<Chars>, cursor: &mut Cursor) -> Result<TokenWrapper, ParserError> {
    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    if matches!(it.peek(), Some('"')) {
        it.next();
        if matches!(it.peek(), Some('"')) {
            it.next();
            return get_multiline_string(it, cursor);
        } else {
            cursor.column += 2;
            return Ok(TokenWrapper {
                token: Token::String("".into()),
                text: "\"\"".into(),
                line: token_cursor.line,
                column: token_cursor.column,
            });
        }
    }

    cursor.column += 1;

    let mut text = String::from("\"");
    let mut result = String::new();

    while let Some(c) = it.next() {
        cursor.column += 1;
        text.push(c);
        match c {
            '"' => {
                return Ok(TokenWrapper {
                    token: Token::String(result),
                    text,
                    line: token_cursor.line,
                    column: token_cursor.column,
                });
            }
            '\\' => {
                let c = it.next().ok_or(ParserError::UnterminatedString)?;
                cursor.column += 1;
                match c {
                    '"' | '\\' => result.push(c),
                    'n' => result.push('\n'),
                    'r' => result.push('\r'),
                    't' => result.push('\t'),
                    //'u' => // TODO: Handle \uHHHH (unicode)
                    _ => return Err(ParserError::InvalidEscape),
                }
            }
            '\n' => return Err(ParserError::UnterminatedString),
            _ => {
                result.push(c);
            }
        }
    }

    Err(ParserError::UnterminatedString)
}

fn get_number(it: &mut Peekable<Chars>, cursor: &mut Cursor) -> Result<TokenWrapper, ParserError> {
    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    let mut text = String::new();

    while let Some(&c) = it.peek() {
        match c {
            '0'..='9' | '+' | '-' | '.' => {
                text.push(c);
                it.next();
                cursor.column += 1;
            }
            _ => break,
        }
    }

    Ok(TokenWrapper {
        token: if text.contains('.') {
            Token::Float(
                text.parse::<f64>()
                    .map_err(|_| ParserError::UnexpectedSymbol("Expected float".to_string()))?,
            )
        } else {
            Token::Int(
                text.parse::<i64>()
                    .map_err(|_| ParserError::UnexpectedSymbol("Expected integer".to_string()))?,
            )
        },
        text,
        line: token_cursor.line,
        column: token_cursor.column,
    })
}

fn get_identifier(
    it: &mut Peekable<Chars>,
    cursor: &mut Cursor,
) -> Result<TokenWrapper, ParserError> {
    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    let mut text = String::new();

    while let Some(&c) = it.peek() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' => {
                text.push(c);
                it.next();
                cursor.column += 1;
            }
            _ => break,
        }
    }

    Ok(TokenWrapper {
        token: Token::Identifier(text.clone()),
        text,
        line: token_cursor.line,
        column: token_cursor.column,
    })
}

fn get_blob(it: &mut Peekable<Chars>, cursor: &mut Cursor) -> Result<TokenWrapper, ParserError> {
    let token_cursor = Cursor {
        line: cursor.line,
        column: cursor.column,
    };

    let mut text = String::from("#[");
    cursor.column += 2;

    let mut data = Vec::new();

    while let Some(c) = it.next() {
        text.push(c);
        cursor.column += 1;

        match c {
            ']' => {
                return Ok(TokenWrapper {
                    token: Token::Blob(data),
                    text,
                    line: token_cursor.line,
                    column: token_cursor.column,
                });
            }
            '0'..='9' | 'a'..='f' | 'A'..='F' => {
                let mut str = String::with_capacity(2);
                str.push(c);
                if let Some(c) = it.next() {
                    if matches!(c, '0'..='9' | 'a'..='f' | 'A'..='F') {
                        text.push(c);
                        cursor.column += 1;

                        str.push(c);
                        data.push(
                            u8::from_str_radix(&str, 16)
                                .map_err(|_| ParserError::UnexpectedSymbol(str))?,
                        );
                    } else {
                        return Err(ParserError::UnexpectedSymbol(str));
                    }
                } else {
                    return Err(ParserError::UnterminatedBlob);
                }
            }
            ' ' | '\t' | '\r' => (),
            '\n' => {
                cursor.line += 1;
                cursor.column = 1;
            }
            _ => (),
        }
    }

    Err(ParserError::UnterminatedBlob)
}

pub fn tokenize(input: &str) -> Result<Vec<TokenWrapper>, ParserError> {
    let mut cursor = Cursor { line: 1, column: 1 };

    let mut tokens: Vec<TokenWrapper> = vec![];

    let mut it = input.chars().peekable();
    while let Some(&c) = it.peek() {
        match c {
            '{' | '}' | '[' | ']' | ',' | '=' | ':' => {
                let token = match c {
                    '{' => Token::LeftCurly,
                    '}' => Token::RightCurly,
                    '[' => Token::LeftSquare,
                    ']' => Token::RightSquare,
                    ',' => Token::Comma,
                    '=' => Token::Equal,
                    ':' => Token::Colon,
                    _ => return Err(ParserError::UnexpectedToken("Internal error".into())),
                };
                it.next();
                tokens.push(TokenWrapper {
                    token,
                    text: c.to_string(),
                    line: cursor.line,
                    column: cursor.column,
                });
                cursor.column += 1;
            }
            '#' => {
                _ = it.next();
                let c = it.next().ok_or(ParserError::EarlyEnd)?;
                if c == '[' {
                    tokens.push(get_blob(&mut it, &mut cursor)?);
                } else {
                    return Err(ParserError::UnexpectedSymbol(format!(
                        "Expected<'['>  Actual<'{c}'>"
                    )));
                }
            }
            '<' => tokens.push(get_xml_comment(&mut it, &mut cursor)?),
            '/' => {
                it.next();
                let c = it.next().ok_or(ParserError::UnterminatedComment)?;
                match c {
                    '/' => tokens.push(get_single_line_comment(&mut it, &mut cursor)?),
                    '*' => tokens.push(get_multiline_comment(&mut it, &mut cursor)?),
                    _ => {
                        return Err(ParserError::UnexpectedSymbol(format!(
                            "Expected<'/' | '*'>  Actual<'{c}'>"
                        )));
                    }
                }
            }
            '"' => {
                it.next();
                tokens.push(get_string(&mut it, &mut cursor)?);
            }
            '0'..='9' | '+' | '-' => tokens.push(get_number(&mut it, &mut cursor)?),
            'a'..='z' | 'A'..='Z' => tokens.push(get_identifier(&mut it, &mut cursor)?),
            ' ' | '\t' | '\r' => {
                it.next();
                cursor.column += 1;
            }
            '\n' => {
                it.next();
                cursor.line += 1;
                cursor.column = 1;
            }
            _ => {
                return Err(ParserError::UnexpectedSymbol(format!("'{c}'")));
            }
        }
    }

    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comma() -> Result<(), ParserError> {
        let input = ",";
        let expected = [Token::Comma];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn all_punctuation() -> Result<(), ParserError> {
        let input = "[{]},=:";
        let expected = [
            Token::LeftSquare,
            Token::LeftCurly,
            Token::RightSquare,
            Token::RightCurly,
            Token::Comma,
            Token::Equal,
            Token::Colon,
        ];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn xml_comment() -> Result<(), ParserError> {
        let input = r#"<!-- This is a comment -->"#;
        let expected = [Token::Comment("This is a comment".to_string())];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn empty_xml_comment() -> Result<(), ParserError> {
        let input = r#"<!---->"#;
        let expected = [Token::Comment("".to_string())];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn single_line_comment() -> Result<(), ParserError> {
        let input = "foo // bar \n  baz";
        let expected = [
            Token::Identifier("foo".to_string()),
            Token::Comment("bar".to_string()),
            Token::Identifier("baz".to_string()),
        ];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn multiline_comment() -> Result<(), ParserError> {
        let input = "foo /* bar \n\n baz */  baz";
        let expected = [
            Token::Identifier("foo".to_string()),
            Token::Comment("bar \n\n baz".to_string()),
            Token::Identifier("baz".to_string()),
        ];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn trick_end_comment() -> Result<(), ParserError> {
        let input = r#"<!-- Test --->"#;
        let expected = [Token::Comment("Test -".to_string())];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn string() -> Result<(), ParserError> {
        let input = r#""Hello \" \r \n \t world""#;
        let expected = [Token::String("Hello \" \r \n \t world".to_string())];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn empty_string() -> Result<(), ParserError> {
        let input = r#""""#;
        let expected = [Token::String("".to_string())];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn multiline_string() -> Result<(), ParserError> {
        let input = r#"
{
"""
Hello " \"
\t world
"""
]
"#;
        let expected = [
            Token::LeftCurly,
            Token::String("Hello \" \\\"\n\\t world".to_string()),
            Token::RightSquare,
        ];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn identifier() -> Result<(), ParserError> {
        let input = "name";
        let expected = [Token::Identifier("name".to_string())];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn identifier_no_space() -> Result<(), ParserError> {
        let input = "name=2";
        let expected = [
            Token::Identifier("name".to_string()),
            Token::Equal,
            Token::Int(2),
        ];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn integer() -> Result<(), ParserError> {
        let input = "1234";
        let expected = [Token::Int(1234)];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn negative_integer() -> Result<(), ParserError> {
        let input = "-1234";
        let expected = [Token::Int(-1234)];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn float() -> Result<(), ParserError> {
        let input = "3.14159";
        let expected = [Token::Float(3.14159)];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn negative_float() -> Result<(), ParserError> {
        let input = "-3.14159";
        let expected = [Token::Float(-3.14159)];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }

    #[test]
    fn complex() -> Result<(), ParserError> {
        let input = r#"{ name=["1", 3.14159 , {}  ] }"#;
        let expected = [
            Token::LeftCurly,
            Token::Identifier("name".to_string()),
            Token::Equal,
            Token::LeftSquare,
            Token::String("1".to_string()),
            Token::Comma,
            Token::Float(3.14159),
            Token::Comma,
            Token::LeftCurly,
            Token::RightCurly,
            Token::RightSquare,
            Token::RightCurly,
        ];

        let actual = tokenize(input)?;

        assert_eq!(actual, expected);

        Ok(())
    }
}
