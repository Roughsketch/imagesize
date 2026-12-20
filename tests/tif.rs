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

/// A value in a test IFD entry
#[cfg(feature = "tiff")]
#[derive(Clone, Copy)]
enum Value {
    Long(u32),
    /// The offset of another IFD, by index
    Ifd(usize),
    /// An array of IFD offsets stored after the IFDs, as IFD type entries
    IfdArray(&'static [usize]),
}

/// A little-endian TIFF with the given IFDs, laid out in order after the header.
/// Each IFD has (tag, value) entries and the index of its next IFD. The first is IFD0.
#[cfg(feature = "tiff")]
type TestIfd<'a> = (&'a [(u16, Value)], Option<usize>);

#[cfg(feature = "tiff")]
fn tiff_with_ifds(ifds: &[TestIfd]) -> Vec<u8> {
    const LONG: u16 = 4;
    const IFD: u16 = 13;

    let mut offsets = Vec::new();
    let mut position = 8u32;
    for (entries, _) in ifds {
        offsets.push(position);
        position += 2 + 12 * entries.len() as u32 + 4;
    }

    let mut data = b"II*\0".to_vec();
    data.extend_from_slice(&offsets[0].to_le_bytes());
    let mut arrays = Vec::new();

    for (entries, next) in ifds {
        data.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for (tag, value) in *entries {
            let (kind, count, field) = match value {
                Value::Long(v) => (LONG, 1, *v),
                Value::Ifd(index) => (IFD, 1, offsets[*index]),
                Value::IfdArray(indexes) => {
                    let array_offset = position + 4 * arrays.len() as u32;
                    arrays.extend(indexes.iter().map(|&index| offsets[index]));
                    (IFD, indexes.len() as u32, array_offset)
                }
            };
            data.extend_from_slice(&tag.to_le_bytes());
            data.extend_from_slice(&kind.to_le_bytes());
            data.extend_from_slice(&count.to_le_bytes());
            data.extend_from_slice(&field.to_le_bytes());
        }
        let next = next.map_or(0, |index| offsets[index]);
        data.extend_from_slice(&next.to_le_bytes());
    }

    for offset in arrays {
        data.extend_from_slice(&offset.to_le_bytes());
    }
    data
}

#[cfg(feature = "tiff")]
const NEW_SUBFILE_TYPE: u16 = 0xFE;
#[cfg(feature = "tiff")]
const WIDTH: u16 = 0x100;
#[cfg(feature = "tiff")]
const HEIGHT: u16 = 0x101;
#[cfg(feature = "tiff")]
const SUB_IFDS: u16 = 0x14A;

#[cfg(feature = "tiff")]
fn tiff_size(data: &[u8]) -> (usize, usize) {
    let size = imagesize::blob_size(data).unwrap();
    (size.width, size.height)
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_reduced_first_ifd_uses_sub_ifd() {
    use Value::*;

    // IFD0 is a preview, the main image is in a SubIFD (Common in DNG files)
    let data = tiff_with_ifds(&[
        (
            &[
                (NEW_SUBFILE_TYPE, Long(1)),
                (WIDTH, Long(256)),
                (HEIGHT, Long(171)),
                (SUB_IFDS, Ifd(1)),
            ],
            None,
        ),
        (
            &[
                (NEW_SUBFILE_TYPE, Long(0)),
                (WIDTH, Long(5760)),
                (HEIGHT, Long(3840)),
            ],
            None,
        ),
    ]);
    assert_eq!(tiff_size(&data), (5760, 3840));
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_skips_reduced_and_mask_sub_ifds() {
    use Value::*;

    // More SubIFD offsets than fit in the entry, so they are stored as an array
    let data = tiff_with_ifds(&[
        (
            &[
                (NEW_SUBFILE_TYPE, Long(1)),
                (WIDTH, Long(256)),
                (HEIGHT, Long(171)),
                (SUB_IFDS, IfdArray(&[1, 2, 3])),
            ],
            None,
        ),
        // Reduced resolution
        (
            &[
                (NEW_SUBFILE_TYPE, Long(1)),
                (WIDTH, Long(1024)),
                (HEIGHT, Long(683)),
            ],
            None,
        ),
        // Transparency mask
        (
            &[
                (NEW_SUBFILE_TYPE, Long(4)),
                (WIDTH, Long(6000)),
                (HEIGHT, Long(4000)),
            ],
            None,
        ),
        (&[(WIDTH, Long(5760)), (HEIGHT, Long(3840))], None),
    ]);
    assert_eq!(tiff_size(&data), (5760, 3840));
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_reduced_first_ifd_uses_next_ifd() {
    use Value::*;

    let data = tiff_with_ifds(&[
        (
            &[
                (NEW_SUBFILE_TYPE, Long(1)),
                (WIDTH, Long(160)),
                (HEIGHT, Long(120)),
            ],
            Some(1),
        ),
        (&[(WIDTH, Long(1600)), (HEIGHT, Long(1200))], None),
    ]);
    assert_eq!(tiff_size(&data), (1600, 1200));
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_main_first_ifd_ignores_sub_ifds() {
    use Value::*;

    // A first IFD that is not reduced is used as before, even with larger SubIFDs
    let data = tiff_with_ifds(&[
        (
            &[
                (NEW_SUBFILE_TYPE, Long(0)),
                (WIDTH, Long(800)),
                (HEIGHT, Long(600)),
                (SUB_IFDS, Ifd(1)),
            ],
            None,
        ),
        (&[(WIDTH, Long(5760)), (HEIGHT, Long(3840))], None),
    ]);
    assert_eq!(tiff_size(&data), (800, 600));
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_only_reduced_ifds_keeps_first_size() {
    use Value::*;

    // No main image anywhere, and the IFD chain loops back on itself
    let data = tiff_with_ifds(&[
        (
            &[
                (NEW_SUBFILE_TYPE, Long(1)),
                (WIDTH, Long(160)),
                (HEIGHT, Long(120)),
                (SUB_IFDS, Ifd(1)),
            ],
            Some(1),
        ),
        (
            &[
                (NEW_SUBFILE_TYPE, Long(1)),
                (WIDTH, Long(320)),
                (HEIGHT, Long(240)),
                (SUB_IFDS, Ifd(0)),
            ],
            Some(0),
        ),
    ]);
    assert_eq!(tiff_size(&data), (160, 120));
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_broken_sub_ifd_keeps_first_size() {
    use Value::*;

    // A SubIFD offset past the end of the file falls back to the first IFD
    let mut data = tiff_with_ifds(&[(
        &[
            (NEW_SUBFILE_TYPE, Long(1)),
            (WIDTH, Long(160)),
            (HEIGHT, Long(120)),
            (SUB_IFDS, Long(0x7FFF_FFFF)),
        ],
        None,
    )]);
    // Make the SubIFDs entry an IFD type entry pointing past the end
    let entry = 8 + 2 + 12 * 3;
    data[entry + 2..entry + 4].copy_from_slice(&13u16.to_le_bytes());
    assert_eq!(tiff_size(&data), (160, 120));
}

#[test]
#[cfg(feature = "tiff")]
fn tiff_unsorted_reduced_ifd_uses_sub_ifd() {
    use Value::*;

    // Entries out of tag order: NewSubfileType comes after the dimensions
    let data = tiff_with_ifds(&[
        (
            &[
                (WIDTH, Long(256)),
                (HEIGHT, Long(171)),
                (NEW_SUBFILE_TYPE, Long(1)),
                (SUB_IFDS, Ifd(1)),
            ],
            None,
        ),
        (&[(WIDTH, Long(5760)), (HEIGHT, Long(3840))], None),
    ]);
    assert_eq!(tiff_size(&data), (5760, 3840));
}
