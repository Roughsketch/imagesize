use crate::util::*;
use crate::{ImageResult, ImageSize};

use std::io::{BufRead, Seek};

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 0x10)?;

    Ok(ImageSize {
        width: read_u32(reader, &Endian::Big)? as usize,
        height: read_u32(reader, &Endian::Big)? as usize,
    })
}

pub fn matches(header: &[u8]) -> bool {
    header.starts_with(b"\x89PNG")
}
