use crate::util::*;
use crate::{ImageError, ImageResult, ImageSize};

use std::io::{BufRead, Cursor, Seek};

#[derive(Debug, PartialEq)]
enum Type {
    Tiff,
    BigTiff,
}

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 0)?;

    let mut endian_marker = [0; 2];
    reader.read_exact(&mut endian_marker)?;

    //  Get the endianness which determines how we read the input
    let endianness = if &endian_marker[0..2] == b"II" {
        Endian::Little
    } else if &endian_marker[0..2] == b"MM" {
        Endian::Big
    } else {
        //  Shouldn't get here by normal means, but handle invalid header anyway
        return Err(
            std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid TIFF header").into(),
        );
    };
    let type_marker = read_u16(reader, &endianness)?;
    let tiff_type = if type_marker == 42 {
        Type::Tiff
    } else if type_marker == 43 {
        Type::BigTiff
    } else {
        return Err(
            std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid TIFF header").into(),
        );
    };

    if tiff_type == Type::BigTiff {
        // http://bigtiff.org/ describes the BigTIFF header additions as constants 8 and 0.
        let offset_bytesize = read_u16(reader, &endianness)?;
        if offset_bytesize != 8 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Unrecognised BigTiff offset size",
            )
            .into());
        }
        let extra_field = read_u16(reader, &endianness)?;
        if extra_field != 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Invalid BigTiff header",
            )
            .into());
        }
    }

    //  Read the IFD offset from the header
    let ifd_offset = if tiff_type == Type::Tiff {
        read_u32(reader, &endianness)? as u64
    } else {
        read_u64(reader, &endianness)?
    };

    let tiff = Header {
        endianness,
        tiff_type,
    };
    let first = read_ifd(reader, &tiff, ifd_offset)?;

    //  The first IFD is usually the main image. DNG and other TIFF based raw formats
    //  put a small preview there instead and store the full image in a SubIFD or a
    //  later IFD, so look for the main image there, keeping the first IFD's size if
    //  none is found or the search fails.
    let size = match first.size {
        Some(size) if !first.reduced => Some(size),
        size => find_main_image(reader, &tiff, &first)
            .ok()
            .flatten()
            .or(size),
    };

    let Some((width, height)) = size else {
        //  If no width/height pair was found return invalid data
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "No dimensions in IFD tags",
        )
        .into());
    };

    Ok(ImageSize {
        width: usize::try_from(width).map_err(|_| ImageError::CorruptedImage)?,
        height: usize::try_from(height).map_err(|_| ImageError::CorruptedImage)?,
    })
}

/// The most IFDs read when looking past a reduced resolution first IFD
const MAX_EXTRA_IFDS: usize = 16;

struct Header {
    endianness: Endian,
    tiff_type: Type,
}

impl Header {
    /// Bytes in an IFD entry's value field, and in an IFD offset
    fn offset_size(&self) -> usize {
        if self.tiff_type == Type::Tiff {
            4
        } else {
            8
        }
    }

    fn read_offset<R: BufRead + Seek>(&self, reader: &mut R) -> ImageResult<u64> {
        if self.tiff_type == Type::Tiff {
            Ok(u64::from(read_u32(reader, &self.endianness)?))
        } else {
            read_u64(reader, &self.endianness)
        }
    }
}

/// What is needed from one IFD
struct Ifd {
    size: Option<(u64, u64)>,
    /// Marked as a reduced resolution copy or a transparency mask
    reduced: bool,
    sub_ifds: Option<SubIfds>,
    /// Offset of the next IFD, 0 if there is none
    next: u64,
}

/// The offsets in a SubIFDs (0x14A) entry
#[derive(Clone, Copy)]
struct SubIfds {
    count: u64,
    /// Size of each offset: 4, or 8 for LONG8 and IFD8
    offset_size: u8,
    /// The entry's value field, which holds the offsets themselves when they fit
    value: [u8; 8],
    inline: bool,
}

impl SubIfds {
    fn get<R: BufRead + Seek>(
        &self,
        reader: &mut R,
        tiff: &Header,
        index: u64,
    ) -> ImageResult<u64> {
        let size = u64::from(self.offset_size);
        let mut bytes = [0; 8];
        let bytes = &mut bytes[..self.offset_size as usize];

        if self.inline {
            let start = (index * size) as usize;
            bytes.copy_from_slice(&self.value[start..start + bytes.len()]);
        } else {
            let array = tiff.read_offset(&mut Cursor::new(&self.value[..]))?;
            let position = index
                .checked_mul(size)
                .and_then(|start| array.checked_add(start))
                .ok_or(ImageError::CorruptedImage)?;
            seek_to(reader, position)?;
            reader.read_exact(bytes)?;
        }

        let mut r = Cursor::new(&bytes[..]);
        if self.offset_size == 4 {
            Ok(u64::from(read_u32(&mut r, &tiff.endianness)?))
        } else {
            read_u64(&mut r, &tiff.endianness)
        }
    }
}

/// Reads the IFD at `offset`. Every entry is read, because the spec's ascending tag
/// order is not always followed and NewSubfileType can come after the dimensions.
fn read_ifd<R: BufRead + Seek>(reader: &mut R, tiff: &Header, offset: u64) -> ImageResult<Ifd> {
    //  IFD offset cannot be 0
    if offset == 0 {
        return Err(
            std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid IFD offset").into(),
        );
    }

    let endianness = &tiff.endianness;

    //  Jump to the IFD offset
    seek_to(reader, offset)?;

    //  Read how many IFD records there are
    let ifd_count = if tiff.tiff_type == Type::Tiff {
        read_u16(reader, endianness)? as u64
    } else {
        read_u64(reader, endianness)?
    };

    let mut width = None;
    let mut height = None;
    let mut reduced = false;
    let mut sub_ifds = None;

    for _ifd in 0..ifd_count {
        let tag = read_u16(reader, endianness)?;
        let kind = read_u16(reader, endianness)?;
        let count = if tiff.tiff_type == Type::Tiff {
            read_u32(reader, endianness)? as u64
        } else {
            read_u64(reader, endianness)?
        };

        match kind {
            // BYTE through DOUBLE, plus IFD
            1..=13 => {}
            // BigTiff only: LONG8 | SLONG8 | IFD8
            16..=18 if tiff.tiff_type == Type::BigTiff => {}
            16..=18 => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Invalid IFD type for standard TIFF",
                )
                .into());
            }
            // Anything else is invalid
            _ => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Invalid IFD type",
                )
                .into())
            }
        }

        let mut value_buffer = [0; 8];
        let ifd_value_length = tiff.offset_size();
        reader.read_exact(&mut value_buffer[..ifd_value_length])?;

        let mut r = Cursor::new(&value_buffer[..]);
        let value = match kind {
            // SHORT
            3 => Some(u64::from(read_u16(&mut r, endianness)?)),
            // LONG
            4 => Some(u64::from(read_u32(&mut r, endianness)?)),
            // LONG8 (BigTiff)
            16 => Some(read_u64(&mut r, endianness)?),
            _ => None,
        };

        match (tag, value) {
            //  NewSubfileType: bit 0 marks a reduced resolution copy, bit 2 a transparency mask
            (0xFE, Some(value)) => reduced = value & 0b101 != 0,
            //  SubfileType (deprecated): 2 is a reduced resolution copy
            (0xFF, Some(value)) => reduced = value == 2,
            //  Tag 0x100 is the image width, 0x101 is image height
            (0x100, Some(value)) => width = Some(value),
            (0x101, Some(value)) => height = Some(value),
            //  SubIFDs holds the offsets of child images, as LONG or IFD (or their 8 byte
            //  forms in BigTiff). The offsets are in the value field if they fit in it.
            (0x14A, _) => {
                let offset_size = match kind {
                    4 | 13 => 4,
                    16 | 18 => 8,
                    _ => continue,
                };
                let inline = count
                    .checked_mul(offset_size)
                    .is_some_and(|total| total <= ifd_value_length as u64);
                sub_ifds = Some(SubIfds {
                    count,
                    offset_size: offset_size as u8,
                    value: value_buffer,
                    inline,
                });
            }
            _ => {}
        }
    }

    Ok(Ifd {
        size: width.zip(height),
        reduced,
        sub_ifds,
        next: tiff.read_offset(reader)?,
    })
}

/// Looks for the first image that is not reduced in `first`'s SubIFDs, then in each
/// following IFD and its SubIFDs.
fn find_main_image<R: BufRead + Seek>(
    reader: &mut R,
    tiff: &Header,
    first: &Ifd,
) -> ImageResult<Option<(u64, u64)>> {
    let mut remaining = MAX_EXTRA_IFDS;
    let mut sub_ifds = first.sub_ifds;
    let mut next = first.next;

    loop {
        if let Some(list) = sub_ifds.take() {
            for index in 0..list.count {
                if remaining == 0 {
                    return Ok(None);
                }
                remaining -= 1;

                let offset = list.get(reader, tiff, index)?;
                let ifd = read_ifd(reader, tiff, offset)?;
                if !ifd.reduced && ifd.size.is_some() {
                    return Ok(ifd.size);
                }
            }
        }

        if next == 0 || remaining == 0 {
            return Ok(None);
        }
        remaining -= 1;

        let ifd = read_ifd(reader, tiff, next)?;
        if !ifd.reduced && ifd.size.is_some() {
            return Ok(ifd.size);
        }
        sub_ifds = ifd.sub_ifds;
        next = ifd.next;
    }
}

pub fn matches(header: &[u8]) -> bool {
    const TYPE_MARKERS: [u8; 2] = *b"\x2A\x2B";
    (header.starts_with(b"II") && TYPE_MARKERS.contains(&header[2]) && header[3] == 0)
        || (header.starts_with(b"MM\x00") && TYPE_MARKERS.contains(&header[3]))
}
