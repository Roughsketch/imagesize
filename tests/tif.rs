#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "tiff")]
fn tiff_test() {
    let dim = size("tests/images/tif/test.tif").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 1419,
            height: 1001
        }
    );
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_test_16bit_size() {
    let dim = size("tests/images/tif/test_16.tif").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 256,
            height: 256
        }
    );
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_test_bigtiff() {
    let dim = size("tests/images/tif/test_bif.tif").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 1,
            height: 1,
        }
    );
}

/// A little-endian TIFF whose first IFD holds the given (tag, type, value) entries
#[cfg(feature = "tiff")]
fn tiff_with_entries(entries: &[(u16, u16, u32)]) -> Vec<u8> {
    let mut data = b"II*\0".to_vec();
    data.extend_from_slice(&8u32.to_le_bytes()); // First IFD offset
    data.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (tag, kind, value) in entries {
        data.extend_from_slice(&tag.to_le_bytes());
        data.extend_from_slice(&kind.to_le_bytes());
        data.extend_from_slice(&1u32.to_le_bytes()); // Count
        data.extend_from_slice(&value.to_le_bytes());
    }
    data.extend_from_slice(&0u32.to_le_bytes()); // No next IFD
    data
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_unusable_entry_keeps_earlier_dimension() {
    use imagesize::blob_size;

    const ASCII: u16 = 2;
    const SHORT: u16 = 3;
    const LONG: u16 = 4;

    // A repeated width with a type that cannot hold it must not discard the first
    let data = tiff_with_entries(&[(0x100, LONG, 300), (0x100, ASCII, 0), (0x101, SHORT, 200)]);
    assert_eq!(
        blob_size(&data).unwrap(),
        ImageSize {
            width: 300,
            height: 200
        }
    );
}

#[test]
#[cfg(feature = "tiff")]
fn bigtiff_long8_dimensions() {
    use imagesize::blob_size;

    const LONG8: u16 = 16;

    let mut data = b"II+\0".to_vec();
    data.extend_from_slice(&8u16.to_le_bytes()); // Offset size
    data.extend_from_slice(&0u16.to_le_bytes());
    data.extend_from_slice(&16u64.to_le_bytes()); // First IFD offset
    data.extend_from_slice(&2u64.to_le_bytes()); // Entry count
    for (tag, value) in [(0x100u16, 70_000u64), (0x101, 80_000)] {
        data.extend_from_slice(&tag.to_le_bytes());
        data.extend_from_slice(&LONG8.to_le_bytes());
        data.extend_from_slice(&1u64.to_le_bytes()); // Count
        data.extend_from_slice(&value.to_le_bytes());
    }
    data.extend_from_slice(&0u64.to_le_bytes()); // No next IFD

    assert_eq!(
        blob_size(&data).unwrap(),
        ImageSize {
            width: 70_000,
            height: 80_000
        }
    );
}
