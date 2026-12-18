use std::io::{BufRead, Seek};

use crate::{
    util::{peek_at, read_u32, seek_to, Endian},
    ImageResult, ImageSize,
};

/// Compression formats for PVRTC containers
///
/// PowerVR containers can contain different compression formats beyond just PVRTC.
/// This enum identifies the specific compression algorithm used within the PowerVR container.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PvrtcCompression {
    /// PVRTC 2 bits per pixel RGB
    Pvrtc2BppRgb,
    /// PVRTC 2 bits per pixel RGBA
    Pvrtc2BppRgba,
    /// PVRTC 4 bits per pixel RGB
    Pvrtc4BppRgb,
    /// PVRTC 4 bits per pixel RGBA
    Pvrtc4BppRgba,
    /// ETC2 RGB compression
    Etc2Rgb,
    /// ETC2 RGBA compression  
    Etc2Rgba,
    /// ETC2 RGB with 1-bit alpha
    Etc2RgbA1,
    /// EAC R11 (single channel)
    EacR11,
    /// EAC RG11 (dual channel)
    EacRg11,
    /// Other/Unknown format
    Unknown,
}

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    // Check if this is PVR v3 format or legacy format
    seek_to(reader, 0)?;
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic)?;

    if let Some(endian) = v3_endian(&magic) {
        // PVR v3 format structure:
        // 0-3: Magic "PVR\x03" or "\x03RVP"
        // 4-7: Flags
        // 8-15: Pixel format (8 bytes)
        // 16-19: Colour space
        // 20-23: Channel type
        // 24-27: Height
        // 28-31: Width
        // 32-35: Depth
        // ... rest of header
        seek_to(reader, 24)?;
        let height = read_u32(reader, &endian)? as usize;
        let width = read_u32(reader, &endian)? as usize;

        Ok(ImageSize { width, height })
    } else {
        // Legacy PVR format structure:
        // Header size: 4 bytes (little-endian)
        // Height: 4 bytes (little-endian)
        // Width: 4 bytes (little-endian)
        // ... rest of legacy header
        seek_to(reader, 4)?;
        let height = read_u32(reader, &Endian::Little)? as usize;
        let width = read_u32(reader, &Endian::Little)? as usize;

        Ok(ImageSize { width, height })
    }
}

pub fn matches(header: &[u8]) -> bool {
    // PVRTC files can have different magic numbers:
    // Legacy format starts with header length (usually 52 bytes = 0x34000000 in little endian)
    // Modern format has "PVR!" magic at different offsets
    if header.len() >= 4 {
        // Check for legacy format (header size = 52)
        let header_size = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        if header_size == 52 {
            return true;
        }
    }

    // Check for "PVR!" magic at various positions
    if header.len() >= 48 {
        let pvr_magic = &header[44..48];
        if pvr_magic == b"PVR!" {
            return true;
        }
    }

    // Check for "PVR\x03" | "\x03RVP" which is the modern PVRTC format
    header.len() >= 4 && v3_endian(&[header[0], header[1], header[2], header[3]]).is_some()
}

/// The byte order of a PVR v3 file from its version field.
fn v3_endian(magic: &[u8; 4]) -> Option<Endian> {
    match magic {
        b"PVR\x03" => Some(Endian::Little),
        b"\x03RVP" => Some(Endian::Big),
        _ => None,
    }
}

pub fn detect_compression<R: BufRead + Seek>(reader: &mut R) -> ImageResult<PvrtcCompression> {
    // Check if this is PVR v3 format or legacy format
    let mut magic = [0u8; 4];
    peek_at(reader, 0, &mut magic)?;

    if let Some(endian) = v3_endian(&magic) {
        // PVR v3 format - read pixel format from offset 8-15
        let mut pixel_format = [0u8; 8];
        peek_at(reader, 8, &mut pixel_format)?;
        let pixel_format = match endian {
            Endian::Little => u64::from_le_bytes(pixel_format),
            Endian::Big => u64::from_be_bytes(pixel_format),
        };

        let compression = match pixel_format {
            0 => PvrtcCompression::Pvrtc2BppRgb,  // PVRTCI_2BPP_RGB
            1 => PvrtcCompression::Pvrtc2BppRgba, // PVRTCI_2BPP_RGBA
            2 => PvrtcCompression::Pvrtc4BppRgb,  // PVRTCI_4BPP_RGB
            3 => PvrtcCompression::Pvrtc4BppRgba, // PVRTCI_4BPP_RGBA
            22 => PvrtcCompression::Etc2Rgb,      // ETC2_RGB
            23 => PvrtcCompression::Etc2Rgba,     // ETC2_RGBA
            24 => PvrtcCompression::Etc2RgbA1,    // ETC2_RGB_A1
            25 => PvrtcCompression::EacR11,       // EAC_R11
            26 => PvrtcCompression::EacRg11,      // EAC_RG11
            _ => PvrtcCompression::Unknown,
        };

        Ok(compression)
    } else {
        // Legacy format - try to determine compression from other header fields
        // For legacy format, we don't have the same pixel format field,
        // so we'll need to infer from other data or default to Unknown
        Ok(PvrtcCompression::Unknown)
    }
}
