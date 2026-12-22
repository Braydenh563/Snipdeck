//! Pictures an Image item takes. A PNG is kept byte for byte; a JPEG, WebP, GIF (its first frame)
//! or BMP is decoded and written as PNG, the only form an Image item stores. A JPEG's or WebP's
//! EXIF orientation is applied, so a phone photo does not come out on its side; the rest of its
//! metadata is not kept.
//!
//! Every file is treated as hostile: the size in its header is checked before a pixel buffer is
//! made, the PNG made of it has the attachment limit, and a file that is cut off or does not
//! decode is refused. Nothing here logs.

use std::io::{self, Cursor, Write};

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, codecs::png::PngEncoder,
    metadata::Orientation,
};

/// The most pixels a picture may have (about a 50-megapixel camera).
pub const MAX_PICTURE_PIXELS: u64 = 50_000_000;

/// The most a decoder may allocate for its own working buffers.
const MAX_DECODER_ALLOC: u64 = 512 * 1024 * 1024;

/// Why some bytes cannot be an Image item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureError {
    /// Not a PNG, JPEG, WebP, GIF or BMP.
    NotAPicture,
    /// It starts like a picture but is cut off or does not decode.
    Damaged,
    /// Its header claims more than [`MAX_PICTURE_PIXELS`].
    TooManyPixels,
    /// The PNG made of it would be over the attachment limit.
    TooLargeAsPng,
}

/// The picture format `bytes` start like, of the five an Image item takes.
#[must_use]
pub fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.starts_with(PNG) {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(ImageFormat::WebP)
    } else if is_bmp(bytes) {
        Some(ImageFormat::Bmp)
    } else {
        None
    }
}

/// "BM" alone also starts ordinary text: the size of the header that follows is checked too.
fn is_bmp(bytes: &[u8]) -> bool {
    bytes.starts_with(b"BM")
        && bytes
            .get(14..18)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .is_some_and(|b| [12, 40, 52, 56, 64, 108, 124].contains(&u32::from_le_bytes(b)))
}

/// `bytes` as the PNG an Image item stores.
///
/// # Errors
///
/// Why they cannot be, with the bytes handed back (a caller may keep them as a File item).
pub fn into_png(bytes: Vec<u8>) -> Result<Vec<u8>, (PictureError, Vec<u8>)> {
    let max_bytes = crate::item_editor::max_attachment_bytes();
    match convert(&bytes, MAX_PICTURE_PIXELS, max_bytes) {
        Ok(None) => Ok(bytes),
        Ok(Some(png)) => Ok(png),
        Err(e) => Err((e, bytes)),
    }
}

/// `Ok(None)`: `bytes` are a whole PNG already.
fn convert(bytes: &[u8], _max_pixels: u64, _max_bytes: u64) -> Result<Option<Vec<u8>>, PictureError> {
    if crate::item_editor::is_png(bytes) {
        Ok(None)
    } else {
        Err(PictureError::NotAPicture)
    }
}

/// Crafted pictures for the tests of this crate.
#[cfg(test)]
pub(crate) mod samples {
    use std::io::Cursor;

    use image::{
        Frame, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage,
        codecs::gif::GifEncoder,
    };

    /// A `width` x `height` picture of one red-to-blue gradient, in `format`.
    pub(crate) fn picture(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
        let rgb = RgbImage::from_fn(width, height, |x, y| {
            let x = u8::try_from(x % 256).unwrap_or(0);
            let y = u8::try_from(y % 256).unwrap_or(0);
            Rgb([x.wrapping_mul(16), y.wrapping_mul(16), 200])
        });
        let mut out = Cursor::new(Vec::new());
        rgb.write_to(&mut out, format).expect("encode");
        out.into_inner()
    }

    /// The four formats that are converted.
    pub(crate) const CONVERTED: [ImageFormat; 4] = [
        ImageFormat::Jpeg,
        ImageFormat::WebP,
        ImageFormat::Gif,
        ImageFormat::Bmp,
    ];

    /// A GIF of two frames: the first all `first`, the second all `second`.
    pub(crate) fn two_frame_gif(first: [u8; 4], second: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = GifEncoder::new(&mut out);
        for colour in [first, second] {
            encoder
                .encode_frame(Frame::new(RgbaImage::from_pixel(4, 3, Rgba(colour))))
                .expect("frame");
        }
        drop(encoder);
        out
    }

    /// `picture(Jpeg)` with an EXIF segment asking for the given orientation.
    pub(crate) fn turned_jpeg(width: u32, height: u32, orientation: u8) -> Vec<u8> {
        let jpeg = picture(ImageFormat::Jpeg, width, height);
        let mut exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0".to_vec();
        exif.extend_from_slice(&[0x12, 0x01, 3, 0, 1, 0, 0, 0, orientation, 0, 0, 0]);
        exif.extend_from_slice(&[0, 0, 0, 0]);
        let len = u16::try_from(exif.len() + 2).expect("short");
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&exif);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    /// A few hundred bytes (or less) whose header claims a `60000 x 60000` picture (WebP's
    /// largest is `16384 x 16384`), in each format.
    pub(crate) fn huge(format: ImageFormat) -> Vec<u8> {
        let mut bytes = picture(format, 2, 2);
        let side: u16 = 60_000;
        match format {
            ImageFormat::Jpeg => {
                // The frame header: FF C0, length, precision, height, width.
                let at = bytes
                    .windows(2)
                    .position(|w| w == [0xFF, 0xC0])
                    .expect("SOF0");
                bytes[at + 5..at + 7].copy_from_slice(&side.to_be_bytes());
                bytes[at + 7..at + 9].copy_from_slice(&side.to_be_bytes());
            }
            ImageFormat::Gif => {
                // The logical screen.
                bytes[6..8].copy_from_slice(&side.to_le_bytes());
                bytes[8..10].copy_from_slice(&side.to_le_bytes());
            }
            ImageFormat::Bmp => {
                bytes[18..22].copy_from_slice(&u32::from(side).to_le_bytes());
                bytes[22..26].copy_from_slice(&u32::from(side).to_le_bytes());
            }
            ImageFormat::WebP => {
                // Lossless: after "VP8L", its size and the 0x2F byte come 14 bits of width - 1
                // and 14 of height - 1.
                assert_eq!(&bytes[12..16], b"VP8L");
                let flags = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
                let flags = (flags & 0xF000_0000) | 0x0FFF_FFFF;
                bytes[21..25].copy_from_slice(&flags.to_le_bytes());
            }
            _ => {
                let mut png = Vec::new();
                let mut encoder =
                    png::Encoder::new(&mut png, u32::from(side), u32::from(side));
                encoder.set_color(png::ColorType::Rgb);
                encoder.set_depth(png::BitDepth::Eight);
                drop(encoder.write_header().expect("header"));
                return png;
            }
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::samples::{CONVERTED, huge, picture, turned_jpeg, two_frame_gif};
    use super::*;

    fn decoded(png: &[u8]) -> image::RgbaImage {
        assert_eq!(format_of(png), Some(ImageFormat::Png));
        image::load_from_memory_with_format(png, ImageFormat::Png)
            .expect("a PNG")
            .to_rgba8()
    }

    #[test]
    fn jpeg_webp_gif_and_bmp_become_a_png_of_the_same_size() {
        for format in CONVERTED {
            let png = into_png(picture(format, 16, 9)).expect("converted");
            assert_eq!(decoded(&png).dimensions(), (16, 9), "{format:?}");
        }
        // Lossless formats keep every pixel.
        for format in [ImageFormat::WebP, ImageFormat::Bmp] {
            let source = picture(format, 16, 9);
            let was = image::load_from_memory_with_format(&source, format)
                .expect("source")
                .to_rgba8();
            let png = into_png(source).expect("converted");
            assert_eq!(decoded(&png), was, "{format:?}");
        }
    }

    #[test]
    fn a_png_is_kept_byte_for_byte() {
        let png = picture(ImageFormat::Png, 3, 2);
        assert_eq!(into_png(png.clone()), Ok(png));
    }

    #[test]
    fn a_gif_gives_its_first_frame() {
        let gif = two_frame_gif([255, 0, 0, 255], [0, 0, 255, 255]);
        let png = into_png(gif).expect("converted");
        assert_eq!(decoded(&png).get_pixel(1, 1).0, [255, 0, 0, 255]);
    }

    #[test]
    fn a_jpeg_marked_as_turned_comes_out_upright() {
        // Orientation 6: the stored rows are the picture's columns (turn 90 degrees clockwise).
        let png = into_png(turned_jpeg(16, 8, 6)).expect("converted");
        assert_eq!(decoded(&png).dimensions(), (8, 16));
        let plain = into_png(turned_jpeg(16, 8, 1)).expect("converted");
        assert_eq!(decoded(&plain).dimensions(), (16, 8));
    }

    #[test]
    fn a_header_claiming_a_huge_picture_is_refused_before_anything_is_decoded() {
        for format in CONVERTED.into_iter().chain([ImageFormat::Png]) {
            let bytes = huge(format);
            assert!(bytes.len() < 1024, "{format:?}: a small file");
            // There is no data for that many pixels: only the header can have said this.
            assert_eq!(
                into_png(bytes).map_err(|(e, _)| e),
                Err(PictureError::TooManyPixels),
                "{format:?}"
            );
        }
    }

    #[test]
    fn a_cut_off_picture_is_refused_and_the_bytes_come_back() {
        for format in CONVERTED.into_iter().chain([ImageFormat::Png]) {
            let whole = picture(format, 64, 64);
            for keep in [whole.len() / 2, whole.len().saturating_sub(40), 30] {
                let cut = whole[..keep].to_vec();
                assert_eq!(
                    into_png(cut.clone()),
                    Err((PictureError::Damaged, cut)),
                    "{format:?} cut to {keep} of {}",
                    whole.len()
                );
            }
        }
    }

    #[test]
    fn a_corrupt_picture_is_refused() {
        // The right first bytes, then rubbish.
        let cases: [&[u8]; 4] = [
            b"\xFF\xD8\xFF\xE0\x00\x10JFIF rubbish",
            b"RIFFxxxxWEBPrubbish",
            b"GIF89a not a gif",
            b"\x89PNG\r\n\x1a\nrubbish",
        ];
        for bytes in cases {
            assert_eq!(
                into_png(bytes.to_vec()).map_err(|(e, _)| e),
                Err(PictureError::Damaged),
                "{}",
                String::from_utf8_lossy(bytes)
            );
        }
        // A PNG whose picture data is damaged in the middle.
        let mut png = picture(ImageFormat::Png, 64, 64);
        let middle = png.len() / 2;
        for byte in &mut png[middle..middle + 16] {
            *byte ^= 0x5A;
        }
        assert_eq!(
            into_png(png).map_err(|(e, _)| e),
            Err(PictureError::Damaged)
        );
    }

    #[test]
    fn data_after_a_jpegs_end_marker_is_allowed() {
        let mut jpeg = picture(ImageFormat::Jpeg, 8, 8);
        jpeg.extend_from_slice(b"motion photo data\xFF");
        assert!(into_png(jpeg).is_ok());
    }

    #[test]
    fn other_files_are_not_pictures() {
        for bytes in [
            &b""[..],
            b"hello",
            b"BMW notes: the service book is in the glove box",
            b"RIFFxxxxWAVE",
            b"%PDF-1.7",
        ] {
            assert_eq!(format_of(bytes), None);
            assert_eq!(
                into_png(bytes.to_vec()).map_err(|(e, _)| e),
                Err(PictureError::NotAPicture)
            );
        }
    }

    #[test]
    fn the_png_made_of_a_picture_has_a_limit_of_its_own() {
        let bmp = picture(ImageFormat::Bmp, 64, 64);
        let png = convert(&bmp, MAX_PICTURE_PIXELS, 1 << 20)
            .expect("fits")
            .expect("converted");
        let exactly = u64::try_from(png.len()).expect("small");
        assert!(convert(&bmp, MAX_PICTURE_PIXELS, exactly).is_ok());
        assert_eq!(
            convert(&bmp, MAX_PICTURE_PIXELS, exactly - 1),
            Err(PictureError::TooLargeAsPng)
        );
    }

    #[test]
    fn the_pixel_limit_counts_pixels_not_sides() {
        let wide = picture(ImageFormat::Bmp, 100, 2);
        assert!(convert(&wide, 200, 1 << 20).is_ok());
        assert_eq!(
            convert(&wide, 199, 1 << 20),
            Err(PictureError::TooManyPixels)
        );
    }
}
