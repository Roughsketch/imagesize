#[cfg(test)]
use imagesize::{size, ImageSize};

#[test]
#[cfg(feature = "pnm")]
fn pnm_same_line_test() {
    let dim = size("tests/images/pnm/P1/fool.ascii.pbm").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 514,
            height: 324
        }
    );
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_p1_test() {
    let dim = size("tests/images/pnm/P1/feep.ascii.pbm").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 24,
            height: 7
        }
    );
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_p2_test() {
    let dim = size("tests/images/pnm/P2/feep.ascii.pgm").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 24,
            height: 7
        }
    );
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_p3_test() {
    let dim = size("tests/images/pnm/P3/feep.ascii.ppm").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 4,
            height: 4
        }
    );
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_p4_test() {
    let dim = size("tests/images/pnm/P4/feep.pbm").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 24,
            height: 7
        }
    );
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_p5_test() {
    let dim = size("tests/images/pnm/P5/feep.pgm").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 24,
            height: 7
        }
    );
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_p6_test() {
    let dim = size("tests/images/pnm/P6/pbmlib.ppm").unwrap();
    assert_eq!(
        dim,
        ImageSize {
            width: 20,
            height: 10
        }
    );
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_comments_anywhere_in_the_header() {
    use imagesize::blob_size;

    // A comment runs from # to the end of the line and counts as whitespace
    let headers: [&[u8]; 8] = [
        b"P6\n#c\n640 480\n255\n",          // no space inside the comment
        b"P6\n# a comment\n640 480\n255\n", // spaces inside the comment
        b"P6\n640 # c\n480\n255\n",         // between width and height
        b"P6\n640\n#c\n480\n255\n",         // own line between them
        b"P6 640#c\n480\n255\n",            // directly after a token
        b"P6\n#one\n#two\n640 480\n255\n",  // several in a row
        b"P6\r#c\r640\r480\r255\r",         // CR line endings
        b"P6#c\n640 480 255\n",             // directly after the magic
    ];

    for header in headers {
        let mut data = header.to_vec();
        data.resize(data.len().max(32), 0); // Some pixel data
        assert_eq!(
            blob_size(&data).unwrap(),
            ImageSize {
                width: 640,
                height: 480
            },
            "{:?}",
            String::from_utf8_lossy(header)
        );
    }
}

#[test]
#[cfg(feature = "pnm")]
fn pnm_overlong_comment_is_an_error() {
    use imagesize::blob_size;

    let mut data = b"P6\n#".to_vec();
    data.extend(vec![b'a'; 2000]);
    data.extend_from_slice(b"\n640 480\n255\n");
    assert!(blob_size(&data).is_err());
}
