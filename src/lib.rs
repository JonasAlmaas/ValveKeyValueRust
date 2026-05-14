pub mod kv3;

use std::io::Write;

use indexmap::IndexMap;

use crate::kv3::{Kv3Id, KvHeader};

#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    Null,
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Map(IndexMap<String, MapEntry>),
    Array(Vec<Object>),
    Bin(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapEntry {
    pub value: Object,
    pub flag: Option<String>,
}

impl MapEntry {
    pub fn new(obj: Object) -> MapEntry {
        MapEntry {
            value: obj,
            flag: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Format {
    Kv3Text,
}

#[derive(thiserror::Error, Debug)]
pub enum ParserError {
    // Tokenizer
    #[error("Early end")]
    EarlyEnd,
    #[error("Unexpected symbol: {0}")]
    UnexpectedSymbol(String),
    #[error("Unterminated comment")]
    UnterminatedComment,
    #[error("Unterminated string")]
    UnterminatedString,
    #[error("Invalid escape")]
    InvalidEscape,

    // Parser
    #[error("Unexpected token: {0}")]
    UnexpectedToken(String),
    #[error("Unterminated map")]
    UnterminatedMap,
    #[error("Unterminated array")]
    UnterminatedArray,
    #[error("Duplicate key in map \"{0}\"")]
    DuplicateKey(String),
}

pub fn parse(input: &str, format: Option<Format>) -> Result<Object, ParserError> {
    let format = match format {
        Some(fmt) => fmt,
        None => todo!("Automatic format detection is not supported yet"),
    };

    match format {
        Format::Kv3Text => kv3::kv3_text::parser::parse(input),
    }
}

impl Object {
    pub fn serialize(
        &self,
        out: &mut impl Write,
        serilization_format: Format,
        header: Option<&KvHeader>,
    ) -> Result<(), std::io::Error> {
        match serilization_format {
            Format::Kv3Text => {
                /*if !matches!(self, KvObject::Map(_)) {
                }*/

                let (encoding, format) = if let Some(header) = header {
                    (&header.encoding, &header.format)
                } else {
                    (
                        &Kv3Id {
                            name: "text".to_string(),
                            id: kv3::ENC_EXT,
                        },
                        &Kv3Id {
                            name: "generic".to_string(),
                            id: kv3::FMT_GENERIC,
                        },
                    )
                };

                out.write_fmt(format_args!(
                    "<!-- kv3 encoding:{encoding} format:{format} -->"
                ))?;
                out.write_all(kv3::kv3_text::NEW_LINE)?;
                kv3::kv3_text::serializer::serialize_object(out, self, 0)?;
                out.write_all(kv3::kv3_text::NEW_LINE)?;

                Ok(())
            }
        }
    }
}
