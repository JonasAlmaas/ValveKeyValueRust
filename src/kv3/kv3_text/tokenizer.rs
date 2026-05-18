use std::iter::Peekable;
use std::str::Chars;

use crate::ParserError;

#[derive(Debug, Clone)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)]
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
    /// `:`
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

#[derive(Debug, Clone)]
#[allow(unused)]
pub struct TokenSpan {
    pub token: Token,
    pub text: String,
    pub pos: Position,
}

impl PartialEq<Token> for TokenSpan {
    fn eq(&self, token: &Token) -> bool {
        &self.token == token
    }
}

fn parse_xml_comment(
    it: &mut Peekable<Chars>,
    pos: &mut Position,
) -> Result<TokenSpan, ParserError> {
    let mut text = String::new();

    let token_pos = Position {
        line: pos.line,
        column: pos.column,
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
    pos.column += 4;

    while let Some(ch) = it.next() {
        text.push(ch);

        if ch == '\n' {
            pos.line += 1;
            pos.column = 1;
        } else {
            pos.column += 1;
        }

        if text.ends_with("-->") {
            return Ok(TokenSpan {
                token: Token::Comment(text[4..text.len() - 3].trim().to_string()),
                text,
                pos: token_pos,
            });
        }
    }

    Err(ParserError::UnterminatedComment)
}

fn parse_single_line_comment(
    it: &mut Peekable<Chars>,
    pos: &mut Position,
) -> Result<TokenSpan, ParserError> {
    let token_pos = Position {
        line: pos.line,
        column: pos.column,
    };

    let mut text = String::from("//");
    pos.column += 2;

    while let Some(ch) = it.next() {
        match ch {
            '\n' => {
                pos.line += 1;
                pos.column = 1;
                break;
            }
            _ => {
                text.push(ch);
                pos.column += 1;
            }
        }
    }

    Ok(TokenSpan {
        token: Token::Comment(text[2..].trim().to_string()),
        text,
        pos: token_pos,
    })
}

fn parse_multiline_comment(
    it: &mut Peekable<Chars>,
    pos: &mut Position,
) -> Result<TokenSpan, ParserError> {
    let token_pos = Position {
        line: pos.line,
        column: pos.column,
    };

    let mut text = String::from("/*");
    pos.column += 2;

    while let Some(ch) = it.next() {
        if ch == '\n' {
            pos.line += 1;
            pos.column = 1;
        } else {
            pos.column += 1;
        }

        text.push(ch);

        if text.ends_with("*/") {
            return Ok(TokenSpan {
                token: Token::Comment(text[2..text.len() - 2].trim().to_string()),
                text,
                pos: token_pos,
            });
        }
    }
    Err(ParserError::UnterminatedComment)
}

fn get_multiline_string(
    it: &mut Peekable<Chars>,
    pos: &mut Position,
) -> Result<TokenSpan, ParserError> {
    let token_pos = Position {
        line: pos.line,
        column: pos.column,
    };

    if !matches!(it.next(), Some('\n')) {
        return Err(ParserError::UnexpectedSymbol(
            "Multiline string must start with \"\"\"\\n".to_string(),
        ));
    }

    let mut text = String::from("\"\"\"\n");

    pos.line += 1;
    pos.column = 1;

    while let Some(ch) = it.next() {
        text.push(ch);

        if ch == '\n' {
            pos.line += 1;
            pos.column = 1;
        } else {
            pos.column += 1;
        }

        if text.ends_with("\n\"\"\"") {
            return Ok(TokenSpan {
                token: Token::String(text[4..text.len() - 4].to_string()),
                text,
                pos: token_pos,
            });
        }
    }

    Err(ParserError::UnterminatedString)
}

fn parse_string(it: &mut Peekable<Chars>, pos: &mut Position) -> Result<TokenSpan, ParserError> {
    let token_pos = Position {
        line: pos.line,
        column: pos.column,
    };

    if matches!(it.peek(), Some('"')) {
        it.next();
        if matches!(it.peek(), Some('"')) {
            it.next();
            return get_multiline_string(it, pos);
        } else {
            pos.column += 2;
            return Ok(TokenSpan {
                token: Token::String("".into()),
                text: "\"\"".into(),
                pos: token_pos,
            });
        }
    }

    pos.column += 1;

    let mut text = String::from("\"");
    let mut result = String::new();

    while let Some(ch) = it.next() {
        pos.column += 1;
        text.push(ch);
        match ch {
            '"' => {
                return Ok(TokenSpan {
                    token: Token::String(result),
                    text,
                    pos: token_pos,
                });
            }
            '\\' => {
                let ch = it.next().ok_or(ParserError::UnterminatedString)?;
                pos.column += 1;
                match ch {
                    '"' | '\\' => result.push(ch),
                    'n' => result.push('\n'),
                    'r' => result.push('\r'),
                    't' => result.push('\t'),
                    //'u' => // TODO: Handle \uHHHH (unicode)
                    _ => return Err(ParserError::InvalidEscape),
                }
            }
            '\n' => return Err(ParserError::UnterminatedString),
            _ => {
                result.push(ch);
            }
        }
    }

    Err(ParserError::UnterminatedString)
}

fn parse_number(it: &mut Peekable<Chars>, pos: &mut Position) -> Result<TokenSpan, ParserError> {
    let token_pos = Position {
        line: pos.line,
        column: pos.column,
    };

    let mut text = String::new();
    let mut is_float = false;

    if let Some(&ch) = it.peek() {
        if matches!(ch, '0'..='9' | '+' | '-') {
            text.push(ch);
            it.next();
            pos.column += 1;
        }
    } else {
        unreachable!();
    }

    while let Some(&ch) = it.peek() {
        match ch {
            '0'..='9' | '.' => {
                if ch == '.' {
                    if is_float {
                        return Err(ParserError::UnexpectedSymbol(
                            "Float may only contain one '.'".into(),
                        ));
                    }

                    is_float = true;
                }
                text.push(ch);
                it.next();
                pos.column += 1;
            }
            _ => break,
        }
    }

    Ok(TokenSpan {
        token: if is_float {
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
        pos: token_pos,
    })
}

fn parse_identifier(
    it: &mut Peekable<Chars>,
    pos: &mut Position,
) -> Result<TokenSpan, ParserError> {
    let token_pos = Position {
        line: pos.line,
        column: pos.column,
    };

    let mut text = String::new();

    while let Some(&ch) = it.peek() {
        match ch {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '.' => {
                text.push(ch);
                it.next();
                pos.column += 1;
            }
            _ => break,
        }
    }

    Ok(TokenSpan {
        token: Token::Identifier(text.clone()),
        text,
        pos: token_pos,
    })
}

fn parse_blob(it: &mut Peekable<Chars>, pos: &mut Position) -> Result<TokenSpan, ParserError> {
    let token_pos = Position {
        line: pos.line,
        column: pos.column,
    };

    let mut text = String::from("#[");
    pos.column += 2;

    let mut data = Vec::new();

    while let Some(ch) = it.next() {
        text.push(ch);
        pos.column += 1;

        match ch {
            ']' => {
                return Ok(TokenSpan {
                    token: Token::Blob(data),
                    text,
                    pos: token_pos,
                });
            }
            '0'..='9' | 'a'..='f' | 'A'..='F' => {
                let mut hex_pair = String::with_capacity(2);
                hex_pair.push(ch);
                if let Some(ch) = it.next() {
                    if matches!(ch, '0'..='9' | 'a'..='f' | 'A'..='F') {
                        text.push(ch);
                        pos.column += 1;

                        hex_pair.push(ch);
                        data.push(
                            u8::from_str_radix(&hex_pair, 16)
                                .map_err(|_| ParserError::UnexpectedSymbol(hex_pair))?,
                        );
                    } else {
                        return Err(ParserError::UnexpectedSymbol(hex_pair));
                    }
                } else {
                    return Err(ParserError::UnterminatedBlob);
                }
            }
            ' ' | '\t' | '\r' => (),
            '\n' => {
                pos.line += 1;
                pos.column = 1;
            }
            _ => return Err(ParserError::UnexpectedSymbol(format!("{ch}"))),
        }
    }

    Err(ParserError::UnterminatedBlob)
}

pub fn tokenize(input: &str) -> Result<Vec<TokenSpan>, ParserError> {
    let mut pos = Position { line: 1, column: 1 };

    let mut tokens: Vec<TokenSpan> = vec![];

    let mut it = input.chars().peekable();
    while let Some(&ch) = it.peek() {
        match ch {
            '{' | '}' | '[' | ']' | ',' | '=' | ':' => {
                let token = match ch {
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
                tokens.push(TokenSpan {
                    token,
                    text: ch.to_string(),
                    pos: pos.clone(),
                });
                pos.column += 1;
            }
            '#' => {
                _ = it.next();
                let ch = it.next().ok_or(ParserError::EarlyEnd)?;
                if ch == '[' {
                    tokens.push(parse_blob(&mut it, &mut pos)?);
                } else {
                    return Err(ParserError::UnexpectedSymbol(format!(
                        "Expected<'['>  Actual<'{ch}'>"
                    )));
                }
            }
            '<' => tokens.push(parse_xml_comment(&mut it, &mut pos)?),
            '/' => {
                it.next();
                let ch = it.next().ok_or(ParserError::UnterminatedComment)?;
                match ch {
                    '/' => tokens.push(parse_single_line_comment(&mut it, &mut pos)?),
                    '*' => tokens.push(parse_multiline_comment(&mut it, &mut pos)?),
                    _ => {
                        return Err(ParserError::UnexpectedSymbol(format!(
                            "Expected<'/' | '*'>  Actual<'{ch}'>"
                        )));
                    }
                }
            }
            '"' => {
                it.next();
                tokens.push(parse_string(&mut it, &mut pos)?);
            }
            '0'..='9' | '+' | '-' => tokens.push(parse_number(&mut it, &mut pos)?),
            'a'..='z' | 'A'..='Z' | '_' | '.' => tokens.push(parse_identifier(&mut it, &mut pos)?),
            ' ' | '\t' | '\r' => {
                it.next();
                pos.column += 1;
            }
            '\n' => {
                it.next();
                pos.line += 1;
                pos.column = 1;
            }
            _ => {
                return Err(ParserError::UnexpectedSymbol(format!("'{ch}'")));
            }
        }
    }

    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- token tests --------------------------------------------------------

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

    // --- Position tests -------------------------------------------------------

    fn pos(tokens: &[TokenSpan], idx: usize) -> (usize, usize) {
        (tokens[idx].pos.line, tokens[idx].pos.column)
    }

    #[test]
    fn pos_basic_columns() -> Result<(), ParserError> {
        // Each single-char token advances column by one.
        let tokens = tokenize("{}")?;
        assert_eq!(pos(&tokens, 0), (1, 1));
        assert_eq!(pos(&tokens, 1), (1, 2));
        Ok(())
    }

    #[test]
    fn pos_newline_resets_column() -> Result<(), ParserError> {
        let tokens = tokenize("{\nfoo")?;
        assert_eq!(pos(&tokens, 0), (1, 1));
        assert_eq!(pos(&tokens, 1), (2, 1));
        Ok(())
    }

    #[test]
    fn pos_multiple_lines() -> Result<(), ParserError> {
        let tokens = tokenize("a\nb\nc")?;
        assert_eq!(pos(&tokens, 0), (1, 1));
        assert_eq!(pos(&tokens, 1), (2, 1));
        assert_eq!(pos(&tokens, 2), (3, 1));
        Ok(())
    }

    #[test]
    fn pos_after_identifier() -> Result<(), ParserError> {
        // "foo" = 3 chars -> pos col 4; space -> 5; "bar" at col 5.
        let tokens = tokenize("foo bar")?;
        assert_eq!(pos(&tokens, 1), (1, 5));
        Ok(())
    }

    #[test]
    fn pos_after_integer() -> Result<(), ParserError> {
        // "42" = 2 chars -> pos col 3; space -> 4; identifier at col 4.
        let tokens = tokenize("42 foo")?;
        assert_eq!(pos(&tokens, 1), (1, 4));
        Ok(())
    }

    #[test]
    fn pos_after_float() -> Result<(), ParserError> {
        // "3.14" = 4 chars -> pos col 5; space -> 6; identifier at col 6.
        let tokens = tokenize("3.14 foo")?;
        assert_eq!(pos(&tokens, 1), (1, 6));
        Ok(())
    }

    #[test]
    fn pos_after_string() -> Result<(), ParserError> {
        // `"hello"` = 7 chars -> pos col 8; space -> 9; identifier at col 9.
        let tokens = tokenize("\"hello\" foo")?;
        assert_eq!(pos(&tokens, 1), (1, 9));
        Ok(())
    }

    #[test]
    fn pos_after_empty_string() -> Result<(), ParserError> {
        // `""` = 2 chars -> pos col 3; space -> 4; identifier at col 4.
        let tokens = tokenize("\"\" foo")?;
        assert_eq!(pos(&tokens, 1), (1, 4));
        Ok(())
    }

    #[test]
    fn pos_after_multiline_string() -> Result<(), ParserError> {
        // `"""\nfoo\n"""` spans 3 lines; closing `"""` ends at col 4.
        // Space -> col 5; identifier at (3, 5).
        let tokens = tokenize("\"\"\"\nfoo\n\"\"\" bar")?;
        assert_eq!(pos(&tokens, 1), (3, 5));
        Ok(())
    }

    #[test]
    fn pos_after_single_line_comment() -> Result<(), ParserError> {
        // Comment consumes up to and including `\n`; next token is on line 2.
        let tokens = tokenize("// foo\nbar")?;
        assert_eq!(pos(&tokens, 1), (2, 1));
        Ok(())
    }

    #[test]
    fn pos_after_multiline_comment_same_line() -> Result<(), ParserError> {
        // `/* foo */` = 9 chars -> pos col 10; space -> 11; identifier at col 11.
        let tokens = tokenize("/* foo */ bar")?;
        assert_eq!(pos(&tokens, 1), (1, 11));
        Ok(())
    }

    #[test]
    fn pos_after_multiline_comment_spanning_lines() -> Result<(), ParserError> {
        // Comment ends mid-line 2; `\n` after `*/` puts next token on line 3.
        let tokens = tokenize("/* foo\nbar */\nbaz")?;
        assert_eq!(pos(&tokens, 1), (3, 1));
        Ok(())
    }

    #[test]
    fn pos_after_xml_comment() -> Result<(), ParserError> {
        // `<!-- foo -->` = 12 chars -> pos col 13; space -> 14; identifier at col 14.
        let tokens = tokenize("<!-- foo --> bar")?;
        assert_eq!(pos(&tokens, 1), (1, 14));
        Ok(())
    }

    #[test]
    fn pos_after_blob() -> Result<(), ParserError> {
        // `#[0A FF]` = 8 chars -> pos col 9; space -> 10; identifier at col 10.
        let tokens = tokenize("#[0A FF] foo")?;
        assert_eq!(pos(&tokens, 1), (1, 10));
        Ok(())
    }

    #[test]
    fn pos_blob_with_newline() -> Result<(), ParserError> {
        // Newlines inside a blob advance the line counter.
        // `#[\n0A\n]` ends at line 3 col 2; space -> col 3; identifier at (3, 3).
        let tokens = tokenize("#[\n0A\n] foo")?;
        assert_eq!(pos(&tokens, 1), (3, 3));
        Ok(())
    }
}
