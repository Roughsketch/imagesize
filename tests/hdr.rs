#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "hdr")]
fn hdr_test() {
    let dim = size("tests/images/hdr/test.hdr").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 100,
            height: 67
        }
    );
}

#[test]
#[cfg(feature = "hdr")]
fn hdr_orientations_read_width_from_x() {
    use imagesize::blob_size;

    // The number after X is the width and the number after Y the height, whatever the order
    let orientations = [
        "-Y 50 +X 100",
        "-Y 50 -X 100",
        "+Y 50 -X 100",
        "+Y 50 +X 100",
        "+X 100 -Y 50",
        "-X 100 -Y 50",
        "-X 100 +Y 50",
        "+X 100 +Y 50",
    ];

    for resolution in orientations {
        let data = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n{resolution}\n");
        assert_eq!(
            blob_size(data.as_bytes()).unwrap(),
            ImageSize {
                width: 100,
                height: 50
            },
            "{resolution}"
        );
    }
}

#[test]
#[cfg(feature = "hdr")]
fn hdr_rejects_malformed_resolution() {
    use imagesize::blob_size;

    for resolution in ["-Y 50 -Y 100", "-Y 50 +Z 100", "-Y 50 +X", "-Y 50 +X 100 7"] {
        let data = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n{resolution}\n");
        assert!(blob_size(data.as_bytes()).is_err(), "{resolution}");
    }
}

#[test]
#[cfg(feature = "hdr")]
fn hdr_resolution_must_follow_the_header() {
    use imagesize::blob_size;

    // The resolution line comes right after the blank line ending the header; a
    // resolution-like line further on is pixel data, not the dimensions
    let data = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\nnot a resolution\n-Y 50 +X 100\n";
    assert!(blob_size(data).is_err());
}
