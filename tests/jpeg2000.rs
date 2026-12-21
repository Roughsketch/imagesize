#![cfg(feature = "jpeg2000")]

use imagesize::{blob_size, image_type, size, ImageError, ImageSize, ImageType};

const EXPECTED: ImageSize = ImageSize {
    width: 37,
    height: 23,
};

// Generated with OpenJPEG 2.5.0 through Pillow.

#[test]
fn jpeg2000_jp2_test() {
    assert_eq!(size("tests/images/jpeg2000/test.jp2").unwrap(), EXPECTED);
}

#[test]
fn jpeg2000_codestream_test() {
    assert_eq!(size("tests/images/jpeg2000/test.j2k").unwrap(), EXPECTED);
}

#[test]
fn jpeg2000_codestream_offset_test() {
    // The image area starts at (5, 3) on a 42x26 reference grid.
    assert_eq!(size("tests/images/jpeg2000/offset.j2k").unwrap(), EXPECTED);
}

/// A box with a 4 byte length (T.800 I.4).
fn jp2_box(box_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut bytes = u32::try_from(data.len() + 8)
        .unwrap()
        .to_be_bytes()
        .to_vec();
    bytes.extend_from_slice(box_type);
    bytes.extend_from_slice(data);
    bytes
}

/// The signature box, then a File Type box with `brand` and `compatible` brands.
fn start(brand: &[u8; 4], compatible: &[&[u8; 4]]) -> Vec<u8> {
    let mut ftyp = brand.to_vec();
    ftyp.extend_from_slice(&[0; 4]);
    for brand in compatible {
        ftyp.extend_from_slice(*brand);
    }
    let mut bytes = b"\x00\x00\x00\x0CjP  \x0D\x0A\x87\x0A".to_vec();
    bytes.extend_from_slice(&jp2_box(b"ftyp", &ftyp));
    bytes
}

/// A JP2 Header box holding an Image Header box.
fn jp2h(height: u32, width: u32) -> Vec<u8> {
    let mut ihdr = height.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&[0, 3, 7, 7, 0, 0]);
    let mut contents = jp2_box(b"ihdr", &ihdr);
    contents.extend_from_slice(&jp2_box(b"colr", &[1, 0, 0, 0, 0, 0, 16]));
    jp2_box(b"jp2h", &contents)
}

/// The start of a codestream: SOC, then SIZ up to the image offset.
fn codestream(grid: (u32, u32), offset: (u32, u32)) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0x4F, 0xFF, 0x51, 0, 47, 0, 0];
    for value in [grid.0, grid.1, offset.0, offset.1, 64, 64, 0, 0] {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.extend_from_slice(&[0, 3, 7, 1, 1, 7, 1, 1, 7, 1, 1]);
    bytes
}

#[test]
fn jpeg2000_brands() {
    // JPH (T.814) and JPX (T.801) use JP2 Header boxes too, and other brands
    // are accepted when they list a JP2 compatible brand.
    for (brand, compatible) in [
        (b"jph ", &[b"jph "][..]),
        (b"jpx ", &[b"jpx ", b"jpxb"]),
        (b"abcd", &[b"abcd", b"jp2 "]),
    ] {
        let data = [start(brand, compatible), jp2h(23, 37)].concat();
        assert_eq!(image_type(&data).unwrap(), ImageType::Jpeg2000);
        assert_eq!(blob_size(&data).unwrap(), EXPECTED);
    }
}

#[test]
fn jpeg2000_motion_is_not_an_image() {
    // Motion JPEG 2000 starts with the same signature.
    let data = [start(b"mjp2", &[b"mjp2"]), jp2h(23, 37)].concat();
    assert_ne!(image_type(&data).ok(), Some(ImageType::Jpeg2000));
}

#[test]
fn jpeg2000_header_after_other_boxes() {
    let data = [
        start(b"jpx ", &[b"jp2 ", b"jpx "]),
        jp2_box(b"rreq", &[1, 0, 0]),
        jp2_box(b"xml ", b"<x/>"),
        jp2h(23, 37),
    ]
    .concat();
    assert_eq!(blob_size(&data).unwrap(), EXPECTED);
}

#[test]
fn jpeg2000_uses_codestream_without_header() {
    // JPX makes the JP2 Header box optional.
    let jp2c = jp2_box(b"jp2c", &codestream((42, 26), (5, 3)));
    let data = [start(b"jpx ", &[b"jpx "]), jp2c.clone()].concat();
    assert_eq!(blob_size(&data).unwrap(), EXPECTED);

    // So is a JP2 Header box without a usable Image Header box first.
    let mut zero = jp2h(0, 37);
    let mut other = jp2h(23, 37);
    other[12..16].copy_from_slice(b"ihdi");
    for header in [&mut zero, &mut other] {
        let data = [start(b"jp2 ", &[b"jp2 "]), header.clone(), jp2c.clone()].concat();
        assert_eq!(blob_size(&data).unwrap(), EXPECTED);
    }
}

#[test]
fn jpeg2000_box_lengths() {
    // A length of 1 means an 8 byte XLBox follows the type.
    let mut xml = 1u32.to_be_bytes().to_vec();
    xml.extend_from_slice(b"xml ");
    xml.extend_from_slice(&20u64.to_be_bytes());
    xml.extend_from_slice(b"<x/>");
    let data = [start(b"jp2 ", &[b"jp2 "]), xml, jp2h(23, 37)].concat();
    assert_eq!(blob_size(&data).unwrap(), EXPECTED);

    // A length of 0 means the box runs to the end of the file.
    let mut jp2c = 0u32.to_be_bytes().to_vec();
    jp2c.extend_from_slice(b"jp2c");
    jp2c.extend_from_slice(&codestream((37, 23), (0, 0)));
    let data = [start(b"jp2 ", &[b"jp2 "]), jp2c].concat();
    assert_eq!(blob_size(&data).unwrap(), EXPECTED);

    // A length shorter than the box header is invalid.
    let mut data = start(b"jp2 ", &[b"jp2 "]);
    data.extend_from_slice(&[0, 0, 0, 4, b'x', b'm', b'l', b' ']);
    assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
}

#[test]
fn jpeg2000_without_size_is_corrupt() {
    let data = [start(b"jp2 ", &[b"jp2 "]), jp2_box(b"xml ", b"<x/>")].concat();
    assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
}

#[test]
fn jpeg2000_empty_image_area_is_corrupt() {
    // The offset must be inside the reference grid.
    for offset in [(37, 0), (0, 23), (38, 0)] {
        let data = codestream((37, 23), offset);
        assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
    }
}
