use crate::util::*;
use crate::{ImageError, ImageResult, ImageSize};

use std::io::{BufRead, Seek};

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 4)?;
    let img_count = read_u16(reader, &Endian::Little)?;

    // Keep only the largest entry
    let mut largest: Option<ImageSize> = None;

    for _ in 0..img_count {
        if let Ok(size) = cur_image_size(reader) {
            largest = largest.max(Some(size));
        } else {
            // if we don't have all the bytes of the headers, just
            // return the largest one found so far
            break;
        }
        // each directory entry is 16 bytes, skip the last 14
        skip(reader, 14)?;
    }
    largest.ok_or(ImageError::CorruptedImage)
}

/// CUR files share the ICO layout, but use type 2 and store a hotspot where
/// ICO stores planes and bit count.
///
/// An uncompressed truecolor TGA also starts with `00 00 02 00`, so also
/// require at least one image and a zero reserved byte in the first entry.
/// TGA stores its colormap start there, which is zero without a colormap.
pub fn matches(header: &[u8]) -> bool {
    header.len() >= 10
        && header.starts_with(&[0, 0, 2, 0])
        && (header[4] != 0 || header[5] != 0)
        && header[9] == 0
}

/// Reads two bytes to determine an individual image's size within a CUR
fn cur_image_size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    // CUR dimensions are 1-256 pixels, with a byte value of 0 representing 256
    Ok(ImageSize {
        width: read_u8(reader)?.wrapping_sub(1) as usize + 1,
        height: read_u8(reader)?.wrapping_sub(1) as usize + 1,
    })
}
