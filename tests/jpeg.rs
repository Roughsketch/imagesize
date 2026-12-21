#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "jpeg")]
fn jpeg_test() {
    let dim = size("tests/images/jpg/test.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 690,
            height: 298
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn jpeg_extra_info_test() {
    let dim = size("tests/images/jpg/extra.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 1500,
            height: 844
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn issue_9_test() {
    let dim = size("tests/images/jpg/issue-9.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 1360,
            height: 1904
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn jpeg_ls_oversized_test() {
    // SOF55 has 0 for both dimensions, and an LSE segment after it holds them.
    let dim = size("tests/images/jpg/oversized.jls").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 70000,
            height: 16
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn jpeg_hierarchical_test() {
    // DHP gives the completed size. The first frame is 17x11, followed by
    // EXP and a full size differential frame.
    let dim = size("tests/images/jpg/hierarchical.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 33,
            height: 21
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn jpg_unexpected_eof() {
    let dim = size("tests/images/jpg/unexpected_eof.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 3047,
            height: 2008
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn jpg_unexpected_eof_2() {
    let dim = size("tests/images/jpg/unexpected_eof_2.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 4980,
            height: 3321
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn jpg_unexpected_eof_3() {
    let dim = size("tests/images/jpg/unexpected_eof_3.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 2995,
            height: 1998
        }
    );
}

#[test]
#[cfg(feature = "jpeg")]
fn jpg_wrong_size() {
    let dim = size("tests/images/jpg/wrong_size.jpg").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 1080,
            height: 1080
        }
    );
}

#[cfg(feature = "jpeg")]
mod markers {
    use imagesize::{blob_size, image_type, reader_size, ImageError, ImageSize, ImageType};
    use std::io::{self, BufRead, Cursor, Read, Seek, SeekFrom};
    use std::ops::Range;

    const EXPECTED: ImageSize = ImageSize {
        width: 32,
        height: 16,
    };

    fn frame(marker: u8) -> [u8; 13] {
        // One-component frame: length, precision, height, width, component data.
        [0xFF, marker, 0, 11, 8, 0, 16, 0, 32, 1, 1, 0x11, 0]
    }

    fn jpeg(segments: &[u8], frame_marker: u8) -> Vec<u8> {
        let mut data = vec![0xFF, 0xD8];
        data.extend_from_slice(segments);
        data.extend_from_slice(&frame(frame_marker));
        data
    }

    #[test]
    fn fill_bytes_before_metadata_and_frames() {
        for marker in [0xC0, 0xC2] {
            for fill_count in [0, 1, 4] {
                let mut segments = vec![0xFF; fill_count];
                segments.extend_from_slice(&[0xFF, 0xE0, 0, 4, 0x12, 0x34]);
                segments.resize(segments.len() + fill_count, 0xFF);
                let data = jpeg(&segments, marker);

                assert_eq!(image_type(&data).unwrap(), ImageType::Jpeg);
                assert_eq!(blob_size(&data).unwrap(), EXPECTED);
            }
        }
    }

    #[test]
    fn fill_bytes_in_existing_image() {
        let mut data = include_bytes!("images/jpg/test.jpg").to_vec();
        data.insert(2, 0xFF);
        assert_eq!(
            blob_size(&data).unwrap(),
            ImageSize {
                width: 690,
                height: 298,
            }
        );
    }

    #[test]
    fn all_supported_frame_markers() {
        for marker in [
            0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF,
        ] {
            assert_eq!(blob_size(&jpeg(&[], marker)).unwrap(), EXPECTED);
        }
    }

    #[test]
    fn jpeg_ls_frame_after_preset_parameters() {
        // JPEG-LS (T.87) puts dimensions in SOF55 (FF F7). LSE (FF F8) preset
        // parameters can come first and are skipped like other segments.
        let lse = [0xFF, 0xF8, 0, 13, 1, 0, 0xFF, 0, 3, 0, 7, 0, 21, 0, 64];
        assert_eq!(blob_size(&jpeg(&lse, 0xF7)).unwrap(), EXPECTED);
    }

    #[test]
    fn zero_dimensions_are_errors() {
        // Height 0 is valid but defined later by DNL, which isn't supported.
        let mut data = jpeg(&[], 0xC0);
        data[7..9].copy_from_slice(&[0, 0]);
        assert!(matches!(blob_size(&data), Err(ImageError::NotSupported)));

        // Width 0 is never valid.
        let mut data = jpeg(&[], 0xC0);
        data[9..11].copy_from_slice(&[0, 0]);
        assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
    }

    /// A JPEG-LS SOF55 frame with one component.
    fn ls_frame(height: u16, width: u16) -> Vec<u8> {
        let mut data = vec![0xFF, 0xF7, 0, 11, 8];
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&width.to_be_bytes());
        data.extend_from_slice(&[1, 1, 0x11, 0]);
        data
    }

    /// A JPEG-LS oversize dimension LSE segment (ID 4) with `wxy` byte values.
    fn oversize(wxy: u8, height: u32, width: u32) -> Vec<u8> {
        let mut data = vec![0xFF, 0xF8, 0, 4 + 2 * wxy, 4, wxy];
        let start = 4 - usize::from(wxy);
        data.extend_from_slice(&height.to_be_bytes()[start..]);
        data.extend_from_slice(&width.to_be_bytes()[start..]);
        data
    }

    /// SOI, then the segments, then the start of a scan.
    fn jpeg_ls(segments: &[&[u8]]) -> Vec<u8> {
        let mut data = vec![0xFF, 0xD8];
        for segment in segments {
            data.extend_from_slice(segment);
        }
        data.extend_from_slice(&[0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 0, 0, 0x12, 0x34]);
        data
    }

    const OVERSIZE: ImageSize = ImageSize {
        width: 80_000,
        height: 70_000,
    };

    /// A SPIFF file header (T.84 F.2.1) with compression type `c`, followed
    /// by the EOD directory entry. The EOD length also covers the next two
    /// bytes, which are the SOI of JPEG image data.
    fn spiff(c: u8, height: u32, width: u32) -> Vec<u8> {
        let mut data = b"\xFF\xD8\xFF\xE8\x00\x20SPIFF\x00\x01\x00\x00\x01".to_vec();
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&width.to_be_bytes());
        // S, BPS, C, R, VRES, HRES.
        data.extend_from_slice(&[2, 8, c, 0, 0, 0, 0, 1, 0, 0, 0, 1]);
        data.extend_from_slice(&[0xFF, 0xE8, 0, 8, 0, 0, 0, 1]);
        data
    }

    #[test]
    fn spiff_without_jpeg_data_uses_header() {
        // Uncompressed, fax (MH, MR, MMR), and JBIG data have no JPEG frame.
        for c in 0..=4 {
            let mut data = spiff(c, 70_000, 1728);
            data.extend_from_slice(&[0x12, 0x34, 0xFF, 0x00, 0x56]);
            assert_eq!(
                blob_size(&data).unwrap(),
                ImageSize {
                    width: 1728,
                    height: 70_000,
                },
                "c {c}"
            );
        }
    }

    #[test]
    fn spiff_without_jpeg_data_needs_a_size() {
        for (height, width) in [(0, 1728), (2339, 0)] {
            let data = spiff(4, height, width);
            assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
        }
    }

    #[test]
    fn spiff_jpeg_uses_frame() {
        // The JPEG frame is used even if the SPIFF header disagrees, and an
        // invalid SPIFF size is ignored.
        for (height, width) in [(99, 77), (0, 0)] {
            let data = [spiff(5, height, width), jpeg(&[], 0xC0)].concat();
            assert_eq!(blob_size(&data).unwrap(), EXPECTED);
        }
    }

    #[test]
    fn spiff_fills_deferred_height() {
        // A frame height of 0 is defined after the first scan, but the SPIFF
        // header can give it. The width still comes from the frame.
        let mut data = [spiff(5, 99, 77), jpeg(&[], 0xC0)].concat();
        let height = data.len() - 8;
        data[height..height + 2].copy_from_slice(&[0, 0]);
        let expected = ImageSize {
            width: 32,
            height: 99,
        };
        assert_eq!(blob_size(&data).unwrap(), expected);

        // Likewise for JPEG-LS at the first scan.
        let data = [spiff(6, 99, 77), jpeg_ls(&[&ls_frame(0, 32)])].concat();
        assert_eq!(blob_size(&data).unwrap(), expected);

        // JPEG-LS still needs the width before the first scan.
        let data = [spiff(6, 99, 77), jpeg_ls(&[&ls_frame(0, 0)])].concat();
        assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
    }

    #[test]
    fn hierarchical_uses_dhp_size() {
        // DHP (FF DE) gives the completed image size and comes before the
        // first frame, which is a smaller, lower resolution frame here.
        let mut dhp = frame(0xDE);
        dhp[5..9].copy_from_slice(&[0, 203, 1, 45]);
        let mut small = frame(0xC1);
        small[5..9].copy_from_slice(&[0, 102, 0, 151]);
        assert_eq!(
            blob_size(&jpeg(&[dhp, small].concat(), 0xC5)).unwrap(),
            ImageSize {
                width: 301,
                height: 203,
            }
        );
    }

    #[test]
    fn hierarchical_zero_dhp_dimensions_are_errors() {
        // Like a frame, a DHP height of 0 is defined later by DNL.
        let mut dhp = frame(0xDE);
        dhp[5..7].copy_from_slice(&[0, 0]);
        assert!(matches!(
            blob_size(&jpeg(&dhp, 0xC1)),
            Err(ImageError::NotSupported)
        ));

        let mut dhp = frame(0xDE);
        dhp[7..9].copy_from_slice(&[0, 0]);
        assert!(matches!(
            blob_size(&jpeg(&dhp, 0xC1)),
            Err(ImageError::CorruptedImage)
        ));
    }

    #[test]
    fn jpeg_ls_extended_frame() {
        // JPEG-LS extensions (T.870) use SOF57 (FF F9), identical to SOF55.
        // Their LSE segments have IDs above 4, like these from the T.870
        // conformance files, and are skipped.
        let extensions = [0xFF, 0xF8, 0, 4, 5, 2, 0xFF, 0xF8, 0, 3, 8];
        assert_eq!(blob_size(&jpeg(&extensions, 0xF9)).unwrap(), EXPECTED);

        // Oversize dimensions apply to SOF57 too.
        let mut frame = ls_frame(0, 0);
        frame[1] = 0xF9;
        let data = jpeg_ls(&[&frame, &oversize(3, 70_000, 80_000)]);
        assert_eq!(blob_size(&data).unwrap(), OVERSIZE);
    }

    #[test]
    fn jpeg_ls_oversize_before_frame() {
        let data = jpeg_ls(&[&oversize(3, 70_000, 80_000), &ls_frame(0, 0)]);
        assert_eq!(blob_size(&data).unwrap(), OVERSIZE);
    }

    #[test]
    fn jpeg_ls_oversize_after_frame() {
        // Other LSE segments are skipped on the way.
        let preset = [0xFF, 0xF8, 0, 13, 1, 0, 0xFF, 0, 3, 0, 7, 0, 21, 0, 64];
        for wxy in 2..=4 {
            let (height, width) = if wxy == 2 {
                (700, 800)
            } else {
                (70_000, 80_000)
            };
            let data = jpeg_ls(&[&ls_frame(0, 0), &preset, &oversize(wxy, height, width)]);
            assert_eq!(
                blob_size(&data).unwrap(),
                ImageSize {
                    width: width as usize,
                    height: height as usize,
                },
                "wxy {wxy}"
            );
        }
    }

    #[test]
    fn jpeg_ls_oversize_does_not_change_frame_values() {
        // Only the zero frame dimension comes from the LSE segment.
        let data = jpeg_ls(&[&ls_frame(16, 0), &oversize(3, 70_000, 80_000)]);
        assert_eq!(
            blob_size(&data).unwrap(),
            ImageSize {
                width: 80_000,
                height: 16,
            }
        );

        let data = jpeg_ls(&[&oversize(3, 70_000, 80_000), &ls_frame(16, 32)]);
        assert_eq!(blob_size(&data).unwrap(), EXPECTED);
    }

    #[test]
    fn jpeg_ls_missing_dimensions_at_first_scan() {
        // X must be defined before the first scan.
        let data = jpeg_ls(&[&ls_frame(16, 0)]);
        assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));

        // Y can be defined after the first scan, which isn't supported.
        let data = jpeg_ls(&[&ls_frame(0, 32)]);
        assert!(matches!(blob_size(&data), Err(ImageError::NotSupported)));

        // An oversize Ye of 0 also leaves Y for later.
        let data = jpeg_ls(&[&ls_frame(0, 0), &oversize(3, 0, 80_000)]);
        assert!(matches!(blob_size(&data), Err(ImageError::NotSupported)));
    }

    #[test]
    fn jpeg_ls_invalid_oversize_is_corrupt() {
        // Wxy must be 2 to 4.
        for wxy in [0, 1, 5] {
            let mut segment = oversize(2, 700, 800);
            segment[3] = 4 + 2 * wxy;
            segment[5] = wxy;
            segment.resize(2 + usize::from(segment[3]), 0);
            let data = jpeg_ls(&[&ls_frame(0, 0), &segment]);
            assert!(
                matches!(blob_size(&data), Err(ImageError::CorruptedImage)),
                "wxy {wxy}"
            );
        }

        // The length must match Wxy.
        let mut segment = oversize(3, 70_000, 80_000);
        segment[3] += 1;
        segment.push(0);
        let data = jpeg_ls(&[&ls_frame(0, 0), &segment]);
        assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
    }

    #[test]
    fn non_frame_markers_are_skipped() {
        for marker in [0xC4, 0xC8, 0xCC] {
            let mut segment = frame(marker);
            segment[6] = 1;
            segment[8] = 2;
            assert_eq!(blob_size(&jpeg(&segment, 0xC0)).unwrap(), EXPECTED);
        }
    }

    #[test]
    fn metadata_with_markers_and_embedded_jpeg_is_opaque() {
        let mut payload = vec![0xFF, 0, 0xFF, 0xFF, 0xFF, 0xDA, 0xFF, 0xD9];
        payload.extend_from_slice(include_bytes!("images/jpg/test.jpg"));

        for marker in [0xE1, 0xFE] {
            let mut segment = vec![0xFF, marker];
            segment.extend_from_slice(&u16::try_from(payload.len() + 2).unwrap().to_be_bytes());
            segment.extend_from_slice(&payload);
            assert_eq!(blob_size(&jpeg(&segment, 0xC0)).unwrap(), EXPECTED);
        }
    }

    #[test]
    fn standalone_tem_has_no_length() {
        assert_eq!(
            blob_size(&jpeg(&[0xFF, 0x01, 0xFF, 0xFF, 0x01], 0xC0)).unwrap(),
            EXPECTED
        );
    }

    #[test]
    fn unexpected_standalone_and_scan_markers_are_corrupt() {
        for marker in 0xD0..=0xDA {
            let data = jpeg(&[0xFF, marker], 0xC0);
            assert!(
                matches!(blob_size(&data), Err(ImageError::CorruptedImage)),
                "marker {marker:02X}"
            );
        }
    }

    #[test]
    fn invalid_marker_boundaries_are_corrupt() {
        for segment in [&[0xFF, 0x00][..], &[0xFF, 0xFF, 0x00], &[0x12, 0x34]] {
            // A valid empty segment keeps type detection independent of the bad boundary.
            let mut segments = vec![0xFF, 0xFE, 0, 2];
            segments.extend_from_slice(segment);
            assert!(matches!(
                blob_size(&jpeg(&segments, 0xC0)),
                Err(ImageError::CorruptedImage)
            ));
        }
    }

    #[test]
    fn segment_lengths_are_checked() {
        for length in [0, 1] {
            assert!(matches!(
                blob_size(&jpeg(&[0xFF, 0xE0, 0, length], 0xC0)),
                Err(ImageError::CorruptedImage)
            ));
        }
        assert_eq!(
            blob_size(&jpeg(&[0xFF, 0xFE, 0, 2], 0xC0)).unwrap(),
            EXPECTED
        );

        for length in 0..11 {
            let mut data = jpeg(&[], 0xC0);
            data[5] = length;
            assert!(matches!(blob_size(&data), Err(ImageError::CorruptedImage)));
        }
    }

    #[test]
    fn truncation_remains_an_io_error() {
        let data = jpeg(&[0xFF, 0xE0, 0, 4, 0x12, 0x34, 0xFF, 0xFF], 0xC0);
        let dimensions_end = data.len() - 4;
        for end in 2..dimensions_end {
            // Use the typed entry point to also cover inputs shorter than the type sniff.
            let result = ImageType::Jpeg.reader_size(&mut Cursor::new(&data[..end]));
            assert!(
                matches!(result, Err(ImageError::IoError(ref e)) if e.kind() == io::ErrorKind::UnexpectedEof),
                "truncated at byte {end}: {result:?}"
            );
        }
        assert_eq!(blob_size(&data[..dimensions_end]).unwrap(), EXPECTED);
    }

    struct RecordingReader<'a> {
        inner: Cursor<&'a [u8]>,
        reads: Vec<Range<u64>>,
        seeks: Vec<(u64, u64)>,
    }

    impl Read for RecordingReader<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let start = self.inner.position();
            let count = self.inner.read(buffer)?;
            self.reads.push(start..self.inner.position());
            Ok(count)
        }
    }

    impl BufRead for RecordingReader<'_> {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            // Model a bounded buffer like BufReader's default 8 KiB.
            let buf = self.inner.fill_buf()?;
            Ok(&buf[..buf.len().min(8192)])
        }

        fn consume(&mut self, amount: usize) {
            let start = self.inner.position();
            self.inner.consume(amount);
            self.reads.push(start..self.inner.position());
        }
    }

    impl Seek for RecordingReader<'_> {
        fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
            let start = self.inner.position();
            let end = self.inner.seek(position)?;
            self.seeks.push((start, end));
            Ok(end)
        }
    }

    #[test]
    fn skips_large_metadata_and_stops_after_dimensions() {
        // Put the large payload beyond the public API's initial 12-byte type sniff.
        let mut data = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 8, 1, 2, 3, 4, 5, 6];
        data.extend_from_slice(&[0xFF, 0xE1, 0xFF, 0xFF]);
        let payload_start = data.len();
        data.resize(payload_start + usize::from(u16::MAX) - 2, 0xFF);
        let payload = payload_start as u64..data.len() as u64;
        let dimensions_end = data.len() as u64 + 9;
        data.extend_from_slice(&frame(0xC0));
        data.extend_from_slice(&[0xFF; 64]);

        let mut reader = RecordingReader {
            inner: Cursor::new(&data),
            reads: Vec::new(),
            seeks: Vec::new(),
        };
        assert_eq!(reader_size(&mut reader).unwrap(), EXPECTED);
        assert_eq!(reader.inner.position(), dimensions_end);
        assert!(reader.seeks.contains(&(payload.start, payload.end)));
        assert!(reader.reads.iter().all(|read| {
            (read.end <= payload.start || read.start >= payload.end) && read.end <= dimensions_end
        }));
    }
}
