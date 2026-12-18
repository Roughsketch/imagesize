use std::io::{self, BufRead, Seek};

use crate::{
    util::{read_line_capped, seek_to},
    ImageResult, ImageSize,
};

pub fn size<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageSize> {
    seek_to(reader, 0)?;

    // Read the first line and check if it's a valid HDR format identifier
    // Only read max of 11 characters which is max for longest valid header
    let format_identifier = read_line_capped(reader, 11)?;

    if !format_identifier.starts_with("#?RADIANCE") && !format_identifier.starts_with("#?RGBE") {
        return Err(
            io::Error::new(io::ErrorKind::InvalidData, "Invalid HDR format identifier").into(),
        );
    }

    // Set once the blank line that ends the header has been read
    let mut header_ended = false;

    loop {
        // Assuming no line will ever go above 256. Just a random guess at the moment.
        // If a line goes over the capped length we will return InvalidData which I think
        // is better than potentially reading a malicious file and exploding memory usage.
        let line = read_line_capped(reader, 256)?;

        if line.trim().is_empty() {
            header_ended = true;
            continue;
        }

        // HDR image dimensions can be stored in 8 different ways based on orientation
        // Using EXIF orientation as a reference:
        // https://web.archive.org/web/20220924095433/https://sirv.sirv.com/website/exif-orientation-values.jpg
        //
        // -Y N +X M => Standard orientation (EXIF 1)
        // -Y N -X M => Flipped horizontally (EXIF 2)
        // +Y N -X M => Flipped vertically and horizontally (EXIF 3)
        // +Y N +X M => Flipped vertically (EXIF 4)
        // +X M -Y N => Rotate 90 CCW and flip vertically (EXIF 5)
        // -X M -Y N => Rotate 90 CCW (EXIF 6)
        // -X M +Y N => Rotate 90 CW and flip vertically (EXIF 7)
        // +X M +Y N => Rotate 90 CW (EXIF 8)
        //
        // For EXIF 1-4 we can treat the dimensions the same. Flipping horizontally/vertically does not change them.
        // For EXIF 5-8 we need to swap width and height because the image was rotated 90/270 degrees.
        //
        // When reading size, X is always width and Y is always height

        // Extract width and height information
        if line.starts_with("-Y")
            || line.starts_with("+Y")
            || line.starts_with("-X")
            || line.starts_with("+X")
        {
            let mut tokens = line.split_whitespace();
            let mut width = None;
            let mut height = None;

            for _ in 0..2 {
                let (Some(axis), Some(value)) = (tokens.next(), tokens.next()) else {
                    return Err(invalid_dimensions());
                };

                let value = value.parse::<usize>().ok();
                match axis {
                    "-X" | "+X" => width = value,
                    "-Y" | "+Y" => height = value,
                    _ => return Err(invalid_dimensions()),
                }
            }

            if tokens.next().is_some() {
                return Err(invalid_dimensions());
            }

            if let (Some(width), Some(height)) = (width, height) {
                return Ok(ImageSize { width, height });
            }

            break;
        }

        // The resolution line comes right after the header, so anything else there means it is missing
        if header_ended {
            break;
        }
    }

    Err(io::Error::new(io::ErrorKind::InvalidData, "HDR dimensions not found").into())
}

fn invalid_dimensions() -> crate::ImageError {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid HDR dimensions line").into()
}

pub fn matches(header: &[u8]) -> bool {
    let radiance_header = b"#?RADIANCE\n";
    let rgbe_header = b"#?RGBE\n";

    header.starts_with(radiance_header) || header.starts_with(rgbe_header)
}
