use crate::util::*;
use crate::{ImageError, ImageResult, ImageSize};

use std::convert::TryInto;
use std::io::{BufRead, Cursor, Read, Seek};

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

/// Item properties that change the size of an image
#[derive(Clone, Copy)]
enum Property {
    /// `ispe`: width and height before any crop or rotation
    Size(u32, u32),
    /// `clap`: width and height left after cropping
    Crop(u32, u32),
    /// `irot`: a rotation of 90 or 270 degrees, which swaps width and height
    QuarterTurn,
    Other,
}

/// `ipma` points at properties with an index of at most 15 bits, starting at 1
const MAX_PROPERTIES: usize = 0x7FFF;

/// Largest `ipma` box to read. That is room for more than 65535 items with 8 properties each.
const MAX_IPMA_BYTES: usize = 1 << 20;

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
    let ipco_end = reader.stream_position()? + remaining as u64;

    //  Every property in order, so that ipma can refer to them by index
    let mut properties = Vec::new();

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
        let mut property = Property::Other;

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
            property = Property::Size(width, height);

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
            if rotation == 1 || rotation == 3 {
                property = Property::QuarterTurn;
            }
        } else if tag == "clap" && body >= 16 {
            //  clap starts with the cropped width and height, each as a u32 fraction
            let width = read_fraction(reader)?;
            let height = read_fraction(reader)?;
            body -= 16;
            if let (Some(width), Some(height)) = (width, height) {
                property = Property::Crop(width, height);
            }
        }

        if properties.len() < MAX_PROPERTIES {
            properties.push(property);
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

    //  A crop or rotation only applies to the items that refer to it
    if let Ok(Some(size)) = largest_item(reader, ipco_end, &properties) {
        return Ok(size);
    }

    //  Without usable ipma data, assume that the rotation applies to the largest ispe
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

/// Reads the `ipma` boxes at `offset`, which list the properties of each item, and
/// returns the size of the item with the largest `ispe` after its crop and rotation.
fn largest_item<R: BufRead + Seek>(
    reader: &mut R,
    offset: u64,
    properties: &[Property],
) -> ImageResult<Option<ImageSize>> {
    let mut largest_area = 0;
    let mut largest = None;

    seek_to(reader, offset)?;

    //  There can be more than one ipma, and they come right after ipco
    while let Ok((tag, size)) = read_tag(reader) {
        if tag != "ipma" {
            break;
        }
        if !(8..=MAX_IPMA_BYTES).contains(&size) {
            return Err(ImageError::CorruptedImage);
        }

        let mut ipma = Vec::new();
        reader.take(size as u64 - 8).read_to_end(&mut ipma)?;
        let ipma = &mut Cursor::new(ipma);

        let version_and_flags = read_u32(ipma, &Endian::Big)?;
        let wide_id = version_and_flags >> 24 != 0;
        let wide_index = version_and_flags & 1 != 0;

        for _ in 0..read_u32(ipma, &Endian::Big)? {
            skip(ipma, if wide_id { 4 } else { 2 })?; //  Item ID

            let mut full = None;
            let mut crop = None;
            let mut turned = false;

            for _ in 0..read_u8(ipma)? {
                //  The top bit says if the property is essential, the rest is the index
                let index = if wide_index {
                    read_u16(ipma, &Endian::Big)? & 0x7FFF
                } else {
                    u16::from(read_u8(ipma)? & 0x7F)
                };

                //  Index 0 means no property
                let property = usize::from(index)
                    .checked_sub(1)
                    .and_then(|index| properties.get(index));

                //  Crop and rotation apply in the order they are listed
                match property {
                    Some(&Property::Size(width, height)) => full = Some((width, height)),
                    Some(&Property::Crop(width, height)) if turned => crop = Some((height, width)),
                    Some(&Property::Crop(width, height)) => crop = Some((width, height)),
                    Some(Property::QuarterTurn) => turned = !turned,
                    Some(Property::Other) | None => {}
                }
            }

            let Some((mut width, mut height)) = full else {
                continue;
            };

            let area = u64::from(width) * u64::from(height);
            if area <= largest_area {
                continue;
            }
            largest_area = area;

            if let Some((crop_width, crop_height)) = crop {
                width = width.min(crop_width);
                height = height.min(crop_height);
            }
            if turned {
                std::mem::swap(&mut width, &mut height);
            }

            largest = Some(ImageSize {
                width: width as usize,
                height: height as usize,
            });
        }
    }

    Ok(largest)
}

/// Reads a u32 numerator and denominator, and returns the value rounded to the
/// nearest integer. Returns `None` if that is not a usable length.
fn read_fraction<R: BufRead + Seek>(reader: &mut R) -> ImageResult<Option<u32>> {
    let numerator = u64::from(read_u32(reader, &Endian::Big)?);
    let denominator = u64::from(read_u32(reader, &Endian::Big)?);

    Ok((numerator + denominator / 2)
        .checked_div(denominator)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|&value| value != 0))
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
