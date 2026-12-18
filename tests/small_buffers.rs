use imagesize::{blob_size, reader_size};
use std::fs;
use std::io::{BufReader, Cursor};
use std::path::{Path, PathBuf};

fn image_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            image_files(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// A `BufRead` may hand back fewer bytes than asked for from a single `read()`;
/// with a buffer of a few bytes that happens on almost every call. Results must
/// match reading from one contiguous slice.
#[test]
fn small_buffers_give_the_same_sizes() {
    let mut files = Vec::new();
    image_files(Path::new("tests/images"), &mut files);
    files.sort();

    for path in files {
        let data = fs::read(&path).unwrap();
        let expected = blob_size(&data).ok();

        for capacity in [1, 2, 3, 7, 12, 16, 100] {
            let reader = BufReader::with_capacity(capacity, Cursor::new(&data[..]));
            assert_eq!(
                reader_size(reader).ok(),
                expected,
                "{} with a {capacity} byte buffer",
                path.display()
            );
        }
    }
}
