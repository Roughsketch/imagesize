#[cfg(test)]
use imagesize::{blob_size, image_type, ImageSize, ImageType};

/// Builds a CUR directory with one 16-byte entry per `(width, height)`.
/// Only the directory is needed to read dimensions.
#[cfg(feature = "cur")]
fn cur(entries: &[(u8, u8)]) -> Vec<u8> {
    let mut data = vec![0, 0, 2, 0];
    data.extend_from_slice(&u16::try_from(entries.len()).unwrap().to_le_bytes());
    for &(width, height) in entries {
        // Width, height, color count, reserved, hotspot x, hotspot y, size, offset.
        data.extend_from_slice(&[width, height, 0, 0, 3, 0, 5, 0]);
        data.extend_from_slice(&[0; 8]);
    }
    data
}

#[test]
#[cfg(feature = "cur")]
fn cur_test() {
    let data = cur(&[(32, 32)]);
    assert_eq!(image_type(&data).unwrap(), ImageType::Cur);
    assert_eq!(
        blob_size(&data).unwrap(),
        ImageSize {
            width: 32,
            height: 32
        }
    );
}

#[test]
#[cfg(feature = "cur")]
fn cur_multiple_and_256_test() {
    // A byte value of 0 means 256, as in ICO.
    let data = cur(&[(16, 16), (0, 0), (48, 48)]);
    assert_eq!(
        blob_size(&data).unwrap(),
        ImageSize {
            width: 256,
            height: 256
        }
    );
}

#[test]
#[cfg(feature = "cur")]
fn cur_rejects_tga_like_header() {
    // Uncompressed truecolor TGA starts with 00 00 02 00, then zero colormap fields.
    let mut data = cur(&[(32, 32)]);
    data[4] = 0;
    assert_ne!(image_type(&data).ok(), Some(ImageType::Cur));

    // A non-zero reserved byte in the first entry is not a CUR either.
    let mut data = cur(&[(32, 32)]);
    data[9] = 1;
    assert_ne!(image_type(&data).ok(), Some(ImageType::Cur));
}

#[test]
#[cfg(all(feature = "cur", feature = "tga"))]
fn tga_with_cur_magic_is_still_tga() {
    let data = include_bytes!("images/tga/test.tga");
    assert_eq!(&data[..4], &[0, 0, 2, 0]);
    assert_eq!(image_type(data).unwrap(), ImageType::Tga);
}
