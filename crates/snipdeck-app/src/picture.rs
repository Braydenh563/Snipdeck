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
fn convert(bytes: &[u8], max_pixels: u64, max_bytes: u64) -> Result<Option<Vec<u8>>, PictureError> {
    match format_of(bytes).ok_or(PictureError::NotAPicture)? {
        ImageFormat::Png => check_png(bytes, max_pixels).map(|()| None),
        format => re_encode(bytes, format, max_pixels, max_bytes).map(Some),
    }
}

fn check_size(width: u32, height: u32, max_pixels: u64) -> Result<(), PictureError> {
    match u64::from(width) * u64::from(height) {
        0 => Err(PictureError::Damaged),
        n if n > max_pixels => Err(PictureError::TooManyPixels),
        _ => Ok(()),
    }
}

/// Reads a PNG through, a row at a time, so a cut-off or corrupt one is refused without holding
/// the whole picture.
fn check_png(bytes: &[u8], max_pixels: u64) -> Result<(), PictureError> {
    let damaged = |_| PictureError::Damaged;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    let header = decoder.read_header_info().map_err(damaged)?;
    check_size(header.width, header.height, max_pixels)?;
    let mut reader = decoder.read_info().map_err(damaged)?;
    while reader.next_row().map_err(damaged)?.is_some() {}
    Ok(())
}

fn re_encode(
    bytes: &[u8],
    format: ImageFormat,
    max_pixels: u64,
    max_bytes: u64,
) -> Result<Vec<u8>, PictureError> {
    let damaged = |_| PictureError::Damaged;
    // Making the decoder reads headers only.
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .map_err(damaged)?;
    let (width, height) = decoder.dimensions();
    check_size(width, height, max_pixels)?;
    // The JPEG decoder fills in what is missing from a cut-off file instead of saying so.
    if format == ImageFormat::Jpeg && !jpeg_is_whole(bytes) {
        return Err(PictureError::Damaged);
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODER_ALLOC);
    decoder.set_limits(limits).map_err(damaged)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    picture.apply_orientation(orientation);
    let mut png = Bounded {
        bytes: Vec::new(),
        max: max_bytes,
        over: false,
    };
    let written = picture.write_with_encoder(PngEncoder::new(&mut png));
    // The PNG writer ends the file as it is dropped and ignores a failure there, so the buffer
    // says itself whether it refused anything.
    if png.over {
        return Err(PictureError::TooLargeAsPng);
    }
    written.map_err(|_| PictureError::Damaged)?;
    Ok(png.bytes)
}

/// Whether the marker stream reaches its end-of-image marker. Anything after it is allowed (phones
/// append data there). An EXIF thumbnail's own end marker sits inside a segment and is skipped.
fn jpeg_is_whole(bytes: &[u8]) -> bool {
    let mut at = 2;
    loop {
        // To the next marker: in entropy-coded data FF 00 is a plain FF byte, FF FF is fill.
        let Some(found) = bytes
            .get(at..)
            .and_then(|r| r.iter().position(|&b| b == 0xFF))
        else {
            return false;
        };
        at += found + 1;
        match bytes.get(at) {
            None => return false,
            Some(0xD9) => return true,
            // A fill byte: look at this FF again.
            Some(0xFF) => {}
            // A stuffed byte, TEM, a restart marker or another start: no length follows.
            Some(0x00 | 0x01 | 0xD0..=0xD8) => at += 1,
            Some(_) => {
                let Some(&[high, low]) = bytes.get(at + 1..at + 3) else {
                    return false;
                };
                at += 1 + usize::from(u16::from_be_bytes([high, low]));
            }
        }
    }
}

/// A buffer that refuses to grow past `max` bytes.
struct Bounded {
    bytes: Vec<u8>,
    max: u64,
    /// A write was refused.
    over: bool,
}

impl Write for Bounded {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = u64::try_from(self.bytes.len().saturating_add(buf.len())).unwrap_or(u64::MAX);
        if len > self.max {
            self.over = true;
            return Err(io::Error::other("the picture is over the limit"));
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Crafted pictures for the tests of this crate.
#[cfg(test)]
pub(crate) mod samples {
    use std::io::Cursor;

    use image::{Frame, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage, codecs::gif::GifEncoder};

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

    /// A few hundred bytes (or less) whose header claims a `60000 x 60000` picture (for WebP,
    /// whose sides have 14 bits, `16383 x 16383`), in each format.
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
                let flags = (flags & 0xF000_0000) | 0x3FFE | (0x3FFE << 14);
                bytes[21..25].copy_from_slice(&flags.to_le_bytes());
            }
            _ => {
                let mut png = Vec::new();
                let mut encoder = png::Encoder::new(&mut png, u32::from(side), u32::from(side));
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
            b"GIF89a\x04\x00\x03\x00\x00\x00\x00 rubbish",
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
        assert_eq!(convert(&bmp, MAX_PICTURE_PIXELS, exactly), Ok(Some(png)));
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
