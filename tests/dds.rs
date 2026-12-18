#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "dds")]
fn dds_test() {
    let dim = size("tests/images/dds/test.dds").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 100,
            height: 67
        }
    );
}

/// A 64x64 DDS header with the given pixel format flags, FourCC and RGB bit count,
/// followed by a DX10 extended header carrying `dxgi_format`
#[cfg(feature = "dds")]
fn dds_header(flags: u32, fourcc: &[u8; 4], rgb_bit_count: u32, dxgi_format: u32) -> Vec<u8> {
    let mut data = vec![0u8; 148];
    data[..4].copy_from_slice(b"DDS ");
    data[4..8].copy_from_slice(&124u32.to_le_bytes());
    data[12..16].copy_from_slice(&64u32.to_le_bytes()); // Height
    data[16..20].copy_from_slice(&64u32.to_le_bytes()); // Width
    data[76..80].copy_from_slice(&32u32.to_le_bytes()); // Pixel format size
    data[80..84].copy_from_slice(&flags.to_le_bytes());
    data[84..88].copy_from_slice(fourcc);
    data[88..92].copy_from_slice(&rgb_bit_count.to_le_bytes());
    data[128..132].copy_from_slice(&dxgi_format.to_le_bytes());
    data
}

#[cfg(feature = "dds")]
const DDPF_FOURCC: u32 = 0x4;

#[test]
#[cfg(feature = "dds")]
fn dds_dx10_block_compressed_formats() {
    use imagesize::{image_type, DdsCompression, ImageType};

    let formats = [
        (70..=72, DdsCompression::Bc1),
        (73..=75, DdsCompression::Bc2),
        (76..=78, DdsCompression::Bc3),
        (79..=81, DdsCompression::Bc4),
        (82..=84, DdsCompression::Bc5),
        (94..=96, DdsCompression::Bc6h),
        (97..=99, DdsCompression::Bc7),
        // R8G8B8A8_UNORM and B8G8R8A8_UNORM are not block compressed
        (28..=28, DdsCompression::Unknown),
        (87..=87, DdsCompression::Unknown),
    ];

    for (dxgi_formats, expected) in formats {
        for dxgi_format in dxgi_formats {
            let data = dds_header(DDPF_FOURCC, b"DX10", 0, dxgi_format);
            assert_eq!(
                image_type(&data).unwrap(),
                ImageType::Dds(expected),
                "DXGI format {dxgi_format}"
            );
        }
    }
}

#[test]
#[cfg(feature = "dds")]
fn dds_pixel_format_flags_and_fourccs() {
    use imagesize::{image_type, DdsCompression, ImageType};

    const DDPF_ALPHAPIXELS: u32 = 0x1;
    const DDPF_RGB: u32 = 0x40;
    const DDPF_LUMINANCE: u32 = 0x20000;

    let cases = [
        // Premultiplied alpha variants of DXT3 and DXT5
        (DDPF_FOURCC, b"DXT2", 0, DdsCompression::Bc2),
        (DDPF_FOURCC, b"DXT4", 0, DdsCompression::Bc3),
        (
            DDPF_RGB | DDPF_ALPHAPIXELS,
            b"\0\0\0\0",
            32,
            DdsCompression::Rgba32,
        ),
        (DDPF_RGB, b"\0\0\0\0", 24, DdsCompression::Rgb24),
        // 32 bits that are not RGB (e.g. two 16-bit luminance channels)
        (DDPF_LUMINANCE, b"\0\0\0\0", 32, DdsCompression::Unknown),
        // A FourCC without its flag is still used
        (0, b"DXT1", 0, DdsCompression::Bc1),
    ];

    for (flags, fourcc, rgb_bit_count, expected) in cases {
        let data = dds_header(flags, fourcc, rgb_bit_count, 0);
        assert_eq!(
            image_type(&data).unwrap(),
            ImageType::Dds(expected),
            "flags {flags:#x}, FourCC {:?}, {rgb_bit_count} bits",
            String::from_utf8_lossy(fourcc)
        );
    }
}
