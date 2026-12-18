use crate::{ImageError, ImageResult};
use std::io::{self, BufRead, Seek, SeekFrom};

/// Used for TIFF decoding
pub enum Endian {
    Little,
    Big,
}

pub fn read_u64<R: BufRead + Seek>(reader: &mut R, endianness: &Endian) -> ImageResult<u64> {
    let mut buf = [0; 8];
    reader.read_exact(&mut buf)?;

    match endianness {
        Endian::Little => Ok(u64::from_le_bytes(buf)),
        Endian::Big => Ok(u64::from_be_bytes(buf)),
    }
}

pub fn read_i32<R: BufRead + Seek>(reader: &mut R, endianness: &Endian) -> ImageResult<i32> {
    let mut attr_size_buf = [0; 4];
    reader.read_exact(&mut attr_size_buf)?;
    match endianness {
        Endian::Little => Ok(i32::from_le_bytes(attr_size_buf)),
        Endian::Big => Ok(i32::from_be_bytes(attr_size_buf)),
    }
}

pub fn read_u32<R: BufRead + Seek>(reader: &mut R, endianness: &Endian) -> ImageResult<u32> {
    let mut buf = [0; 4];
    reader.read_exact(&mut buf)?;

    match endianness {
        Endian::Little => Ok(u32::from_le_bytes(buf)),
        Endian::Big => Ok(u32::from_be_bytes(buf)),
    }
}

pub fn read_u24<R: BufRead + Seek>(reader: &mut R, endianness: &Endian) -> ImageResult<u32> {
    let mut buf = [0; 3];
    reader.read_exact(&mut buf)?;

    match endianness {
        Endian::Little => Ok(((buf[2] as u32) << 16) | ((buf[1] as u32) << 8) | (buf[0] as u32)),
        Endian::Big => Ok(((buf[0] as u32) << 16) | ((buf[1] as u32) << 8) | (buf[2] as u32)),
    }
}

pub fn read_u16<R: BufRead + Seek>(reader: &mut R, endianness: &Endian) -> ImageResult<u16> {
    let mut buf = [0; 2];
    reader.read_exact(&mut buf)?;

    match endianness {
        Endian::Little => Ok(u16::from_le_bytes(buf)),
        Endian::Big => Ok(u16::from_be_bytes(buf)),
    }
}

pub fn read_u8<R: BufRead + Seek>(reader: &mut R) -> ImageResult<u8> {
    let mut buf = [0; 1];
    reader.read_exact(&mut buf)?;
    Ok(buf[0])
}

pub fn read_bits(source: u128, num_bits: usize, offset: usize, size: usize) -> ImageResult<usize> {
    let fits = offset.checked_add(num_bits).is_some_and(|end| end <= size);

    if fits && num_bits < usize::BITS as usize {
        Ok((source >> offset) as usize & ((1usize << num_bits) - 1))
    } else {
        Err(ImageError::CorruptedImage)
    }
}

/// Assumes tags are in format of 4 char string followed by big endian size for tag
pub fn read_tag<R: BufRead + Seek>(reader: &mut R) -> ImageResult<(String, usize)> {
    let mut tag_buf = [0; 4];
    let size = read_u32(reader, &Endian::Big)? as usize;
    reader.read_exact(&mut tag_buf)?;

    Ok((String::from_utf8_lossy(&tag_buf).into_owned(), size))
}

pub fn read_until_capped<R: BufRead>(
    reader: &mut R,
    delimiter: u8,
    max_size: usize,
) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut amount_read = 0;

    while amount_read < max_size {
        let mut byte = [0; 1];
        reader.read_exact(&mut byte)?;

        if byte[0] == delimiter {
            break;
        }

        bytes.push(byte[0]);
        amount_read += 1;
    }

    if amount_read >= max_size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Delimiter not found within {max_size} bytes"),
        ));
    }

    Ok(bytes)
}

/// Skips all starting whitespace characters and then reads a string until the next whitespace character
/// Example:
///     "    test   string" => "test"
pub fn read_until_whitespace<R: BufRead>(reader: &mut R, max_size: usize) -> io::Result<String> {
    let mut bytes = Vec::new();
    let mut amount_read = 0;
    let mut seen_non_whitespace = false;

    while amount_read < max_size {
        amount_read += 1;

        let mut byte = [0; 1];
        reader.read_exact(&mut byte)?;

        if byte[0].is_ascii_whitespace() {
            // If we've seen a non-whitespace character before then exit
            if seen_non_whitespace {
                break;
            }

            // Skip whitespace until we found first non-whitespace character
            continue;
        }

        bytes.push(byte[0]);
        seen_non_whitespace = true;
    }

    if amount_read >= max_size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Delimiter not found within {max_size} bytes"),
        ));
    }

    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn read_line_capped<R: BufRead>(reader: &mut R, max_size: usize) -> io::Result<String> {
    let bytes = read_until_capped(reader, b'\n', max_size)?;
    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn read_null_terminated_string<R: BufRead>(
    reader: &mut R,
    max_size: usize,
) -> io::Result<String> {
    let bytes = read_until_capped(reader, 0, max_size)?;
    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Reads into `buf` until it is full or the data ends, returning how many bytes were read.
pub fn read_up_to<R: io::Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Skips `n` bytes forward. Stays inside the reader's buffer when the data is
/// already buffered. `BufReader::seek` would otherwise discard the buffer on every
/// call (even for `Current(0)`), turning many small skips into many large refills.
pub fn skip<R: BufRead + Seek>(reader: &mut R, n: u64) -> io::Result<()> {
    let buffered = reader.fill_buf()?.len() as u64;
    if n <= buffered {
        reader.consume(n as usize); // n <= buffered, so it fits in usize
    } else {
        let n = i64::try_from(n)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "skip too large"))?;
        reader.seek(SeekFrom::Current(n))?;
    }
    Ok(())
}

/// Moves to the absolute position `pos`. A forward move goes through [`skip`] so
/// it stays inside the reader's buffer when it can
pub fn seek_to<R: BufRead + Seek>(reader: &mut R, pos: u64) -> io::Result<()> {
    let current = reader.stream_position()?;
    if pos >= current {
        skip(reader, pos - current)
    } else {
        reader.seek(SeekFrom::Start(pos)).map(|_| ())
    }
}

/// Fills `buf` with the bytes at the absolute position `pos`. When they are
/// already buffered the reader does not move, so format detection can look ahead
/// without forcing `size` to seek backwards (and refill the buffer) afterwards.
/// Otherwise it moves to `pos` and reads them.
pub fn peek_at<R: BufRead + Seek>(reader: &mut R, pos: u64, buf: &mut [u8]) -> io::Result<()> {
    let current = reader.stream_position()?;
    if let Some(start) = pos
        .checked_sub(current)
        .and_then(|start| usize::try_from(start).ok())
    {
        let buffered = reader.fill_buf()?;
        if let Some(bytes) = start
            .checked_add(buf.len())
            .and_then(|end| buffered.get(start..end))
        {
            buf.copy_from_slice(bytes);
            return Ok(());
        }
    }

    seek_to(reader, pos)?;
    reader.read_exact(buf)
}
