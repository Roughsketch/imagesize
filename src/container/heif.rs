use crate::util::*;
use crate::{ImageError, ImageResult, ImageSize};

use std::convert::TryInto;
use std::io::{BufRead, Seek};

// REFS: https://github.com/strukturag/libheif/blob/f0c1a863cabbccb2d280515b7ecc73e6717702dc/libheif/heif.h#L600
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Compression {
    Av1,
    Hevc,
    Jpeg,
    Unknown,
    // unused(reuse in the future?)
    // Avc,
    // Vvc,
    // Evc,
}

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 0)?;
    //  Read the ftyp header size
    let ftyp_size = read_u32(reader, &Endian::Big)?;

    //  Jump to the first actual box offset
    seek_to(reader, ftyp_size.into())?;

    //  Skip to meta tag which contains all the metadata
    skip_to_tag(reader, b"meta")?;
    read_u32(reader, &Endian::Big)?; //  Meta has a junk value after it
    skip_to_tag(reader, b"iprp")?; //  Find iprp tag

    let ipco_size = skip_to_tag(reader, b"ipco")? as usize; //  Find ipco tag

    //  Bytes of the ipco payload that have not been consumed yet (the 8 byte header is already read)
    let mut remaining = ipco_size.saturating_sub(8);

    //  Keep track of the max size of ipco tag
    let mut max_width = 0u32;
    let mut max_height = 0u32;
    let mut found_ispe = false;
    let mut rotation = 0u8;

    //  A property box needs at least its 8 byte header
    while remaining >= 8 {
        let Ok((tag, size)) = read_tag(reader) else {
            break;
        };

        //  Size of tag length + tag cannot be under 8 (4 bytes each)
        if size < 8 {
            if tag == "mdat" {
                // We've likely hit the end, so continue with what we have
                break;
            }
            return Err(ImageError::CorruptedImage);
        }

        //  A box that does not fit in what is left of ipco is not a child of ipco
        if size > remaining {
            break;
        }
        remaining -= size;

        //  Bytes of this box's body that are still unread
        let mut body = (size - 8) as u64;

        if tag == "ispe" {
            //  ispe tag has a junk value followed by width and height as u32
            if body < 12 {
                return Err(ImageError::CorruptedImage);
            }
            found_ispe = true;
            read_u32(reader, &Endian::Big)?; //  Discard junk value
            let width = read_u32(reader, &Endian::Big)?;
            let height = read_u32(reader, &Endian::Big)?;
            body -= 12;

            //  Assign new largest size by area. Use u64 to avoid overflow on 32-bit targets.
            if width as u64 * height as u64 > max_width as u64 * max_height as u64 {
                max_width = width;
                max_height = height;
            }
        } else if tag == "irot" {
            // irot has 1 byte for rotation (0-3)
            if body < 1 {
                return Err(ImageError::CorruptedImage);
            }
            rotation = read_u8(reader)?;
            body -= 1;
        }

        //  Consume whatever is left of the box, whichever branch ran
        skip(reader, body)?;
    }

    //  If no ispe found, then we have no actual dimension data to use
    if !found_ispe {
        return Err(
            std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "Not enough data").into(),
        );
    }

    //  Rotation can only be 0-3. 1 and 3 are 90 and 270 degrees respectively (anti-clockwise)
    //  If we have 90 or 270 rotation, flip width and height
    if rotation == 1 || rotation == 3 {
        std::mem::swap(&mut max_width, &mut max_height);
    }

    Ok(ImageSize {
        width: max_width as usize,
        height: max_height as usize,
    })
}

/// How many bytes of compatible brands to read from `ftyp` (64 brands)
const MAX_BRAND_BYTES: usize = 256;

pub fn matches<R: BufRead + Seek>(header: &[u8], reader: &mut R) -> Option<Compression> {
    if header.len() < 12 || &header[4..8] != b"ftyp" {
        return None;
    }

    let major: [u8; 4] = header[8..12].try_into().unwrap();

    if let Some(compression) = inner_matches(&major) {
        // case 1: { heic, ... }
        return Some(compression);
    }

    // MP4, MOV and other ISOBMFF files share the ftyp box, so only treat this as
    // HEIF when one of its brands says so. The compatible brands follow the major
    // brand and the 4 byte minor version, and run to the end of the box.
    // REFS: https://github.com/nokiatech/heif/blob/be43efdf273ae9cf90e552b99f16ac43983f3d19/srcs/reader/heifreaderimpl.cpp#L738
    let ftyp_size = u32::from_be_bytes(header[0..4].try_into().unwrap()) as usize;
    let brands_len = ftyp_size.saturating_sub(16).min(MAX_BRAND_BYTES) / 4 * 4;
    let mut buf = [0; MAX_BRAND_BYTES];
    let compatible = match peek_at(reader, 16, &mut buf[..brands_len]) {
        Ok(()) => &buf[..brands_len],
        Err(_) => &[],
    };

    let mut is_heif = is_structural_brand(&major);
    for i in (0..compatible.len()).step_by(4) {
        let brand: [u8; 4] = compatible[i..i + 4].try_into().unwrap();

        if let Some(compression) = inner_matches(&brand) {
            // case 2: { mif1, version, msf1, heic, ... }
            return Some(compression);
        }

        is_heif |= is_structural_brand(&brand);
    }

    // case 3: { mif1, version, mif1, ... } with no brand naming the codec
    is_heif.then_some(Compression::Unknown)
}

/// Brands that mark a HEIF file without naming the codec of its images
fn is_structural_brand(brand: &[u8; 4]) -> bool {
    matches!(brand, b"mif1" | b"msf1" | b"mif2" | b"miaf")
}

fn inner_matches(brand: &[u8; 4]) -> Option<Compression> {
    // Since other non-heif files may contain ftype in the header
    // we try to use brands to distinguish image files specifically.
    // List of brands from here: https://mp4ra.org/#/brands
    let hevc_brands = [
        b"heic", b"heix", b"heis", b"hevs", b"heim", b"hevm", b"hevc", b"hevx",
    ];
    let av1_brands = [
        b"avif", b"avio", b"avis",
        // AVIF only
        // REFS: https://rawcdn.githack.com/AOMediaCodec/av1-avif/67a92add6cd642a8863e386fa4db87954a6735d1/index.html#advanced-profile
        b"MA1A", b"MA1B",
    ];
    let jpeg_brands = [b"jpeg", b"jpgs"];

    // unused
    // REFS: https://github.com/MPEGGroup/FileFormatConformance/blob/6eef4e4c8bc70e2af9aeb1d62e764a6235f9d6a6/data/standard_features/23008-12/brands.json
    // let avc_brands = [b"avci", b"avcs"];
    // let vvc_brands = [b"vvic", b"vvis"];
    // let evc_brands = [b"evbi", b"evbs", b"evmi", b"evms"];

    // Maybe unnecessary
    // REFS: https://github.com/nokiatech/heif/blob/be43efdf273ae9cf90e552b99f16ac43983f3d19/srcs/reader/heifreaderimpl.cpp#L1415
    // REFS: https://github.com/nokiatech/heif/blob/be43efdf273ae9cf90e552b99f16ac43983f3d19/srcs/api-cpp/ImageItem.h#L37
    // let feature_brands = [b"pred", b"auxl", b"thmb", b"base", b"dimg"];
    if hevc_brands.contains(&brand) {
        return Some(Compression::Hevc);
    }

    if av1_brands.contains(&brand) {
        return Some(Compression::Av1);
    }

    if jpeg_brands.contains(&brand) {
        return Some(Compression::Jpeg);
    }

    None
}

fn skip_to_tag<R: BufRead + Seek>(reader: &mut R, tag: &[u8]) -> ImageResult<u32> {
    let mut tag_buf = [0; 4];

    loop {
        let size = read_u32(reader, &Endian::Big)?;
        reader.read_exact(&mut tag_buf)?;

        if tag_buf == tag {
            return Ok(size);
        }

        if size >= 8 {
            skip(reader, u64::from(size - 8))?;
        } else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Invalid heif box size: {size}"),
            )
            .into());
        }
    }
}
