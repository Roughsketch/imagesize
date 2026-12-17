#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "webp")]
fn webp_test() {
    let dim = size("tests/images/webp/test.webp").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 716,
            height: 716
        }
    );
}

#[test]
#[cfg(feature = "webp")]
fn riffx_webp_test() {
    let dim = size("tests/images/webp/riffx.webp").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 128,
            height: 128
        }
    );
}

#[test]
#[cfg(feature = "webp")]
fn webp_extended() {
    let dim = size("tests/images/webp/extended.16x32.webp").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 16,
            height: 32
        }
    );
}

#[test]
#[cfg(feature = "webp")]
fn webp_lossless() {
    let dim = size("tests/images/webp/lossless.16x32.webp").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 16,
            height: 32
        }
    );
}

#[test]
#[cfg(feature = "webp")]
fn webp_lossy() {
    let dim = size("tests/images/webp/lossy.16x32.webp").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 16,
            height: 32
        }
    );
}

#[test]
#[cfg(feature = "webp")]
fn webp_vp8_masks_scale_bits_and_validates_headers() {
    use imagesize::blob_size;

    // Valid VP8 header with non-zero scale bits (top 2 bits set) in width/height.
    let mut vp8 = Vec::new();
    vp8.extend_from_slice(b"RIFF\x16\x00\x00\x00WEBP");
    vp8.extend_from_slice(b"VP8 \x0a\x00\x00\x00");
    vp8.extend_from_slice(&[0x00, 0x00, 0x00]); // 3-byte frame tag
    vp8.extend_from_slice(&[0x9D, 0x01, 0x2A]); // VP8 start code
    vp8.extend_from_slice(&((1u16 << 14) | 320u16).to_le_bytes());
    vp8.extend_from_slice(&((3u16 << 14) | 240u16).to_le_bytes());
    assert_eq!(
        blob_size(&vp8).unwrap(),
        ImageSize {
            width: 320,
            height: 240
        }
    );

    // Invalid FourCC ending in ' ', 'L', or 'X' must be rejected.
    for bad_tag in [b"FOO ", b"FOOL", b"XXXX"] {
        let mut bad = vp8.clone();
        bad[12..16].copy_from_slice(bad_tag);
        assert!(blob_size(&bad).is_err(), "expected error for {bad_tag:?}");
    }

    // Corrupted VP8 start code must be rejected.
    let mut bad_start = vp8.clone();
    bad_start[0x17] = 0x00;
    assert!(blob_size(&bad_start).is_err());

    // Corrupted VP8L signature byte must be rejected.
    let mut bad_vp8l = Vec::new();
    bad_vp8l.extend_from_slice(b"RIFF\x11\x00\x00\x00WEBPVP8L\x05\x00\x00\x00");
    bad_vp8l.push(0x00); // should be 0x2F
    bad_vp8l.extend_from_slice(&0u32.to_le_bytes());
    assert!(blob_size(&bad_vp8l).is_err());
}
