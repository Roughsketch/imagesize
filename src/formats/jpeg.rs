use crate::util::*;
use crate::{ImageError, ImageResult, ImageSize};

use std::io::{BufRead, Seek};

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    // SPIFF files (T.84 Annex F) can hold image data other than JPEG, which has
    // no frame header, so use the SPIFF header's size for those. For JPEG and
    // JPEG-LS data the frame is used, and SPIFF only fills a height that the
    // frame leaves for after the first scan.
    let spiff_height = match spiff(reader)? {
        Some(Spiff::Image(size)) => return Ok(size),
        Some(Spiff::Jpeg { height }) => Some(FrameSize(height, 0)),
        None => None,
    };

    // Go to the first marker after SOI (FF D8).
    seek_to(reader, 2)?;

    // JPEG-LS frame with a zero dimension, waiting for an oversize LSE segment.
    let mut ls_frame: Option<FrameSize> = None;
    // Dimensions from a JPEG-LS oversize LSE segment, which may come before
    // or after the frame (T.87 C.2.2).
    let mut oversize: Option<FrameSize> = None;

    loop {
        if read_u8(reader)? != 0xFF {
            return Err(ImageError::CorruptedImage);
        }

        // T.81 B.1.1.2 allows FF fill bytes before any marker.
        // https://www.w3.org/Graphics/JPEG/itu-t81.pdf
        let mut marker = read_u8(reader)?;

        // I am not sure the average fill byte run length, so make a
        // guess that 8192 bytes is far too many for a normal file.
        const MAX_FILL: usize = 8192;
        let mut fills = 0;

        while marker == 0xFF {
            fills += 1;
            if fills > MAX_FILL {
                return Err(ImageError::CorruptedImage);
            }

            marker = read_u8(reader)?;
        }

        // The first scan has started, so a JPEG-LS frame is as defined as
        // it will be before scan data.
        if let (0xDA, Some(frame)) = (marker, ls_frame) {
            // X must be defined before the first SOS (T.87 C.2.2).
            let frame = frame.or(oversize);
            if frame.1 == 0 {
                return Err(ImageError::CorruptedImage);
            }
            // Y can still come from DNL, or from an LSE segment right after
            // the first scan. Both are after scan data, so don't support it
            // unless a SPIFF header gives it.
            return frame
                .or(spiff_height)
                .image_size()
                .unwrap_or(Err(ImageError::NotSupported));
        }

        match marker {
            // TEM stands alone and has no length field.
            0x01 => continue,
            // FF 00 is byte stuffing in scan data, not a header marker.
            // RST, another SOI, EOI, and SOS are unexpected before a frame.
            0x00 | 0xD0..=0xDA => return Err(ImageError::CorruptedImage),
            _ => {}
        }

        // Segment lengths include their own two bytes, but not the marker.
        let segment_length = read_u16(reader, &Endian::Big)?;
        if segment_length < 2 {
            return Err(ImageError::CorruptedImage);
        }

        // Check for valid SOFn markers. C4, C8, and CC aren't dimension markers.
        // F7 is JPEG-LS SOF55, which uses the same frame header (T.87 C.2.2).
        // F9 is JPEG-LS extensions SOF57, identical to SOF55 (T.870 G.1.1).
        // DE is DHP, which uses the frame header syntax to give the size of
        // the completed image in hierarchical mode. It comes before the first
        // frame, which may be smaller (T.81 B.3.2).
        let jpeg_ls = marker == 0xF7 || marker == 0xF9;
        let jpeg_dhp = marker == 0xDE;
        if (0xC0..=0xC3).contains(&marker)
            || (0xC5..=0xC7).contains(&marker)
            || (0xC9..=0xCB).contains(&marker)
            || (0xCD..=0xCF).contains(&marker)
            || jpeg_ls
            || jpeg_dhp
        {
            // A frame declares at least one component: 8 + 3 * 1 bytes.
            if segment_length < 11 {
                return Err(ImageError::CorruptedImage);
            }

            read_u8(reader)?; // Sample precision.
            let height = read_u16(reader, &Endian::Big)?;
            let width = read_u16(reader, &Endian::Big)?;

            // JPEG-LS allows either dimension to be 0, meaning an oversize LSE
            // segment defines it (T.87 C.2.2).
            if jpeg_ls && (height == 0 || width == 0) {
                let frame = FrameSize(height.into(), width.into());
                if let Some(size) = frame.or(oversize).image_size() {
                    return size;
                }
                ls_frame = Some(frame);
                skip(reader, u64::from(segment_length - 7))?;
                continue;
            }

            // A width of 0 is invalid (T.81 B.2.2).
            if width == 0 {
                return Err(ImageError::CorruptedImage);
            }

            // A height of 0 means a DNL marker after the first scan holds the
            // height (T.81 B.2.5). Finding it means reading through the
            // entropy-coded data, so don't support it unless a SPIFF header
            // gives it.
            return FrameSize(height.into(), width.into())
                .or(spiff_height)
                .image_size()
                .unwrap_or(Err(ImageError::NotSupported));
        }

        // JPEG-LS preset parameters with ID 4 hold oversize dimensions (T.87 C.2.4.1.4).
        if marker == 0xF8 && segment_length >= 3 {
            if read_u8(reader)? != 4 {
                skip(reader, u64::from(segment_length - 3))?;
                continue;
            }

            // Ll, ID, Wxy, then Ye and Xe, each Wxy (2 to 4) bytes.
            let value_size = read_u8(reader)?;
            if !(2..=4).contains(&value_size) || segment_length != 4 + 2 * u16::from(value_size) {
                return Err(ImageError::CorruptedImage);
            }

            let size = FrameSize(read_be(reader, value_size)?, read_be(reader, value_size)?);
            oversize = Some(size);

            if let Some(size) = ls_frame.and_then(|frame| frame.or(oversize).image_size()) {
                return size;
            }
            continue;
        }

        // Payloads may contain marker-like bytes or embedded JPEGs; skip them intact.
        skip(reader, u64::from(segment_length - 2))?;
    }
}

enum Spiff {
    /// Image data other than JPEG, with the size from the SPIFF header.
    Image(ImageSize),
    /// JPEG or JPEG-LS image data, with the height from the SPIFF header.
    Jpeg { height: u32 },
}

/// Reads the SPIFF file header (T.84 F.2.1), if the file starts with one.
fn spiff<R: BufRead + Seek>(reader: &mut R) -> ImageResult<Option<Spiff>> {
    // MN, HLEN, IDENT, VERS, P, NC, HEIGHT, WIDTH, S, BPS, C, R, VRES, HRES.
    let mut header = [0; 36];
    if peek_at(reader, 0, &mut header).is_err()
        || !header.starts_with(b"\xFF\xD8\xFF\xE8\x00\x20SPIFF\x00")
    {
        return Ok(None);
    }

    // VERS isn't checked, since later versions only add parameter values
    // (T.84 Amd. 1). HEIGHT and WIDTH are 1 or more.
    let height = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let width = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);

    // C is 5 for JPEG (T.84) and 6 for JPEG-LS (T.87 4.8.1). Their frame is
    // used, so an invalid SPIFF size is only ignored.
    if matches!(header[26], 5 | 6) {
        return Ok((height != 0).then_some(Spiff::Jpeg { height }));
    }

    match FrameSize(height, width).image_size() {
        Some(size) => size.map(|size| Some(Spiff::Image(size))),
        None => Err(ImageError::CorruptedImage),
    }
}

/// Height and width, where 0 means not yet defined.
#[derive(Clone, Copy)]
struct FrameSize(u32, u32);

impl FrameSize {
    /// Fills zero dimensions from `other`. Non-zero values in the frame
    /// can't be changed by LSE segments (T.87 C.2.2).
    fn or(self, other: Option<FrameSize>) -> FrameSize {
        let FrameSize(height, width) = other.unwrap_or(FrameSize(0, 0));
        FrameSize(
            if self.0 != 0 { self.0 } else { height },
            if self.1 != 0 { self.1 } else { width },
        )
    }

    /// The image size if both dimensions are defined.
    fn image_size(self) -> Option<ImageResult<ImageSize>> {
        let FrameSize(height, width) = self;
        if height == 0 || width == 0 {
            return None;
        }
        let convert = |value: u32| usize::try_from(value).map_err(|_| ImageError::CorruptedImage);
        Some(convert(width).and_then(|width| {
            Ok(ImageSize {
                width,
                height: convert(height)?,
            })
        }))
    }
}

/// Reads a big endian value of `size` (at most 4) bytes.
fn read_be<R: BufRead + Seek>(reader: &mut R, size: u8) -> ImageResult<u32> {
    let mut value = 0;
    for _ in 0..size {
        value = (value << 8) | u32::from(read_u8(reader)?);
    }
    Ok(value)
}

pub fn matches(header: &[u8]) -> bool {
    header.starts_with(b"\xFF\xD8\xFF")
}
