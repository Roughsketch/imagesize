#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "exr")]
fn exr_test() {
    let dim = size("tests/images/exr/test.exr").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 100,
            height: 100
        }
    );
}

#[cfg(feature = "exr")]
fn exr_with_attribute(name: &str, kind: &str, long_names: bool) -> Vec<u8> {
    let flags: u32 = if long_names { 0x400 } else { 0 };
    let mut data = vec![0x76, 0x2f, 0x31, 0x01];
    data.extend_from_slice(&(2 | flags).to_le_bytes());

    for text in [name, kind] {
        data.extend_from_slice(text.as_bytes());
        data.push(0);
    }
    data.extend_from_slice(&4u32.to_le_bytes());
    data.extend_from_slice(&[0; 4]);

    data.extend_from_slice(b"dataWindow\0box2i\0");
    data.extend_from_slice(&16u32.to_le_bytes());
    for value in [0i32, 0, 99, 49] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    data.push(0); // End of header
    data
}

#[test]
#[cfg(feature = "exr")]
fn exr_attribute_names_up_to_the_limit() {
    use imagesize::blob_size;

    let expected = ImageSize {
        width: 100,
        height: 50,
    };
    let name = |len: usize| "a".repeat(len);

    // Names (and type names) may be up to 31 bytes, or 255 with long names
    for (name, kind, long_names) in [
        (name(31), "int".to_string(), false),
        (name(1), name(31), false),
        (name(255), "int".to_string(), true),
        (name(1), name(255), true),
    ] {
        let data = exr_with_attribute(&name, &kind, long_names);
        assert_eq!(
            blob_size(&data).unwrap(),
            expected,
            "name {} / type {} bytes, long names {long_names}",
            name.len(),
            kind.len()
        );
    }

    // One byte over the limit is rejected
    for (len, long_names) in [(32, false), (256, true)] {
        let data = exr_with_attribute(&name(len), "int", long_names);
        assert!(blob_size(&data).is_err(), "{len} byte name accepted");
    }
}
