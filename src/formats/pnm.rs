use crate::util::*;
use crate::{ImageResult, ImageSize};

use std::io::{self, BufRead, Seek};

// Lines can be arbitrarily long, but 1k is a good enough cap I think.
// Anything higher and I blame whoever made the file.
const MAX_TOKEN: usize = 1024;
const MAX_COMMENT: usize = 1024;

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    // Width and height are the first two tokens after the 2 byte magic number
    seek_to(reader, 2)?;

    let width = next_token(reader)?.parse::<usize>().ok();
    let height = next_token(reader)?.parse::<usize>().ok();

    match (width, height) {
        (Some(width), Some(height)) => Ok(ImageSize { width, height }),
        _ => Err(io::Error::new(io::ErrorKind::InvalidData, "PNM dimensions not found").into()),
    }
}

/// Reads the next header token. Tokens are separated by whitespace, and a `#`
/// starts a comment running to the end of the line which counts as whitespace,
/// wherever it appears.
fn next_token<R: BufRead>(reader: &mut R) -> io::Result<String> {
    let mut token = Vec::new();

    loop {
        let byte = read_byte(reader)?;

        if byte == b'#' {
            skip_comment(reader)?;
        } else if !byte.is_ascii_whitespace() {
            if token.len() == MAX_TOKEN {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("PNM token longer than {MAX_TOKEN} bytes"),
                ));
            }
            token.push(byte);
            continue;
        }

        // Whitespace or a comment ends a token
        if !token.is_empty() {
            return String::from_utf8(token)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
        }
    }
}

/// Skips the rest of a comment, up to and including the end of the line
fn skip_comment<R: BufRead>(reader: &mut R) -> io::Result<()> {
    for _ in 0..=MAX_COMMENT {
        if matches!(read_byte(reader)?, b'\n' | b'\r') {
            return Ok(());
        }
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        format!("PNM comment longer than {MAX_COMMENT} bytes"),
    ))
}

fn read_byte<R: BufRead>(reader: &mut R) -> io::Result<u8> {
    let mut byte = [0; 1];
    reader.read_exact(&mut byte)?;
    Ok(byte[0])
}

pub fn matches(header: &[u8]) -> bool {
    if header[0] != b'P' {
        return false;
    }

    // We only support P1 to P6. Currently ignoring P7, PF, PFM
    if header[1] < b'1' || header[1] > b'6' {
        return false;
    }

    true
}
