use std::io::{BufRead, Seek};

use crate::{
    util::{peek_at, read_u32, seek_to, Endian},
    ImageResult, ImageSize,
};

/// Compression formats for PVRTC containers
///
/// PowerVR containers can contain different compression formats beyond just PVRTC.
/// This enum identifies the specific compression algorithm used within the PowerVR container.
#[non_exhaustive]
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
    /// PVRTC-II 2 bits per pixel
    PvrtcII2Bpp,
    /// PVRTC-II 4 bits per pixel
    PvrtcII4Bpp,
    /// ETC1 RGB compression
    Etc1,
    /// BC1 (DXT1)
    Bc1,
    /// BC2 (DXT2 or DXT3)
    Bc2,
    /// BC3 (DXT4 or DXT5)
    Bc3,
    /// BC4
    Bc4,
    /// BC5
    Bc5,
    /// BC6H
    Bc6h,
    /// BC7
    Bc7,
    /// ASTC, any 2D or 3D block size
    Astc,
    /// Basis Universal ETC1S supercompression
    BasisUEtc1s,
    /// Basis Universal UASTC
    BasisUUastc,
    /// Not block compressed: a per-channel format (such as RGBA8888) or a packed
    /// format (such as UYVY, YUY2, BW1bpp, R9G9B9E5, RGBG8888, GRGB8888, RGBM or RGBD)
    Uncompressed,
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

        // When the upper 4 bytes are set, the lower 4 are the channel names and the
        // upper 4 the bits per channel, so the data is stored per channel
        let compression = if pixel_format >> 32 != 0 {
            PvrtcCompression::Uncompressed
        } else {
            match pixel_format {
                0 => PvrtcCompression::Pvrtc2BppRgb,  // PVRTCI_2bpp_RGB
                1 => PvrtcCompression::Pvrtc2BppRgba, // PVRTCI_2bpp_RGBA
                2 => PvrtcCompression::Pvrtc4BppRgb,  // PVRTCI_4bpp_RGB
                3 => PvrtcCompression::Pvrtc4BppRgba, // PVRTCI_4bpp_RGBA
                4 => PvrtcCompression::PvrtcII2Bpp,   // PVRTCII_2bpp
                5 => PvrtcCompression::PvrtcII4Bpp,   // PVRTCII_4bpp
                6 => PvrtcCompression::Etc1,          // ETC1
                7 => PvrtcCompression::Bc1,           // DXT1
                8 | 9 => PvrtcCompression::Bc2,       // DXT2, DXT3
                10 | 11 => PvrtcCompression::Bc3,     // DXT4, DXT5
                12 => PvrtcCompression::Bc4,          // BC4
                13 => PvrtcCompression::Bc5,          // BC5
                14 => PvrtcCompression::Bc6h,         // BC6
                15 => PvrtcCompression::Bc7,          // BC7
                // UYVY, YUY2, BW1bpp, R9G9B9E5 shared exponent, RGBG8888, GRGB8888
                16..=21 => PvrtcCompression::Uncompressed,
                22 => PvrtcCompression::Etc2Rgb,   // ETC2_RGB
                23 => PvrtcCompression::Etc2Rgba,  // ETC2_RGBA
                24 => PvrtcCompression::Etc2RgbA1, // ETC2_RGB_A1
                25 => PvrtcCompression::EacR11,    // EAC_R11
                26 => PvrtcCompression::EacRg11,   // EAC_RG11
                // ASTC_4x4 through ASTC_12x12, then ASTC_3x3x3 through ASTC_6x6x6
                27..=50 => PvrtcCompression::Astc,
                51 => PvrtcCompression::BasisUEtc1s, // BASISU_ETC1S
                52 => PvrtcCompression::BasisUUastc, // BASISU_UASTC
                // RGBM, RGBD
                53 | 54 => PvrtcCompression::Uncompressed,
                _ => PvrtcCompression::Unknown,
            }
        };

        Ok(compression)
    } else {
        // Legacy format - try to determine compression from other header fields
        // For legacy format, we don't have the same pixel format field,
        // so we'll need to infer from other data or default to Unknown
        Ok(PvrtcCompression::Unknown)
    }
}
