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

#[test]
#[cfg(feature = "heif")]
fn heic_odd_size() {
    // Encoded as 64x64 with a clap box that crops it to 17x9
    let dim = size("tests/images/heic/odd_size.heic").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 17,
            height: 9
        }
    );
}

#[cfg(feature = "heif")]
fn mp4_box(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut data = (8 + body.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(tag);
    data.extend_from_slice(body);
    data
}

#[cfg(feature = "heif")]
fn u32_box(tag: &[u8; 4], values: &[u32]) -> Vec<u8> {
    let body: Vec<u8> = values.iter().flat_map(|v| v.to_be_bytes()).collect();
    mp4_box(tag, &body)
}

#[cfg(feature = "heif")]
fn ispe(width: u32, height: u32) -> Vec<u8> {
    u32_box(b"ispe", &[0, width, height])
}

#[cfg(feature = "heif")]
fn clap(width: [u32; 2], height: [u32; 2]) -> Vec<u8> {
    let [width_n, width_d] = width;
    let [height_n, height_d] = height;
    u32_box(b"clap", &[width_n, width_d, height_n, height_d, 0, 1, 0, 1])
}

#[cfg(feature = "heif")]
fn irot(turns: u8) -> Vec<u8> {
    mp4_box(b"irot", &[turns])
}

/// An ipma box with one byte property indices. Items get the IDs 1, 2, ...
#[cfg(feature = "heif")]
fn ipma(items: &[&[u8]]) -> Vec<u8> {
    let mut body = vec![0; 4];
    body.extend_from_slice(&(items.len() as u32).to_be_bytes());
    for (i, properties) in items.iter().enumerate() {
        body.extend_from_slice(&(i as u16 + 1).to_be_bytes());
        body.push(properties.len() as u8);
        body.extend_from_slice(properties);
    }
    mp4_box(b"ipma", &body)
}

/// The size of a HEIC file with the given ipco children, followed by the given ipma boxes
#[cfg(feature = "heif")]
fn heic_size(properties: &[Vec<u8>], ipma: &[Vec<u8>]) -> (usize, usize) {
    let mut iprp = mp4_box(b"ipco", &properties.concat());
    iprp.extend(ipma.concat());
    let mut meta = vec![0; 4];
    meta.extend(mp4_box(b"iprp", &iprp));

    let mut data = mp4_box(b"ftyp", b"heic\0\0\0\0mif1heic");
    data.extend(mp4_box(b"meta", &meta));
    data.extend(mp4_box(b"mdat", &[]));

    let size = imagesize::blob_size(&data).unwrap();
    (size.width, size.height)
}

#[test]
#[cfg(feature = "heif")]
fn heic_clap_and_irot() {
    let properties = [ispe(302, 202), clap([301, 1], [201, 1]), irot(1), irot(2)];

    // The top bit marks a property as essential
    for (item, expected) in [
        (&[1][..], (302, 202)),
        (&[1, 0x82], (301, 201)),
        (&[1, 0x82, 0x83], (201, 301)),
        (&[1, 0x82, 0x84], (301, 201)),
        // Rotated first, so the crop is of the 202x302 image
        (&[1, 0x83, 0x82], (202, 201)),
        // 0 stands for no property, and 9 does not exist
        (&[1, 0, 9, 0x82], (301, 201)),
    ] {
        let ipma = ipma(&[item]);
        assert_eq!(heic_size(&properties, &[ipma]), expected, "{item:x?}");
    }
}

#[test]
#[cfg(feature = "heif")]
fn heic_clap_and_irot_of_other_item() {
    let properties = [
        ispe(300, 200),
        ispe(34, 24),
        clap([33, 1], [23, 1]),
        irot(1),
    ];

    let small_last = ipma(&[&[1], &[2, 0x83, 0x84]]);
    assert_eq!(heic_size(&properties, &[small_last]), (300, 200));

    let small_first = ipma(&[&[2, 0x83, 0x84], &[1]]);
    assert_eq!(heic_size(&properties, &[small_first]), (300, 200));

    let two_boxes = [ipma(&[&[2, 0x83]]), ipma(&[&[1, 0x84]])];
    assert_eq!(heic_size(&properties, &two_boxes), (200, 300));
}

#[test]
#[cfg(feature = "heif")]
fn heic_clap_values() {
    for (width, height, expected) in [
        ([602, 2], [402, 2], (301, 201)),
        // Not a whole number
        ([601, 2], [803, 4], (301, 201)),
        // Larger than the image
        ([400, 1], [201, 1], (302, 201)),
        // Not usable
        ([301, 0], [201, 1], (302, 202)),
        ([301, 1], [0, 1], (302, 202)),
    ] {
        let properties = [ispe(302, 202), clap(width, height)];
        let size = heic_size(&properties, &[ipma(&[&[1, 0x82]])]);
        assert_eq!(size, expected, "{width:?} {height:?}");
    }
}

#[test]
#[cfg(feature = "heif")]
fn heic_ipma_wide_fields() {
    // Version 1 has four byte item IDs, and flag 1 has two byte property indices
    let mut body = vec![1, 0, 0, 1];
    body.extend_from_slice(&1u32.to_be_bytes());
    body.extend_from_slice(&0x10000u32.to_be_bytes());
    body.extend_from_slice(&[3, 0, 130, 0x80, 131, 0x80, 132]);

    let mut properties = vec![mp4_box(b"free", &[]); 129];
    properties.extend([ispe(302, 202), clap([301, 1], [201, 1]), irot(3)]);

    let size = heic_size(&properties, &[mp4_box(b"ipma", &body)]);
    assert_eq!(size, (201, 301));
}

#[test]
#[cfg(feature = "heif")]
fn heic_without_usable_ipma() {
    let properties = [ispe(300, 200), irot(1)];
    assert_eq!(heic_size(&properties, &[]), (200, 300));

    // Says that there are more items than there are
    let mut broken = ipma(&[&[1]]);
    broken[15] = 2;
    assert_eq!(heic_size(&properties, &[broken]), (200, 300));
}
