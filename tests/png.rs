#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "png")]
fn apng_test() {
    let dim = size("tests/images/png/test.apng").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 100,
            height: 100
        }
    );
}

#[test]
#[cfg(feature = "png")]
fn png_test() {
    let dim = size("tests/images/png/test.png").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 690,
            height: 298
        }
    );
}

#[test]
#[cfg(feature = "png")]
fn cgbi_test() {
    // Apple's iOS-optimised PNG, with a CgBI chunk before IHDR
    let dim = size("tests/images/png/cgbi.png").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 180,
            height: 180
        }
    );
}

#[test]
#[cfg(feature = "png")]
fn missing_ihdr_is_an_error() {
    use imagesize::blob_size;

    // A gAMA chunk where IHDR must be, padded so its data looks like dimensions
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.extend_from_slice(&4u32.to_be_bytes());
    data.extend_from_slice(b"gAMA\x00\x00\xb1\x8f\x0b\xfc\x61\x05\x00\x00\x00\x10");
    assert!(blob_size(&data).is_err());
}
