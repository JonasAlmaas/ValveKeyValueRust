use std::io::{Cursor, Read};

use lz4;
use uuid::Uuid;

use crate::binary_reader::{read_u16_le, read_u32_le};
use crate::{Object, ParserError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompressionMethod {
    Uncompressed,
    Lz4,
    ZStandard,
}

impl TryFrom<u32> for CompressionMethod {
    type Error = ();

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Uncompressed),
            1 => Ok(Self::Lz4),
            2 => Ok(Self::ZStandard),
            _ => Err(()),
        }
    }
}

fn read_uuid(rdr: &mut impl Read) -> std::io::Result<Uuid> {
    let mut buf = [0u8; 16];
    rdr.read_exact(&mut buf)?;
    Ok(Uuid::from_bytes_le(buf))
}

pub fn parse(rdr: &mut impl Read) -> Result<Object, ParserError> {
    let _format = read_uuid(rdr)?;

    let compression_method = read_u32_le(rdr)?;
    let compression_method = CompressionMethod::try_from(compression_method)
        .map_err(|_| ParserError::UnknownCompressionMethod(compression_method))?;
    let compression_dict_id = read_u16_le(rdr)?;
    let compression_frame_size = read_u16_le(rdr)?;

    let _bytes_count = read_u32_le(rdr)?;
    let _ints_count = read_u32_le(rdr)?;
    let _doubles_count = read_u32_le(rdr)?;
    let _types_size = read_u32_le(rdr)?;
    let _object_count = read_u16_le(rdr)?;
    let _array_count = read_u16_le(rdr)?;

    let _uncompressed_total_size = read_u32_le(rdr)?;
    let _compressed_total_size = read_u32_le(rdr)?;
    let _block_count = read_u32_le(rdr)?;
    let _block_total_size = read_u32_le(rdr)?;
    let _short_count = read_u32_le(rdr)?;
    let _compressed_block_size = read_u32_le(rdr)? / 2;

    let buffer0_uncompressed_size = read_u32_le(rdr)?;
    let buffer0_compressed_size = read_u32_le(rdr)?;
    let buffer1_uncompressed_size = read_u32_le(rdr)?;
    let buffer1_compressed_size = read_u32_le(rdr)?;
    let _bytes_count2 = read_u32_le(rdr)?;
    let _short_count2 = read_u32_le(rdr)?;
    let _int_count2 = read_u32_le(rdr)?;
    let _double_count2 = read_u32_le(rdr)?;
    let _field_54 = read_u32_le(rdr)?;
    let _object_count_v5 = read_u32_le(rdr)?;
    let _field_5c = read_u32_le(rdr)?;
    let _field_60 = read_u32_le(rdr)?;

    let (buf0, buf1) = if compression_method == CompressionMethod::Uncompressed {
        let mut b0 = Vec::with_capacity(buffer0_uncompressed_size as usize);
        let mut b1 = Vec::with_capacity(buffer1_uncompressed_size as usize);
        std::io::copy(
            &mut rdr.by_ref().take(buffer0_uncompressed_size.into()),
            &mut b0,
        )?;
        std::io::copy(
            &mut rdr.by_ref().take(buffer1_uncompressed_size.into()),
            &mut b1,
        )?;
        (b0, b1)
    } else {
        let mut b0 = Vec::with_capacity(buffer0_compressed_size as usize);
        let mut b1 = Vec::with_capacity(buffer1_compressed_size as usize);
        std::io::copy(
            &mut rdr.by_ref().take(buffer0_compressed_size.into()),
            &mut b0,
        )?;
        std::io::copy(
            &mut rdr.by_ref().take(buffer1_compressed_size.into()),
            &mut b1,
        )?;
        (b0, b1)
    };

    match compression_method {
        CompressionMethod::Uncompressed => {
            if compression_dict_id != 0 {
                todo!();
            }
            if compression_frame_size != 16384 {
                todo!();
            }
            todo!()
        }
        CompressionMethod::Lz4 => {
            if compression_dict_id != 0 {
                todo!();
            }
            if compression_frame_size != 16384 {
                todo!();
            }
            let mut _decoder = lz4::Decoder::new(Cursor::new(buf0))?;
            let mut _decoder = lz4::Decoder::new(Cursor::new(buf1))?;
        }
        CompressionMethod::ZStandard => todo!(),
    }

    Ok(Object::Null)
}
