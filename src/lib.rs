pub mod binary_reader;
pub mod kv3;
pub mod resource_file;

use std::io::{Read, Write};

use indexmap::IndexMap;

use crate::kv3::Kv3Id;

#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    Null,
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Map(IndexMap<String, MapEntry>),
    Array(Vec<Self>),
    Blob(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapEntry {
    pub value: Object,
    pub flag: Option<String>,
}

impl From<Object> for MapEntry {
    fn from(value: Object) -> Self {
        Self { value, flag: None }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Format {
    Kv3Text,
    Kv3Binary,
}

#[derive(thiserror::Error, Debug)]
pub enum ParserError {
    #[error("Not implemented. {0}")]
    NotImplemented(String),

    #[error("Io error: {0}")]
    IoError(#[from] std::io::Error),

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
    #[error("Unexpected value: {0}")]
    UnexpectedValue(String),
    #[error("Unterminated map")]
    UnterminatedMap,
    #[error("Unterminated array")]
    UnterminatedArray,
    #[error("Unterminated blob")]
    UnterminatedBlob,
    #[error("Duplicate key in map \"{0}\"")]
    DuplicateKey(String),

    // Binary
    #[error("Unknown magic\"{0:08X}\"")]
    UnknownMagic(u32),
    #[error("Unknown compression method\"{0:08X}\"")]
    UnknownCompressionMethod(u32),
}

impl Object {
    pub fn parse(rdr: &mut impl Read, format: Option<Format>) -> Result<Self, ParserError> {
        let format = match format {
            Some(fmt) => fmt,
            None => {
                return Err(ParserError::NotImplemented(
                    "Automatic format detection is not supported yet".into(),
                ));
            }
        };

        match format {
            Format::Kv3Text => {
                let mut str = String::new();
                rdr.read_to_string(&mut str)?;
                kv3::kv3_text::parser::parse(&str)
            }
            Format::Kv3Binary => kv3::kv3_binary::parse(rdr),
        }
    }

    pub fn serialize(
        &self,
        out: &mut impl Write,
        serialization_format: Format,
    ) -> Result<(), std::io::Error> {
        match serialization_format {
            Format::Kv3Text => {
                /*if !matches!(self, KvObject::Map(_)) {
                }*/

                let encoding = Kv3Id {
                    name: "text".to_string(),
                    id: kv3::ENC_EXT,
                };
                let format = Kv3Id {
                    name: "generic".to_string(),
                    id: kv3::FMT_GENERIC,
                };

                out.write_fmt(format_args!(
                    "<!-- kv3 encoding:{encoding} format:{format} -->"
                ))?;
                out.write_all(kv3::kv3_text::NEW_LINE)?;
                kv3::kv3_text::serializer::serialize_object(out, self, 0)?;
                out.write_all(kv3::kv3_text::NEW_LINE)?;

                Ok(())
            }
            Format::Kv3Binary => todo!(),
        }
    }
}

#[macro_export]
macro_rules! map {
    () => (
        $crate::Object::Map(indexmap::IndexMap::new())
    );
    {$($k:expr => $v:expr),* $(,)?} => {
        $crate::Object::Map(indexmap::indexmap! {
            $($k.to_string() => $crate::MapEntry::from($crate::Object::from($v))),*
        })
    };
}

macro_rules! impl_from_for_object {
    ($variant:ident, $($t:ty),+) => {
        $(impl From<$t> for Object {
            fn from(v: $t) -> Self { Object::$variant(v.into()) }
        })+
    };
}

impl_from_for_object!(Bool, bool);
impl_from_for_object!(Int, i8, i16, i32, i64, u8, u16, u32);
impl_from_for_object!(Float, f32, f64);
impl_from_for_object!(String, String, &str);
impl_from_for_object!(Array, Vec<Object>);

macro_rules! impl_from_for_map_entry {
    ($($t:ty),+) => {
        $(impl From<$t> for MapEntry {
            fn from(v: $t) -> Self {
                MapEntry {
                    value: v.into(),
                    flag: None,
                }
            }
        })+
    };
}

impl_from_for_map_entry!(bool, i8, i16, i32, i64, u8, u16, u32, f32, f64, String);

macro_rules! impl_from_vec_for_object {
    ($($t:ty),+) => {
        $(impl From<Vec<$t>> for Object {
            fn from(v: Vec<$t>) -> Self {
                Object::Array(v.into_iter().map(|r| r.into()).collect())
            }
        })+
    };
}

impl_from_vec_for_object!(bool, i8, i16, i32, i64, u8, u16, u32, f32, f64, String);
