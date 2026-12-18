#[cfg(test)]
use imagesize::{blob_size, image_type, size, ImageType};
use std::fs;

#[test]
#[cfg(feature = "pvrtc")]
fn pvrtc_format_detection() {
    let data = fs::read("tests/images/pvrtc/64x64.pvr").expect("Failed to read PVRTC test file");

    match image_type(&data) {
        Ok(ImageType::Pvrtc(_)) => (),
        _ => panic!("PVRTC format not detected correctly"),
    }
}

#[test]
#[cfg(feature = "pvrtc")]
fn pvrtc_size_reading_64x64() {
    let data = fs::read("tests/images/pvrtc/64x64.pvr").expect("Failed to read PVRTC test file");

    let img_size = blob_size(&data).unwrap();
    assert_eq!(img_size.width, 64);
    assert_eq!(img_size.height, 64);
}

#[test]
#[cfg(feature = "pvrtc")]
fn pvrtc_size_reading_128x256() {
    let data = fs::read("tests/images/pvrtc/128x256.pvr").expect("Failed to read PVRTC test file");

    let img_size = blob_size(&data).unwrap();
    assert_eq!(img_size.width, 128);
    assert_eq!(img_size.height, 256);
}

#[test]
#[cfg(feature = "pvrtc")]
fn pvrtc_size_function() {
    let img_size = size("tests/images/pvrtc/64x64.pvr").expect("Failed to get PVRTC image size");
    assert_eq!(img_size.width, 64);
    assert_eq!(img_size.height, 64);
}

#[cfg(feature = "pvrtc")]
fn pvr_v3_header(pixel_format: u64, big_endian: bool) -> Vec<u8> {
    let u32_bytes = |v: u32| {
        if big_endian {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };

    let mut data = u32_bytes(0x03525650).to_vec(); // Version
    data.extend_from_slice(&u32_bytes(0)); // Flags
    if big_endian {
        data.extend_from_slice(&pixel_format.to_be_bytes());
    } else {
        data.extend_from_slice(&pixel_format.to_le_bytes());
    }

    // Color space, channel type, height, width, depth, surfaces, faces, MIP maps, metadata size
    for field in [0, 0, 128, 256, 1, 1, 1, 1, 0] {
        data.extend_from_slice(&u32_bytes(field));
    }
    assert_eq!(data.len(), 52);
    data
}

#[test]
#[cfg(feature = "pvrtc")]
fn pvr_v3_either_byte_order() {
    use imagesize::{ImageSize, PvrtcCompression};

    for big_endian in [false, true] {
        for (pixel_format, compression) in [
            (2, PvrtcCompression::Pvrtc4BppRgb),
            (22, PvrtcCompression::Etc2Rgb),
        ] {
            let data = pvr_v3_header(pixel_format, big_endian);
            assert_eq!(
                image_type(&data).unwrap(),
                ImageType::Pvrtc(compression),
                "pixel format {pixel_format}, big endian {big_endian}"
            );
            assert_eq!(
                blob_size(&data).unwrap(),
                ImageSize {
                    width: 256,
                    height: 128
                },
                "pixel format {pixel_format}, big endian {big_endian}"
            );
        }
    }
}

#[test]
#[cfg(feature = "pvrtc")]
fn pvr_v3_pixel_formats() {
    use imagesize::{CompressionFamily, PvrtcCompression};

    let cases = [
        (
            0,
            PvrtcCompression::Pvrtc2BppRgb,
            Some(CompressionFamily::Pvrtc),
        ),
        (
            4,
            PvrtcCompression::PvrtcII2Bpp,
            Some(CompressionFamily::Pvrtc),
        ),
        (
            5,
            PvrtcCompression::PvrtcII4Bpp,
            Some(CompressionFamily::Pvrtc),
        ),
        (6, PvrtcCompression::Etc1, Some(CompressionFamily::Etc)),
        (
            7,
            PvrtcCompression::Bc1,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            8,
            PvrtcCompression::Bc2,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            9,
            PvrtcCompression::Bc2,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            10,
            PvrtcCompression::Bc3,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            11,
            PvrtcCompression::Bc3,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            12,
            PvrtcCompression::Bc4,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            13,
            PvrtcCompression::Bc5,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            14,
            PvrtcCompression::Bc6h,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            15,
            PvrtcCompression::Bc7,
            Some(CompressionFamily::BlockCompression),
        ),
        (
            16,
            PvrtcCompression::Uncompressed,
            Some(CompressionFamily::Uncompressed),
        ),
        (
            21,
            PvrtcCompression::Uncompressed,
            Some(CompressionFamily::Uncompressed),
        ),
        (26, PvrtcCompression::EacRg11, Some(CompressionFamily::Eac)),
        (27, PvrtcCompression::Astc, Some(CompressionFamily::Astc)),
        (50, PvrtcCompression::Astc, Some(CompressionFamily::Astc)),
        (51, PvrtcCompression::BasisUEtc1s, None),
        (52, PvrtcCompression::BasisUUastc, None),
        (
            54,
            PvrtcCompression::Uncompressed,
            Some(CompressionFamily::Uncompressed),
        ),
        (55, PvrtcCompression::Unknown, None),
        // 'r','g','b','a' channel names with 8 bits each
        (
            u64::from_le_bytes(*b"rgba\x08\x08\x08\x08"),
            PvrtcCompression::Uncompressed,
            Some(CompressionFamily::Uncompressed),
        ),
    ];

    for big_endian in [false, true] {
        for (pixel_format, compression, family) in cases {
            let image_type = image_type(&pvr_v3_header(pixel_format, big_endian)).unwrap();
            assert_eq!(
                image_type,
                ImageType::Pvrtc(compression),
                "pixel format {pixel_format}, big endian {big_endian}"
            );
            assert_eq!(
                image_type.compression_family(),
                family,
                "pixel format {pixel_format}"
            );
        }
    }
}
