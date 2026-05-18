// https://s2v.app/ValveResourceFormat/guides/read-resource.html

use std::io::Read;

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Io error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Invalid header version 0x{0:02X}")]
    InvalidHeaderVersion(u16),
    #[error("Invalid offset")]
    InvalidOffset,
    #[error("Out of order blocks")]
    OutOfOrderBlocks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum BlockType {
    /// Resource External Reference List. Contains a list of external resource references.
    RERL = u32::from_le_bytes(*b"RERL"),
    /// Resource Edit Info. Contains dependency and compilation metadata for the resource.
    REDI = u32::from_le_bytes(*b"REDI"),
    /// Resource Edit Info 2. An updated version of REDI stored in KV3 format.
    RED2 = u32::from_le_bytes(*b"RED2"),
    /// Resource Introspection Manifest. Contains structure and enum definitions for the resource data.
    NTRO = u32::from_le_bytes(*b"NTRO"),
    /// Resource Data. The main data block containing the resource's primary content.
    DATA = u32::from_le_bytes(*b"DATA"),
    /// Vertex and Index Buffer Information Block. Contains mesh vertex and index buffer data.
    VBIB = u32::from_le_bytes(*b"VBIB"),
    /// Voxel Visibility. Contains voxel-based visibility data.
    VXVS = u32::from_le_bytes(*b"VXVS"),
    /// Particle Snapshot. Contains snapshot data for particle systems.
    SNAP = u32::from_le_bytes(*b"SNAP"),
    /// Control Data. Contains configuration and control data in KV3 format for sounds, models, and other resources.
    CTRL = u32::from_le_bytes(*b"CTRL"),
    /// Mesh Data. Contains mesh geometry data including hitbox sets and material groups.
    MDAT = u32::from_le_bytes(*b"MDAT"),
    /// Morph Data. Contains morph target (flex/blend shape) data for meshes.
    MRPH = u32::from_le_bytes(*b"MRPH"),
    /// Mesh Buffer. An alternative mesh vertex and index buffer format.
    MBUF = u32::from_le_bytes(*b"MBUF"),
    /// Animation Data. Contains skeletal animation data.
    ANIM = u32::from_le_bytes(*b"ANIM"),
    /// Animation Sequence. Contains animation sequence group data.
    ASEQ = u32::from_le_bytes(*b"ASEQ"),
    /// Animation Group. Contains animation group resource data.
    AGRP = u32::from_le_bytes(*b"AGRP"),
    /// Physics Aggregate Data. Contains physics collision meshes and constraint data.
    PHYS = u32::from_le_bytes(*b"PHYS"),
    /// Input Signature. Contains shader input layout and signature data for materials.
    INSG = u32::from_le_bytes(*b"INSG"),
    /// Source Map. Contains source mapping data for Panorama CSS files.
    SrMa = u32::from_le_bytes(*b"SrMa"),
    /// Layout Content. Contains parsed VXML AST data for Panorama layouts.
    LaCo = u32::from_le_bytes(*b"LaCo"),
    /// Statistics. Contains compiled JavaScript metadata (e.g., public methods) for Panorama scripts.
    STAT = u32::from_le_bytes(*b"STAT"),
    /// SPIR-V Shader. Contains compiled SPIR-V shader bytecode for S&amp;box.
    SPRV = u32::from_le_bytes(*b"SPRV"),
    /// File/Line/Column Information. Contains source location data (file, line, column) for compiled vdata files.
    FLCI = u32::from_le_bytes(*b"FLCI"),
    /// Distance Field. Contains distance field data in KV3 format.
    DSTF = u32::from_le_bytes(*b"DSTF"),
    /// Tools Buffer. Contains vertex buffer data for unused attributes (tools only).
    TBUF = u32::from_le_bytes(*b"TBUF"),
    /// Mesh Vertex Buffer. Contains vertex buffer data for meshes.
    MVTX = u32::from_le_bytes(*b"MVTX"),
    /// Mesh Index Buffer. Contains index buffer data for meshes.
    MIDX = u32::from_le_bytes(*b"MIDX"),
    /// Mesh Adjacency Buffer.
    MADJ = u32::from_le_bytes(*b"MADJ"),
}

#[derive(Debug, Clone)]
struct ResourceFileHeader {
    /// Total size of the resource data in bytes
    file_size: u32,
    /// Header format version (currently always 12)
    header_version: u16,
    /// Resource type-specific version number
    version: u16,
    /// Offset to block index table (typically 8)
    block_offset: u32,
    /// Number of blocks in this resource
    block_count: u32,
}

#[derive(Debug, Clone)]
struct BlockIndexTableRecord {
    block_type: u32,
    /// Relative offset to the current file position when reading this field
    offset: u32,
    size: u32,

    /// Calculated absolute position
    pos: u32,
}

#[derive(Debug, Clone)]
struct BlockIndexTable {
    records: Vec<BlockIndexTableRecord>,
}

#[derive(Debug, Clone)]
pub struct ResourceBlock {
    pub block_type: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ResourceFile {
    pub blocks: Vec<ResourceBlock>,
}

fn read_header(rdr: &mut impl Read) -> Result<ResourceFileHeader, Error> {
    let file_size: u32;
    let header_version: u16;
    let version: u16;
    let block_offset: u32;
    let block_count: u32;

    let mut arr2 = [0u8; 2];
    let mut arr4 = [0u8; 4];

    rdr.read_exact(&mut arr4)?; // File size
    file_size = u32::from_le_bytes(arr4);

    rdr.read_exact(&mut arr2)?; // Header version (currently always 12)
    header_version = u16::from_le_bytes(arr2);
    if header_version != 12 {
        return Err(Error::InvalidHeaderVersion(header_version));
    }

    rdr.read_exact(&mut arr2)?; // Version
    version = u16::from_le_bytes(arr2);

    rdr.read_exact(&mut arr4)?; // Block offset
    block_offset = u32::from_le_bytes(arr4);
    if block_offset < 8 {
        return Err(Error::InvalidOffset);
    }

    rdr.read_exact(&mut arr4)?; // Block count
    block_count = u32::from_le_bytes(arr4);

    Ok(ResourceFileHeader {
        file_size,
        header_version,
        version,
        block_offset,
        block_count,
    })
}

fn read_block_index_table_record(
    rdr: &mut impl Read,
    pos: &mut u32,
) -> Result<BlockIndexTableRecord, Error> {
    let block_type: u32;
    let offset: u32;
    let size: u32;

    let mut arr4 = [0u8; 4];

    rdr.read_exact(&mut arr4)?; // Block type
    block_type = u32::from_le_bytes(arr4);

    rdr.read_exact(&mut arr4)?; // Offset
    offset = u32::from_le_bytes(arr4);

    rdr.read_exact(&mut arr4)?; // Size
    size = u32::from_le_bytes(arr4);

    *pos += 12;

    Ok(BlockIndexTableRecord {
        block_type,
        offset,
        size,

        pos: *pos + offset - 8,
    })
}

fn read_block_index_table(
    rdr: &mut impl Read,
    header: &ResourceFileHeader,
    pos: &mut u32,
) -> Result<BlockIndexTable, Error> {
    let mut records = Vec::with_capacity(header.block_count as usize);

    for _ in 0..header.block_count {
        let rec = read_block_index_table_record(rdr, pos)?;
        if rec.size > 0 {
            records.push(rec);
        }
    }

    Ok(BlockIndexTable { records })
}

pub fn read(rdr: &mut impl Read) -> Result<ResourceFile, Error> {
    let mut pos = 0;

    let header = read_header(rdr)?;
    pos += 0x10;

    pos += header.block_offset - 8;
    for _ in 0..(header.block_offset - 8) {
        rdr.read_exact(&mut [0u8; 1])?;
    }

    let index_table = read_block_index_table(rdr, &header, &mut pos)?;

    let mut blocks = Vec::with_capacity(index_table.records.len());

    for record in index_table.records {
        if pos > record.pos {
            return Err(Error::OutOfOrderBlocks);
        }

        while pos != record.pos {
            rdr.read_exact(&mut [0u8; 1])?;
            pos += 1;
        }

        let mut data = vec![0u8; record.size as usize];
        rdr.read_exact(&mut data)?;

        blocks.push(ResourceBlock {
            block_type: record.block_type,
            data,
        });

        pos += record.size;
    }

    Ok(ResourceFile { blocks })
}
