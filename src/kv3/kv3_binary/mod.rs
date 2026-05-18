mod v5;

use std::io::Read;

use crate::binary_reader::read_u32_le;

use crate::{Object, ParserError};

const MAGIC_KV3_LEGACY: u32 = u32::from_be_bytes(*b"VKV\x03");
const MAGIC_KV3_01: u32 = u32::from_be_bytes(*b"KV3\x01");
const MAGIC_KV3_02: u32 = u32::from_be_bytes(*b"KV3\x02");
const MAGIC_KV3_03: u32 = u32::from_be_bytes(*b"KV3\x03");
const MAGIC_KV3_04: u32 = u32::from_be_bytes(*b"KV3\x04");
const MAGIC_KV3_05: u32 = u32::from_be_bytes(*b"KV3\x05");

#[derive(Debug, Clone, Copy)]
enum Kv3BinaryVersion {
    Legacy,
    V01,
    V02,
    V03,
    V04,
    V05,
}

const fn version_from_magic(magic: u32) -> Option<Kv3BinaryVersion> {
    match magic {
        MAGIC_KV3_LEGACY => Some(Kv3BinaryVersion::Legacy),
        MAGIC_KV3_01 => Some(Kv3BinaryVersion::V01),
        MAGIC_KV3_02 => Some(Kv3BinaryVersion::V02),
        MAGIC_KV3_03 => Some(Kv3BinaryVersion::V03),
        MAGIC_KV3_04 => Some(Kv3BinaryVersion::V04),
        MAGIC_KV3_05 => Some(Kv3BinaryVersion::V05),
        _ => None,
    }
}

pub fn parse(rdr: &mut impl Read) -> Result<Object, ParserError> {
    let magic = read_u32_le(rdr)?;
    let version = version_from_magic(magic).ok_or(ParserError::UnknownMagic(magic))?;
    match version {
        Kv3BinaryVersion::Legacy => todo!(),
        Kv3BinaryVersion::V01 => todo!(),
        Kv3BinaryVersion::V02 => todo!(),
        Kv3BinaryVersion::V03 => todo!(),
        Kv3BinaryVersion::V04 => todo!(),
        Kv3BinaryVersion::V05 => v5::parse(rdr),
    }
}
