use crate::util::*;
use crate::{ImageError, ImageResult, ImageSize};

use std::io::{BufRead, Seek};

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    // The first chunk follows the 8 byte signature
    seek_to(reader, 8)?;
    let (mut length, mut kind) = read_chunk_header(reader)?;

    // Apple's iOS-optimised PNGs put a CgBI chunk before IHDR
    if &kind == b"CgBI" {
        // Skip its data and the 4 byte CRC
        skip(reader, u64::from(length) + 4)?;
        (length, kind) = read_chunk_header(reader)?;
    }

    // IHDR must come first and starts with the width and height
    if &kind != b"IHDR" || length < 8 {
        return Err(ImageError::CorruptedImage);
    }

    Ok(ImageSize {
        width: read_u32(reader, &Endian::Big)? as usize,
        height: read_u32(reader, &Endian::Big)? as usize,
    })
}

/// Reads a chunk's length and type
fn read_chunk_header<R: BufRead + Seek>(reader: &mut R) -> ImageResult<(u32, [u8; 4])> {
    let length = read_u32(reader, &Endian::Big)?;
    let mut kind = [0; 4];
    reader.read_exact(&mut kind)?;
    Ok((length, kind))
}

pub fn matches(header: &[u8]) -> bool {
    header.starts_with(b"\x89PNG")
}
