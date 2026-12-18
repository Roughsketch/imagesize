use crate::util::*;
use crate::{ImageResult, ImageSize};

use std::io::{BufRead, Seek};

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    // The chunk tag follows the 12 byte RIFF header
    seek_to(reader, 12)?;
    let mut buffer = [0; 4];
    reader.read_exact(&mut buffer)?;

    match &buffer {
        b"VP8 " => webp_vp8_size(reader),
        b"VP8L" => webp_vp8l_size(reader),
        b"VP8X" => webp_vp8x_size(reader),
        _ => Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid VP8 Tag").into()),
    }
}

pub fn matches(header: &[u8]) -> bool {
    header.len() >= 12 && &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP"
}

fn webp_vp8x_size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 0x18)?;

    Ok(ImageSize {
        width: read_u24(reader, &Endian::Little)? as usize + 1,
        height: read_u24(reader, &Endian::Little)? as usize + 1,
    })
}

fn webp_vp8l_size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 0x14)?;
    let mut sig = [0; 1];
    reader.read_exact(&mut sig)?;
    if sig[0] != 0x2F {
        return Err(crate::ImageError::CorruptedImage);
    }

    let dims = read_u32(reader, &Endian::Little)?;

    Ok(ImageSize {
        width: (dims & 0x3FFF) as usize + 1,
        height: ((dims >> 14) & 0x3FFF) as usize + 1,
    })
}

fn webp_vp8_size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 0x17)?;
    let mut start_code = [0; 3];
    reader.read_exact(&mut start_code)?;
    if start_code != [0x9D, 0x01, 0x2A] {
        return Err(crate::ImageError::CorruptedImage);
    }

    // Per RFC 6386 §9.1, width and height are 14-bit values in the lower 14 bits;
    // the upper 2 bits hold horizontal/vertical scale factors.
    let width = (read_u16(reader, &Endian::Little)? & 0x3FFF) as usize;
    let height = (read_u16(reader, &Endian::Little)? & 0x3FFF) as usize;

    Ok(ImageSize { width, height })
}
