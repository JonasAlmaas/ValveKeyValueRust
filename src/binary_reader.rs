use std::io::Read;

/*pub(crate) fn read_u8(rdr: &mut impl Read) -> std::io::Result<u8> {
    let mut buf = [0u8; 1];
    rdr.read_exact(&mut buf)?;
    Ok(buf[0])
}*/

pub(crate) fn read_u16_le(rdr: &mut impl Read) -> std::io::Result<u16> {
    let mut buf = [0u8; 2];
    rdr.read_exact(&mut buf)?;
    Ok(u16::from_le_bytes(buf))
}

pub(crate) fn read_u32_le(rdr: &mut impl Read) -> std::io::Result<u32> {
    let mut buf = [0u8; 4];
    rdr.read_exact(&mut buf)?;
    Ok(u32::from_le_bytes(buf))
}
