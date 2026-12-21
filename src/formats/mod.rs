#[cfg(feature = "aesprite")]
pub mod aesprite;
#[cfg(feature = "astc")]
pub mod astc;
#[cfg(feature = "bmp")]
pub mod bmp;
#[cfg(feature = "cur")]
pub mod cur;
#[cfg(feature = "exr")]
pub mod exr;
#[cfg(feature = "farbfeld")]
pub mod farbfeld;
#[cfg(feature = "gif")]
pub mod gif;
#[cfg(feature = "hdr")]
pub mod hdr;
#[cfg(feature = "ico")]
pub mod ico;
#[cfg(feature = "ilbm")]
pub mod ilbm;
#[cfg(feature = "jpeg")]
pub mod jpeg;
#[cfg(feature = "jpeg2000")]
pub mod jpeg2000;
#[cfg(feature = "jxl")]
pub mod jxl;
#[cfg(feature = "ktx2")]
pub mod ktx2;
#[cfg(feature = "png")]
pub mod png;
#[cfg(feature = "pnm")]
pub mod pnm;
#[cfg(feature = "psd")]
pub mod psd;
#[cfg(feature = "qoi")]
pub mod qoi;
#[cfg(feature = "tga")]
pub mod tga;
#[cfg(feature = "tiff")]
pub mod tiff;
#[cfg(feature = "vtf")]
pub mod vtf;
#[cfg(feature = "webp")]
pub mod webp;

use crate::{container, ImageError, ImageResult, ImageType};
use std::io::{BufRead, Seek};

pub fn image_type<R: BufRead + Seek>(reader: &mut R) -> ImageResult<ImageType> {
    // Peek at the header without consuming it, so the reader stays at the start
    // and each format's `size` can move forward inside the already filled buffer.
    // Fall back to reading when the buffer holds fewer bytes than the header.
    const HEADER_LEN: usize = 12;
    let mut header = [0; HEADER_LEN];
    let buffer = reader.fill_buf()?;
    if buffer.len() >= HEADER_LEN {
        header.copy_from_slice(&buffer[..HEADER_LEN]);
    } else {
        reader.read_exact(&mut header)?;
    }

    // This is vaguely organized in what I assume are the most commonly used formats.
    // I don't know how much this matters for actual execution time.
    #[cfg(feature = "jpeg")]
    if jpeg::matches(&header) {
        return Ok(ImageType::Jpeg);
    }

    #[cfg(feature = "png")]
    if png::matches(&header) {
        return Ok(ImageType::Png);
    }

    #[cfg(feature = "gif")]
    if gif::matches(&header) {
        return Ok(ImageType::Gif);
    }

    #[cfg(feature = "tiff")]
    if tiff::matches(&header) {
        return Ok(ImageType::Tiff);
    }

    #[cfg(feature = "webp")]
    if webp::matches(&header) {
        return Ok(ImageType::Webp);
    }

    #[cfg(feature = "heif")]
    if let Some(c) = container::heif::matches(&header, reader) {
        return Ok(ImageType::Heif(c));
    }

    #[cfg(feature = "jxl")]
    if jxl::matches(&header) {
        return Ok(ImageType::Jxl);
    }

    #[cfg(feature = "jpeg2000")]
    if jpeg2000::matches(&header, reader) {
        return Ok(ImageType::Jpeg2000);
    }

    #[cfg(feature = "bmp")]
    if bmp::matches(&header) {
        return Ok(ImageType::Bmp);
    }

    #[cfg(feature = "psd")]
    if psd::matches(&header) {
        return Ok(ImageType::Psd);
    }

    #[cfg(feature = "ico")]
    if ico::matches(&header) {
        return Ok(ImageType::Ico);
    }

    #[cfg(feature = "cur")]
    if cur::matches(&header) {
        return Ok(ImageType::Cur);
    }

    #[cfg(feature = "aesprite")]
    if aesprite::matches(&header) {
        return Ok(ImageType::Aseprite);
    }

    #[cfg(feature = "astc")]
    if astc::matches(&header) {
        return Ok(ImageType::Astc);
    }

    #[cfg(feature = "atc")]
    if container::atc::matches(&header) {
        use crate::container::atc::AtcCompression;

        let compression =
            container::atc::detect_compression(reader).unwrap_or(AtcCompression::Unknown);
        return Ok(ImageType::Atc(compression));
    }

    #[cfg(feature = "pvrtc")]
    if container::pvrtc::matches(&header) {
        use crate::container::pvrtc::PvrtcCompression;

        let compression =
            container::pvrtc::detect_compression(reader).unwrap_or(PvrtcCompression::Unknown);
        return Ok(ImageType::Pvrtc(compression));
    }

    // Check EAC before ETC2 since EAC is more specific
    #[cfg(feature = "eac")]
    if container::pkm::matches_eac(&header) {
        use crate::container::pkm::PkmCompression;

        let compression =
            container::pkm::detect_compression(reader).unwrap_or(PkmCompression::Unknown);
        return Ok(ImageType::Eac(compression));
    }

    #[cfg(feature = "etc2")]
    if container::pkm::matches(&header) {
        use crate::container::pkm::PkmCompression;

        let compression =
            container::pkm::detect_compression(reader).unwrap_or(PkmCompression::Unknown);
        return Ok(ImageType::Etc2(compression));
    }

    #[cfg(feature = "exr")]
    if exr::matches(&header) {
        return Ok(ImageType::Exr);
    }

    #[cfg(feature = "hdr")]
    if hdr::matches(&header) {
        return Ok(ImageType::Hdr);
    }

    #[cfg(feature = "dds")]
    if container::dds::matches(&header) {
        use crate::container::dds::DdsCompression;

        let compression =
            container::dds::detect_compression(reader).unwrap_or(DdsCompression::Unknown);
        return Ok(ImageType::Dds(compression));
    }

    #[cfg(feature = "ktx2")]
    if ktx2::matches(&header) {
        return Ok(ImageType::Ktx2);
    }

    #[cfg(feature = "qoi")]
    if qoi::matches(&header) {
        return Ok(ImageType::Qoi);
    }

    #[cfg(feature = "farbfeld")]
    if farbfeld::matches(&header) {
        return Ok(ImageType::Farbfeld);
    }

    #[cfg(feature = "pnm")]
    if pnm::matches(&header) {
        return Ok(ImageType::Pnm);
    }

    #[cfg(feature = "vtf")]
    if vtf::matches(&header) {
        return Ok(ImageType::Vtf);
    }

    #[cfg(feature = "ilbm")]
    if ilbm::matches(&header) {
        return Ok(ImageType::Ilbm);
    }

    // Keep TGA last because it has the highest probability of false positives
    #[cfg(feature = "tga")]
    if tga::matches(&header, reader) {
        return Ok(ImageType::Tga);
    }

    Err(ImageError::NotSupported)
}
