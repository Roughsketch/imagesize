use std::io::{BufRead, Seek};

use crate::{
    util::{peek_at, read_u32, seek_to, Endian},
    ImageResult, ImageSize,
};

/// Compression formats for DDS containers
///
/// DirectDraw Surface (DDS) files can contain various compressed and uncompressed formats.
/// This enum identifies the specific compression algorithm used within the DDS container.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DdsCompression {
    /// Block Compression 1 (DXT1) - RGB, 1-bit alpha
    Bc1,
    /// Block Compression 2 (DXT3) - RGBA with explicit alpha
    Bc2,
    /// Block Compression 3 (DXT5) - RGBA with interpolated alpha
    Bc3,
    /// Block Compression 4 (ATI1) - Single channel
    Bc4,
    /// Block Compression 5 (ATI2) - Two channel (RG)
    Bc5,
    /// Block Compression 6H - HDR format
    Bc6h,
    /// Block Compression 7 - High quality RGB/RGBA
    Bc7,
    /// Uncompressed RGBA32
    Rgba32,
    /// Uncompressed RGB24
    Rgb24,
    /// Other/Unknown DDS format
    Unknown,
}

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 12)?;
    let height = read_u32(reader, &Endian::Little)? as usize;
    let width = read_u32(reader, &Endian::Little)? as usize;
    Ok(ImageSize { width, height })
}

pub fn matches(header: &[u8]) -> bool {
    header.starts_with(b"DDS ")
}

pub fn detect_compression<R: BufRead + Seek>(reader: &mut R) -> ImageResult<DdsCompression> {
    // DDS header structure:
    // Signature: "DDS " (4 bytes)
    // Header size: 124 (4 bytes)
    // Flags: various flags (4 bytes)
    // Height, Width: (4 bytes each)
    // PitchOrLinearSize: (4 bytes)
    // Depth: (4 bytes)
    // MipMapCount: (4 bytes)
    // Reserved1: (44 bytes)
    // Pixel Format: (32 bytes)
    //   - Size: 32 (4 bytes)
    //   - Flags: (4 bytes)
    //   - FourCC: (4 bytes) - this tells us the compression format
    //   - RGBBitCount: (4 bytes)
    //   - RBitMask, GBitMask, BBitMask, ABitMask: (16 bytes)

    // Pixel format flags: DDPF_FOURCC says the FourCC is valid, DDPF_RGB says the
    // data is uncompressed RGB described by the bit count and masks
    const DDPF_FOURCC: u32 = 0x4;
    const DDPF_RGB: u32 = 0x40;

    let mut pixel_format = [0u8; 12];
    peek_at(reader, 80, &mut pixel_format)?; // Flags, FourCC and RGB bit count
    let field = |offset: usize| -> [u8; 4] {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(&pixel_format[offset..offset + 4]);
        bytes
    };
    let flags = u32::from_le_bytes(field(0));
    let fourcc = field(4);
    let rgb_bit_count = u32::from_le_bytes(field(8));

    // Some writers fill in the FourCC without the flag, so a non-zero one is used too
    let compression = if flags & DDPF_FOURCC != 0 || fourcc != [0; 4] {
        match &fourcc {
            b"DXT1" => DdsCompression::Bc1,
            // DXT2 and DXT4 are DXT3 and DXT5 with premultiplied alpha
            b"DXT2" | b"DXT3" => DdsCompression::Bc2,
            b"DXT4" | b"DXT5" => DdsCompression::Bc3,
            b"ATI1" | b"BC4U" | b"BC4S" => DdsCompression::Bc4,
            b"ATI2" | b"BC5U" | b"BC5S" => DdsCompression::Bc5,
            b"BC6H" => DdsCompression::Bc6h,
            b"BC7U" | b"BC7L" => DdsCompression::Bc7,
            b"DX10" => {
                // The DX10 extended header follows the 128 byte main header
                let mut dxgi_format = [0u8; 4];
                peek_at(reader, 128, &mut dxgi_format)?;
                dxgi_compression(u32::from_le_bytes(dxgi_format))
            }
            _ => DdsCompression::Unknown,
        }
    } else if flags & DDPF_RGB != 0 {
        match rgb_bit_count {
            32 => DdsCompression::Rgba32,
            24 => DdsCompression::Rgb24,
            _ => DdsCompression::Unknown,
        }
    } else {
        // Luminance, alpha only, YUV and other layouts
        DdsCompression::Unknown
    };

    Ok(compression)
}

/// Maps a DXGI_FORMAT from the DX10 extended header. Each block compressed format
/// has typeless, UNORM and sRGB (or SNORM, or signed/unsigned float) variants.
fn dxgi_compression(dxgi_format: u32) -> DdsCompression {
    match dxgi_format {
        70..=72 => DdsCompression::Bc1, // BC1_TYPELESS, BC1_UNORM, BC1_UNORM_SRGB
        73..=75 => DdsCompression::Bc2, // BC2_TYPELESS, BC2_UNORM, BC2_UNORM_SRGB
        76..=78 => DdsCompression::Bc3, // BC3_TYPELESS, BC3_UNORM, BC3_UNORM_SRGB
        79..=81 => DdsCompression::Bc4, // BC4_TYPELESS, BC4_UNORM, BC4_SNORM
        82..=84 => DdsCompression::Bc5, // BC5_TYPELESS, BC5_UNORM, BC5_SNORM
        94..=96 => DdsCompression::Bc6h, // BC6H_TYPELESS, BC6H_UF16, BC6H_SF16
        97..=99 => DdsCompression::Bc7, // BC7_TYPELESS, BC7_UNORM, BC7_UNORM_SRGB
        _ => DdsCompression::Unknown,
    }
}
