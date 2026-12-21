use crate::util::*;
use crate::{ImageError, ImageResult, ImageSize};

use std::io::{BufRead, Seek};

// JPEG 2000 Part 1 (T.800) defines the codestream and the JP2 file format.
// JPX (Part 2, T.801) and JPH (Part 15, T.814) files use the same boxes.
// https://www.itu.int/rec/T-REC-T.800

/// The JPEG 2000 Signature box, which is always the first 12 bytes (T.800 I.5.1).
const SIGNATURE: &[u8] = b"\x00\x00\x00\x0CjP  \x0D\x0A\x87\x0A";

/// SOC followed by SIZ, which must come first in a codestream (T.800 A.5.1).
const CODESTREAM: &[u8] = b"\xFF\x4F\xFF\x51";

/// How many bytes of compatible brands to read from `ftyp` (64 brands)
const MAX_BRAND_BYTES: usize = 256;

/// How many top level boxes to read before giving up on finding a header
const MAX_BOXES: usize = 1024;

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    let mut header = [0; 4];
    peek_at(reader, 0, &mut header)?;
    if header == CODESTREAM {
        return codestream_size(reader, 0);
    }

    // The JP2 Header box holds an Image Header box with the size. It must come
    // before the codestream, but JPX makes it optional, so fall back to the
    // first codestream if there isn't a usable one.
    let mut offset = SIGNATURE.len() as u64;
    for _ in 0..MAX_BOXES {
        let Some(jp2_box) = read_box(reader, offset, None)? else {
            break;
        };

        match &jp2_box.box_type {
            b"jp2h" => {
                if let Some(size) = image_header_size(reader, &jp2_box)? {
                    return Ok(size);
                }
            }
            b"jp2c" => return codestream_size(reader, jp2_box.data_start),
            _ => {}
        }

        match jp2_box.end {
            Some(end) => offset = end,
            None => break,
        }
    }

    Err(ImageError::CorruptedImage)
}

pub fn matches<R: BufRead + Seek>(header: &[u8], reader: &mut R) -> bool {
    if header.starts_with(CODESTREAM) {
        return true;
    }

    if !header.starts_with(SIGNATURE) {
        return false;
    }

    // Motion JPEG 2000 (mjp2) and other formats also start with the signature,
    // so check for a brand whose files have a JP2 Header box. The File Type
    // box must come next: length, type, brand, minor version, compatibility list.
    let mut ftyp = [0; 12];
    if peek_at(reader, SIGNATURE.len() as u64, &mut ftyp).is_err() || &ftyp[4..8] != b"ftyp" {
        return false;
    }

    if is_jp2_brand(&ftyp[8..12]) {
        return true;
    }

    let ftyp_size = u32::from_be_bytes([ftyp[0], ftyp[1], ftyp[2], ftyp[3]]) as usize;
    let brands_len = ftyp_size.saturating_sub(16).min(MAX_BRAND_BYTES) / 4 * 4;
    let mut brands = [0; MAX_BRAND_BYTES];
    if peek_at(
        reader,
        SIGNATURE.len() as u64 + 16,
        &mut brands[..brands_len],
    )
    .is_err()
    {
        return false;
    }

    (0..brands_len)
        .step_by(4)
        .any(|i| is_jp2_brand(&brands[i..i + 4]))
}

/// JP2, JPX, and JPH files, which are all readable as JP2 (T.800 I.5.2, T.814 D).
fn is_jp2_brand(brand: &[u8]) -> bool {
    matches!(brand, b"jp2 " | b"jpx " | b"jph ")
}

struct Jp2Box {
    box_type: [u8; 4],
    data_start: u64,
    /// The end of the box, or `None` if it runs to the end of the file.
    end: Option<u64>,
}

/// Reads the box header at `offset`, or `None` at the end of the data or of
/// the superbox ending at `parent_end` (T.800 I.4).
fn read_box<R: BufRead + Seek>(
    reader: &mut R,
    offset: u64,
    parent_end: Option<u64>,
) -> ImageResult<Option<Jp2Box>> {
    if parent_end.is_some_and(|end| offset.saturating_add(8) > end) {
        return Ok(None);
    }

    let mut header = [0; 8];
    if peek_at(reader, offset, &mut header).is_err() {
        return Ok(None);
    }

    let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
    let box_type = [header[4], header[5], header[6], header[7]];

    // A length of 1 means XLBox holds it, and 0 means the box runs to the end.
    let (length, header_length) = match length {
        0 => (None, 8),
        1 => {
            let mut extended = [0; 8];
            peek_at(reader, offset + 8, &mut extended)?;
            (Some(u64::from_be_bytes(extended)), 16)
        }
        length => (Some(u64::from(length)), 8),
    };

    if length.is_some_and(|length| length < header_length) {
        return Err(ImageError::CorruptedImage);
    }

    let end = length.map(|length| offset.saturating_add(length));
    Ok(Some(Jp2Box {
        box_type,
        data_start: offset + header_length,
        end: end.or(parent_end),
    }))
}

/// Reads the Image Header box, which must be the first box in the JP2 Header
/// box (T.800 I.5.3.1). Returns `None` if it is missing or has a zero size.
fn image_header_size<R: BufRead + Seek>(
    reader: &mut R,
    jp2h: &Jp2Box,
) -> ImageResult<Option<ImageSize>> {
    let Some(ihdr) = read_box(reader, jp2h.data_start, jp2h.end)? else {
        return Ok(None);
    };
    if &ihdr.box_type != b"ihdr" {
        return Ok(None);
    }

    // HEIGHT, then WIDTH, each 4 bytes.
    let mut dimensions = [0; 8];
    if peek_at(reader, ihdr.data_start, &mut dimensions).is_err() {
        return Ok(None);
    }
    let height = u32::from_be_bytes([dimensions[0], dimensions[1], dimensions[2], dimensions[3]]);
    let width = u32::from_be_bytes([dimensions[4], dimensions[5], dimensions[6], dimensions[7]]);

    if height == 0 || width == 0 {
        return Ok(None);
    }
    image_size(width, height).map(Some)
}

/// Reads the image area from the SIZ marker segment at the start of the
/// codestream at `offset` (T.800 A.5.1).
fn codestream_size<R: BufRead + Seek>(reader: &mut R, offset: u64) -> ImageResult<ImageSize> {
    // SOC, SIZ, Lsiz, Rsiz, Xsiz, Ysiz, XOsiz, YOsiz.
    let mut siz = [0; 24];
    peek_at(reader, offset, &mut siz)?;
    if !siz.starts_with(CODESTREAM) {
        return Err(ImageError::CorruptedImage);
    }

    let read = |at: usize| u32::from_be_bytes([siz[at], siz[at + 1], siz[at + 2], siz[at + 3]]);

    // The image area runs from the offset to the size of the reference grid.
    let width = read(8).checked_sub(read(16));
    let height = read(12).checked_sub(read(20));
    match (width, height) {
        (Some(width), Some(height)) if width != 0 && height != 0 => image_size(width, height),
        _ => Err(ImageError::CorruptedImage),
    }
}

fn image_size(width: u32, height: u32) -> ImageResult<ImageSize> {
    Ok(ImageSize {
        width: usize::try_from(width).map_err(|_| ImageError::CorruptedImage)?,
        height: usize::try_from(height).map_err(|_| ImageError::CorruptedImage)?,
    })
}
