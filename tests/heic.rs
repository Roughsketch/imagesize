#[cfg(test)]
use imagesize::{image_type, size, Compression, ImageSize, ImageType};

#[test]
#[cfg(feature = "heif")]
fn heic_test() {
    let dim = size("tests/images/heic/heic.heic").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 2448,
            height: 3264
        }
    );
}

#[test]
#[cfg(feature = "heif")]
fn heic_multi_picks_largest() {
    let dim = size("tests/images/heic/heic.heic").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 2448,
            height: 3264
        }
    );
}

#[test]
#[cfg(feature = "heif")]
fn heic_type() {
    use std::{fs::File, io::Read};

    let mut f = File::open("tests/images/heic/heic.heic").unwrap();
    let mut buf = vec![];
    f.read_to_end(&mut buf).unwrap();

    let ty = image_type(&buf).unwrap();
    assert_eq!(ty, ImageType::Heif(Compression::Hevc));
}

#[test]
#[cfg(feature = "heif")]
fn heic_msf1_type() {
    use std::{fs::File, io::Read};

    let mut f = File::open("tests/images/heic/heic_msf1.heic").unwrap();
    let mut buf = vec![];
    f.read_to_end(&mut buf).unwrap();

    let ty = image_type(&buf).unwrap();
    assert_eq!(ty, ImageType::Heif(Compression::Hevc));
}

/// An `ftyp` box with the given major and compatible brands, followed by an empty `mdat`
#[cfg(feature = "heif")]
fn ftyp(major: &[u8; 4], compatible: &[&[u8; 4]]) -> Vec<u8> {
    let size = 16 + 4 * compatible.len() as u32;
    let mut data = size.to_be_bytes().to_vec();
    data.extend_from_slice(b"ftyp");
    data.extend_from_slice(major);
    data.extend_from_slice(&0u32.to_be_bytes()); // Minor version
    for brand in compatible {
        data.extend_from_slice(*brand);
    }
    data.extend_from_slice(&8u32.to_be_bytes());
    data.extend_from_slice(b"mdat");
    data
}

#[test]
#[cfg(feature = "heif")]
fn mp4_and_mov_are_not_heif() {
    for data in [
        ftyp(b"isom", &[b"isom", b"iso2", b"avc1", b"mp41"]),
        ftyp(b"mp42", &[b"mp42", b"mp41"]),
        ftyp(b"qt  ", &[b"qt  "]),
        ftyp(b"M4V ", &[b"M4V ", b"M4A ", b"mp42", b"isom"]),
    ] {
        let detected = image_type(&data);
        assert!(
            !matches!(detected, Ok(ImageType::Heif(_))),
            "{:?} detected as {detected:?}",
            &data[8..12]
        );
    }
}

#[test]
#[cfg(feature = "heif")]
fn heif_brands_anywhere_in_ftyp() {
    let cases = [
        // Codec brand after other compatible brands
        (
            ftyp(b"mif1", &[b"mif1", b"iso8", b"miaf", b"heic"]),
            Compression::Hevc,
        ),
        (
            ftyp(b"mif1", &[b"miaf", b"MA1B", b"avif"]),
            Compression::Av1,
        ),
        // Major brand that is not HEIF, with HEIF compatible brands
        (
            ftyp(b"isom", &[b"isom", b"mif1", b"heic"]),
            Compression::Hevc,
        ),
        (ftyp(b"isom", &[b"isom", b"mif1"]), Compression::Unknown),
        // Structural brand alone, no codec brand
        (ftyp(b"mif1", &[b"mif1"]), Compression::Unknown),
    ];

    for (data, compression) in cases {
        assert_eq!(
            image_type(&data).unwrap(),
            ImageType::Heif(compression),
            "{data:?}"
        );
    }
}
