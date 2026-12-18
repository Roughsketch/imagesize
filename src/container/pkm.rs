use std::io::{BufRead, Seek};

use crate::{
    util::{peek_at, read_u16, seek_to, Endian},
    ImageResult, ImageSize,
};

/// Compression formats for PKM containers (ETC/EAC family)
///
/// PKM (PowerVR Texture Compression) format is used to store various ETC and EAC
/// compressed textures. This enum identifies the specific compression variant.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PkmCompression {
    /// ETC1 RGB (original format)
    Etc1,
    /// ETC2 RGB (enhanced)
    Etc2,
    /// ETC2 with 1-bit punch-through alpha
    Etc2A1,
    /// ETC2 with 8-bit alpha channel
    Etc2A8,
    /// EAC single channel (R11)
    EacR,
    /// EAC two channel (RG11)
    EacRg,
    /// EAC single channel signed (R11_SIGNED)
    EacRSigned,
    /// EAC two channel signed (RG11_SIGNED)
    EacRgSigned,
    /// Other/Unknown PKM format
    Unknown,
}

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    // ETC/EAC files are typically in PKM format
    // PKM header structure:
    // Magic: "PKM " (4 bytes)
    // Version: "10" or "20" (2 bytes)
    // Data type: 2 bytes (big-endian)
    // Extended width: 2 bytes (big-endian)
    // Extended height: 2 bytes (big-endian)
    // Original width: 2 bytes (big-endian)
    // Original height: 2 bytes (big-endian)

    seek_to(reader, 8)?; // Skip magic + version + data type
    let _extended_width = read_u16(reader, &Endian::Big)?;
    let _extended_height = read_u16(reader, &Endian::Big)?;
    let width = read_u16(reader, &Endian::Big)? as usize;
    let height = read_u16(reader, &Endian::Big)? as usize;

    Ok(ImageSize { width, height })
}

pub fn matches(header: &[u8]) -> bool {
    // PKM format magic number followed by version
    if header.len() >= 6 {
        return header.starts_with(b"PKM ") && (header[4..6] == *b"10" || header[4..6] == *b"20");
    }
    false
}

pub fn matches_eac(header: &[u8]) -> bool {
    // PKM format with EAC-specific data types
    if header.len() >= 8
        && header.starts_with(b"PKM ")
        && (header[4..6] == *b"10" || header[4..6] == *b"20")
    {
        // Check data type for EAC formats
        let data_type = u16::from_be_bytes([header[6], header[7]]);
        return matches!(data_type, 5..=8 | 0x1608..=0x160B);
    }
    false
}

pub fn detect_compression<R: BufRead + Seek>(reader: &mut R) -> ImageResult<PkmCompression> {
    // Read the data type from PKM header to determine compression format
    let mut data_type = [0u8; 2];
    peek_at(reader, 6, &mut data_type)?; // Skip magic and version
    let data_type = u16::from_be_bytes(data_type);


    let compression = match data_type {
        // Formats sourced from https://github.com/Ericsson/ETCPACK
        // ETC1 formats
        0 => PkmCompression::Etc1,        // ETC1_RGB_NO_MIPMAPS
        // ETC2 formats
        1 | 9 => PkmCompression::Etc2,    // ETC2PACKAGE_RGB_NO_MIPMAPS, ETC2PACKAGE_sRGB_NO_MIPMAPS
        3 | 10 => PkmCompression::Etc2A8, // ETC2PACKAGE_RGBA_NO_MIPMAPS, ETC2PACKAGE_sRGBA_NO_MIPMAPS
        4 | 11 => PkmCompression::Etc2A1, // ETC2PACKAGE_RGBA1_NO_MIPMAPS, ETC2PACKAGE_sRGBA1_NO_MIPMAPS
        5 => PkmCompression::EacR,        // ETC2PACKAGE_R_NO_MIPMAPS
        6 => PkmCompression::EacRg,       // ETC2PACKAGE_RG_NO_MIPMAPS
        7 => PkmCompression::EacRSigned,  // ETC2PACKAGE_R_SIGNED_NO_MIPMAPS
        8 => PkmCompression::EacRgSigned, // ETC2PACKAGE_RG_SIGNED_NO_MIPMAPS

        // I am unsure where these values come from, I cannot find them documented anywhere.
        // They were added from the initial PR with no explanation.
        // Maybe remove in a future version?
        0x1608 => PkmCompression::EacRgSigned,
        0x1609 => PkmCompression::EacRSigned,
        0x160A => PkmCompression::EacR,
        0x160B => PkmCompression::EacRg,

        // Includes 2, ETC2PACKAGE_RGBA_NO_MIPMAPS_OLD, which ETCPACK rejects as obsolete
        _ => PkmCompression::Unknown,
    };

    Ok(compression)
}
