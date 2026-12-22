//! Pictures an Image item takes. A PNG is kept byte for byte; a JPEG, WebP, GIF (its first frame)
//! or BMP is decoded and written as PNG, the only form an Image item stores. A JPEG's or WebP's
//! EXIF orientation is applied, so a phone photo does not come out on its side; the rest of its
//! metadata is not kept. An animated GIF or WebP that arrives without being chosen as a picture is
//! left as the file it is ([`still_png`]).
//!
//! Every file is treated as hostile: sizes in its headers are checked before a buffer of that size
//! is made, the PNG made of it has the attachment limit, and a file that is cut off or does not
//! decode is refused. Nothing here logs.

use std::{
    borrow::Cow,
    io::{self, Cursor, Write},
    ops::Range,
};

use image::{
    DynamicImage, GrayImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbImage,
    codecs::png::PngEncoder, metadata::Orientation,
};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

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
    match guarded(|| convert(&bytes, MAX_PICTURE_PIXELS, max_bytes)) {
        Ok(None) => Ok(bytes),
        Ok(Some(png)) => Ok(png),
        Err(e) => Err((e, bytes)),
    }
}

/// [`into_png`] for what arrives without being chosen as a picture (a capture, a drop, the
/// Explorer entry): an animated GIF or WebP is not one, as a PNG would stop it.
///
/// # Errors
///
/// The bytes, to be kept as they are.
pub fn still_png(bytes: Vec<u8>) -> Result<Vec<u8>, Vec<u8>> {
    if is_animated(&bytes) {
        return Err(bytes);
    }
    into_png(bytes).map_err(|(_, bytes)| bytes)
}

/// Whether `bytes` are a GIF of more than one frame or an animated WebP. Nothing is decoded.
#[must_use]
pub fn is_animated(bytes: &[u8]) -> bool {
    match format_of(bytes) {
        Some(ImageFormat::Gif) => gif_frames(bytes).nth(1).is_some(),
        Some(ImageFormat::WebP) => webp_chunks(bytes)
            .is_some_and(|c| c.iter().any(|(name, _)| matches!(name, b"ANIM" | b"ANMF"))),
        _ => false,
    }
}

/// A decoder meets files made to break it: a panic in one is a refusal like any other. (The
/// release build unwinds; the crash log still records it.)
fn guarded<T>(work: impl FnOnce() -> Result<T, PictureError>) -> Result<T, PictureError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .unwrap_or(Err(PictureError::Damaged))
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
    let (mut picture, orientation) = if format == ImageFormat::Jpeg {
        decode_jpeg(bytes, max_pixels)?
    } else {
        decode(bytes, format, max_pixels)?
    };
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

/// The pixels of a WebP, GIF or BMP, and how to turn them.
fn decode(
    bytes: &[u8],
    format: ImageFormat,
    max_pixels: u64,
) -> Result<(DynamicImage, Orientation), PictureError> {
    let damaged = |_| PictureError::Damaged;
    let mut orientation = Orientation::NoTransforms;
    if format == ImageFormat::WebP {
        // The orientation is read from the bytes here: the decoder's own reader makes a buffer of
        // whatever length the chunk claims.
        let chunks = webp_chunks(bytes).ok_or(PictureError::Damaged)?;
        check_lossy_frames(&chunks, max_pixels)?;
        orientation = chunks
            .iter()
            .find(|(name, _)| name == b"EXIF")
            .and_then(|(_, exif)| Orientation::from_exif_chunk(exif))
            .unwrap_or(orientation);
    }
    // Making the decoder reads headers only.
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .map_err(damaged)?;
    let (width, height) = decoder.dimensions();
    check_size(width, height, max_pixels)?;
    // A GIF's frame has a size of its own, and a buffer of that size is made for it.
    if format == ImageFormat::Gif
        && let Some((width, height)) = gif_frames(bytes).next()
        && u64::from(width) * u64::from(height) > max_pixels
    {
        return Err(PictureError::TooManyPixels);
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODER_ALLOC);
    decoder.set_limits(limits).map_err(damaged)?;
    let picture = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    Ok((picture, orientation))
}

/// What is written before a JPEG's end marker to see whether its decoder reads on.
const FILLER: [u8; 4096] = [0x55; 4096];

/// The pixels of a JPEG that holds all of them, and how to turn them.
fn decode_jpeg(bytes: &[u8], max_pixels: u64) -> Result<(DynamicImage, Orientation), PictureError> {
    let (tidy, end) = tidy_jpeg(bytes).ok_or(PictureError::Damaged)?;
    let side = usize::from(u16::MAX);
    let options = DecoderOptions::default()
        .set_max_width(side)
        .set_max_height(side);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
        ZCursor::new(tidy.as_ref()),
        options.set_strict_mode(true),
    );
    decoder
        .decode_headers()
        .map_err(|_| PictureError::Damaged)?;
    let (width, height) = decoder.dimensions().ok_or(PictureError::Damaged)?;
    let (width, height) = (
        u32::try_from(width).map_err(|_| PictureError::TooManyPixels)?,
        u32::try_from(height).map_err(|_| PictureError::TooManyPixels)?,
    );
    check_size(width, height, max_pixels)?;
    let grey = decoder.input_colorspace() == Some(ColorSpace::Luma);
    let colour = if grey {
        ColorSpace::Luma
    } else {
        ColorSpace::RGB
    };
    decoder.set_options(
        options
            .set_strict_mode(true)
            .jpeg_set_out_colorspace(colour),
    );
    let orientation = decoder
        .exif()
        .and_then(|exif| Orientation::from_exif_chunk(exif))
        .unwrap_or(Orientation::NoTransforms);
    let pixels = decoder.decode().map_err(|_| PictureError::Damaged)?;

    // Once the decoder meets a marker it makes up whatever it still lacks, without a word, even
    // when strict. With filler before the end marker, only a picture that ran out of data reads
    // it, and comes out different.
    let mut filled = Vec::with_capacity(end + FILLER.len() + 2);
    filled.extend_from_slice(&tidy[..end]);
    filled.extend_from_slice(&FILLER);
    filled.extend_from_slice(&[0xFF, 0xD9]);
    let mut again = zune_jpeg::JpegDecoder::new_with_options(
        ZCursor::new(filled.as_slice()),
        options
            .set_strict_mode(false)
            .jpeg_set_out_colorspace(colour),
    );
    if again.decode().ok().as_ref() != Some(&pixels) {
        return Err(PictureError::Damaged);
    }

    let picture = if grey {
        GrayImage::from_raw(width, height, pixels).map(DynamicImage::ImageLuma8)
    } else {
        RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8)
    };
    Ok((picture.ok_or(PictureError::Damaged)?, orientation))
}

/// `bytes` without stray bytes between the header segments (some writers pad there, which the
/// strict decoder refuses), and where the end-of-image marker starts. `None`: there is none, so
/// the file is cut off. Anything after the marker is allowed (phones append data there); an EXIF
/// thumbnail's own end marker sits inside a segment and is skipped.
fn tidy_jpeg(bytes: &[u8]) -> Option<(Cow<'_, [u8]>, usize)> {
    let mut stray = Vec::new();
    let mut header = true;
    let mut at = 2;
    loop {
        // To the next marker: an FF, maybe more as fill, and its code.
        let start = at + bytes.get(at..)?.iter().position(|&b| b == 0xFF)?;
        let mut code = start + 1;
        while *bytes.get(code)? == 0xFF {
            code += 1;
        }
        if header && start > at {
            stray.push(at..start);
        }
        at = code + 1;
        match bytes[code] {
            0xD9 => {
                if stray.is_empty() {
                    return Some((Cow::Borrowed(bytes), start));
                }
                let dropped: usize = stray.iter().map(ExactSizeIterator::len).sum();
                return Some((Cow::Owned(without(bytes, &stray)), start - dropped));
            }
            // FF 00 is a plain FF byte in the picture's data, and stray among the headers.
            0x00 if header => stray.push(start..at),
            // No length follows: a stuffed byte, TEM, a restart marker or another start.
            0x00 | 0x01 | 0xD0..=0xD8 => {}
            marker => {
                let length = bytes.get(at..at + 2)?;
                at += usize::from(u16::from_be_bytes([length[0], length[1]]));
                header &= marker != 0xDA;
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many bytes [`keep`] has copied on this thread: the work a test can count.
    static COPIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn keep(out: &mut Vec<u8>, bytes: &[u8]) {
    #[cfg(test)]
    COPIED.with(|copied| copied.set(copied.get() + bytes.len()));
    out.extend_from_slice(bytes);
}

/// `bytes` without the ranges `stray` (in order, none overlapping). Each byte kept is copied once,
/// however many ranges there are.
fn without(bytes: &[u8], stray: &[Range<usize>]) -> Vec<u8> {
    let mut kept = Vec::with_capacity(bytes.len());
    let mut from = 0;
    for range in stray {
        keep(&mut kept, &bytes[from..range.start]);
        from = range.end;
    }
    keep(&mut kept, &bytes[from..]);
    kept
}

/// The sizes of a GIF's frames, as far as its blocks can be followed, without decoding any.
fn gif_frames(bytes: &[u8]) -> impl Iterator<Item = (u16, u16)> + '_ {
    // The length of the colour table a flags byte announces.
    let table = |flags: u8| {
        if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 7) + 1)
        }
    };
    // After the header, the screen and its colour table.
    let mut at = 13 + bytes.get(10).map_or(0, |&flags| table(flags));
    std::iter::from_fn(move || {
        loop {
            match *bytes.get(at)? {
                // An extension: introducer, label, data.
                0x21 => at = after_sub_blocks(bytes, at + 2)?,
                // A frame: introducer, left, top, width, height, flags, colour table, code size,
                // data. A frame cut off in its data still counts.
                0x2C => {
                    let h = bytes.get(at + 5..at + 10)?;
                    at = after_sub_blocks(bytes, at + 11 + table(h[4])).unwrap_or(bytes.len());
                    return Some((
                        u16::from_le_bytes([h[0], h[1]]),
                        u16::from_le_bytes([h[2], h[3]]),
                    ));
                }
                _ => return None,
            }
        }
    })
}

/// Where the run of GIF data sub-blocks starting at `at` ends.
fn after_sub_blocks(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let length = usize::from(*bytes.get(at)?);
        at += 1 + length;
        if length == 0 {
            return Some(at);
        }
    }
}

/// The lossy frames of a WebP give their own size, and are made before the decoder holds it
/// against the canvas (inside an animation, not always even then): each is checked here first.
fn check_lossy_frames(chunks: &[([u8; 4], &[u8])], max_pixels: u64) -> Result<(), PictureError> {
    // After a frame tag and a start code, 14 bits each.
    let size = |frame: &[u8]| {
        let side = |at: usize| {
            let two = frame.get(at..at + 2)?;
            Some(u64::from(u16::from_le_bytes([two[0], two[1]]) & 0x3FFF))
        };
        Some((side(6)?, side(8)?))
    };
    for &(name, data) in chunks {
        // An animation's frame says its size less one, then holds chunks of its own.
        let (frames, said) = match &name {
            b"VP8 " => (vec![data], None),
            b"ANMF" => {
                let three = |at: usize| {
                    let n = data.get(at..at + 3)?;
                    Some(u64::from(u32::from_le_bytes([n[0], n[1], n[2], 0])) + 1)
                };
                let said = three(6).zip(three(9)).ok_or(PictureError::Damaged)?;
                let mut frames = sub_chunks(data, 16, "VP8 ");
                frames.extend(after_alpha(data));
                (frames, Some(said))
            }
            _ => continue,
        };
        for frame in frames {
            // A real frame is longer than what says its size.
            let (width, height) = size(frame).ok_or(PictureError::Damaged)?;
            if width * height > max_pixels {
                return Err(PictureError::TooManyPixels);
            }
            if said.is_some_and(|said| said != (width, height)) {
                return Err(PictureError::Damaged);
            }
        }
    }
    Ok(())
}

/// When an animation's frame starts with an alpha plane, the decoder takes the next chunk for the
/// picture whatever it is called: that chunk's contents.
fn after_alpha(data: &[u8]) -> Option<&[u8]> {
    let header = data.get(16..24)?;
    if header[..4] != *b"ALPH" {
        return None;
    }
    let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let size = usize::try_from(size).ok()?;
    let next = 24_usize.checked_add(size)?.checked_add(size & 1)?;
    data.get(next.checked_add(8)?..)
}

/// The contents of the chunks called `name` from `at` on, as far as they can be followed.
fn sub_chunks<'a>(data: &'a [u8], mut at: usize, name: &str) -> Vec<&'a [u8]> {
    let mut found = Vec::new();
    while let Some(header) = data.get(at..at + 8) {
        let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        let rest = &data[at + 8..];
        if header[..4] == *name.as_bytes() {
            // A frame cut short still says its size.
            found.push(&rest[..size.min(rest.len())]);
        }
        at = at.saturating_add(8 + size.min(rest.len()) + (size & 1));
    }
    found
}

/// The chunks of a WebP its decoder can come to, by name and content. `None` when one claims more
/// than the file holds: the decoder makes buffers of the claimed length.
fn webp_chunks(bytes: &[u8]) -> Option<Vec<([u8; 4], &[u8])>> {
    let number = |at: usize| {
        let four = <[u8; 4]>::try_from(bytes.get(at..at + 4)?).ok()?;
        usize::try_from(u32::from_le_bytes(four)).ok()
    };
    // Only the extended form has more than one chunk to follow, and its decoder follows them a
    // little past the RIFF size: by the length of the first. Further on is appended data.
    let limit = if bytes.get(12..16) == Some(b"VP8X") {
        let first = number(16)?;
        number(4)?
            .saturating_add(8)
            .saturating_add(first.saturating_add(first & 1))
    } else {
        13
    };
    let mut chunks = Vec::new();
    let mut at = 12;
    while at < limit && at.saturating_add(8) <= bytes.len() {
        let name = <[u8; 4]>::try_from(&bytes[at..at + 4]).ok()?;
        let size = number(at + 4)?;
        chunks.push((name, bytes[at + 8..].get(..size)?));
        at += 8 + size + (size & 1);
    }
    Some(chunks)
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
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend(tiff_orientation(orientation));
        let len = u16::try_from(exif.len() + 2).expect("short");
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&exif);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    /// A picture of noise, so that every block of its JPEG holds data of its own.
    pub(crate) fn noise_jpeg(width: u32, height: u32) -> Vec<u8> {
        let mut state = 7_u32;
        let rgb = RgbImage::from_fn(width, height, |_, _| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [a, b, c, _] = state.to_be_bytes();
            Rgb([a, b, c])
        });
        let mut out = Cursor::new(Vec::new());
        rgb.write_to(&mut out, ImageFormat::Jpeg).expect("encode");
        out.into_inner()
    }

    /// One RIFF chunk, padded to an even length.
    pub(crate) fn chunk(name: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = name.to_vec();
        out.extend_from_slice(&u32::try_from(data.len()).expect("short").to_le_bytes());
        out.extend_from_slice(data);
        out.resize(out.len() + data.len() % 2, 0);
        out
    }

    /// An extended WebP of a `width` x `height` canvas holding `chunks`.
    pub(crate) fn extended_webp(flags: u8, width: u32, height: u32, chunks: &[u8]) -> Vec<u8> {
        let mut header = vec![flags, 0, 0, 0];
        header.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
        header.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
        let mut body = b"WEBP".to_vec();
        body.extend(chunk(*b"VP8X", &header));
        body.extend_from_slice(chunks);
        chunk(*b"RIFF", &body)
    }

    /// The one image chunk of a lossless still WebP.
    pub(crate) fn vp8l_chunk(width: u32, height: u32) -> Vec<u8> {
        picture(ImageFormat::WebP, width, height)[12..].to_vec()
    }

    /// An animated WebP of two frames.
    pub(crate) fn two_frame_webp() -> Vec<u8> {
        let mut frame = vec![0; 6];
        frame.extend_from_slice(&[3, 0, 0, 2, 0, 0, 100, 0, 0, 0]);
        frame.extend(vp8l_chunk(4, 3));
        let mut chunks = chunk(*b"ANIM", &[0; 6]);
        chunks.extend(chunk(*b"ANMF", &frame));
        chunks.extend(chunk(*b"ANMF", &frame));
        extended_webp(0x02, 4, 3, &chunks)
    }

    /// The TIFF block of an EXIF segment asking for the given orientation.
    pub(crate) fn tiff_orientation(orientation: u8) -> Vec<u8> {
        let mut tiff = b"II*\0\x08\0\0\0\x01\0".to_vec();
        tiff.extend_from_slice(&[0x12, 0x01, 3, 0, 1, 0, 0, 0, orientation, 0, 0, 0]);
        tiff.extend_from_slice(&[0, 0, 0, 0]);
        tiff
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
    use super::samples::{
        CONVERTED, chunk, extended_webp, huge, noise_jpeg, picture, tiff_orientation, turned_jpeg,
        two_frame_gif, two_frame_webp, vp8l_chunk,
    };
    use super::*;

    const PROGRESSIVE: &[u8] = include_bytes!("../tests/fixtures/pictures/progressive.jpg");
    const RESTARTS: &[u8] = include_bytes!("../tests/fixtures/pictures/restarts-420.jpg");
    const GREY: &[u8] = include_bytes!("../tests/fixtures/pictures/grey.jpg");
    const CMYK: &[u8] = include_bytes!("../tests/fixtures/pictures/cmyk.jpg");

    fn refusal(bytes: &[u8]) -> Option<PictureError> {
        into_png(bytes.to_vec()).err().map(|(why, _)| why)
    }

    /// `jpeg` without what lies between `from` and its end marker, the marker kept.
    fn cut_but_closed(jpeg: &[u8], from: usize) -> Vec<u8> {
        let mut cut = jpeg[..from].to_vec();
        cut.extend_from_slice(&[0xFF, 0xD9]);
        cut
    }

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

    #[test]
    fn a_webp_chunk_claiming_more_than_the_file_holds_is_refused() {
        // EXIF is read into a buffer of the length its header claims (up to 4 GiB).
        for claimed in [0xFFFF_FFF0_u32, 0x4000_0000, 19] {
            let mut exif = chunk(*b"EXIF", &tiff_orientation(1)[..18]);
            exif[4..8].copy_from_slice(&claimed.to_le_bytes());
            let mut chunks = vp8l_chunk(4, 3);
            chunks.extend(exif);
            let webp = extended_webp(0x08, 4, 3, &chunks);
            assert_eq!(refusal(&webp), Some(PictureError::Damaged), "{claimed}");
        }
        // A RIFF size that stops short does not hide the chunk from the decoder.
        let mut exif = chunk(*b"EXIF", &tiff_orientation(1));
        exif[4..8].copy_from_slice(&0xFFFF_FFF0_u32.to_le_bytes());
        let mut chunks = vp8l_chunk(4, 3);
        chunks.extend(&exif);
        let mut webp = extended_webp(0x08, 4, 3, &chunks);
        let short = u32::try_from(webp.len() - 8 - exif.len()).expect("small");
        webp[4..8].copy_from_slice(&short.to_le_bytes());
        assert_eq!(
            refusal(&webp),
            Some(PictureError::Damaged),
            "short RIFF size"
        );
    }

    #[test]
    fn a_webp_marked_as_turned_comes_out_upright() {
        let mut chunks = vp8l_chunk(16, 8);
        chunks.extend(chunk(*b"EXIF", &tiff_orientation(6)));
        let png = into_png(extended_webp(0x08, 16, 8, &chunks)).expect("converted");
        assert_eq!(decoded(&png).dimensions(), (8, 16));
    }

    #[test]
    fn a_jpeg_damaged_inside_is_refused_though_its_end_marker_is_there() {
        let jpeg = noise_jpeg(64, 64);
        assert!(into_png(jpeg.clone()).is_ok());
        let (middle, end) = (jpeg.len() / 2, jpeg.len() - 2);
        for from in [middle, end - 400, end - 40, end - 6] {
            assert_eq!(
                refusal(&cut_but_closed(&jpeg, from)),
                Some(PictureError::Damaged),
                "cut at {from} of {end}"
            );
        }
        // A piece missing from the middle.
        let mut holed = jpeg[..middle].to_vec();
        holed.extend_from_slice(&jpeg[middle + 500..]);
        assert_eq!(refusal(&holed), Some(PictureError::Damaged), "hole");
        // Codes no table holds, and a marker where none belongs.
        let mut bad_codes = jpeg.clone();
        for pair in bad_codes[middle..middle + 64].chunks_mut(2) {
            pair.copy_from_slice(&[0xFF, 0x00]);
        }
        assert_eq!(refusal(&bad_codes), Some(PictureError::Damaged), "codes");
        let mut marked = jpeg;
        marked[middle..middle + 2].copy_from_slice(&[0xFF, 0xC7]);
        assert_eq!(refusal(&marked), Some(PictureError::Damaged), "marker");
    }

    #[test]
    fn a_cut_off_progressive_jpeg_is_refused_though_its_end_marker_is_there() {
        for jpeg in [PROGRESSIVE, RESTARTS] {
            let cut = cut_but_closed(jpeg, jpeg.len() - 60);
            assert_eq!(refusal(&cut), Some(PictureError::Damaged));
        }
    }

    #[test]
    fn jpegs_as_cameras_and_editors_write_them_still_load() {
        for (name, jpeg) in [
            ("progressive", PROGRESSIVE),
            ("restart markers, 4:2:0", RESTARTS),
            ("grey", GREY),
            ("CMYK", CMYK),
        ] {
            let png = into_png(jpeg.to_vec()).unwrap_or_else(|(e, _)| panic!("{name}: {e:?}"));
            assert_eq!(decoded(&png).dimensions(), (48, 32), "{name}");
        }
        // Stray bytes between header segments, and fill bytes before a marker.
        let jpeg = noise_jpeg(16, 16);
        let at = 4 + usize::from(u16::from_be_bytes([jpeg[4], jpeg[5]]));
        for stray in [&[0; 1][..], &[0; 8], &[0xFF; 3]] {
            let mut padded = jpeg.clone();
            padded.splice(at..at, stray.iter().copied());
            assert_eq!(refusal(&padded), None, "{stray:?}");
        }
    }

    #[test]
    fn a_gif_frame_far_larger_than_its_screen_is_refused_before_it_is_made() {
        // A 1 x 1 screen and an 11000 x 11000 frame: 484 MB of buffer for a few bytes.
        let mut gif = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xFF\xFF\xFF".to_vec();
        gif.extend_from_slice(b"\x2C\0\0\0\0");
        gif.extend_from_slice(&11_000_u16.to_le_bytes());
        gif.extend_from_slice(&11_000_u16.to_le_bytes());
        gif.extend_from_slice(b"\0\x02\x02\x44\x01\0;");
        assert_eq!(refusal(&gif), Some(PictureError::TooManyPixels));
    }

    #[test]
    fn a_webp_frame_far_larger_than_its_canvas_is_refused_before_it_is_made() {
        // A lossy frame has a size of its own: a key frame header saying 16383 by 16383.
        let frame = [0x10, 0, 0, 0x9D, 0x01, 0x2A, 0xFF, 0x3F, 0xFF, 0x3F];
        let still = extended_webp(0, 1, 1, &chunk(*b"VP8 ", &frame));
        let mut anmf = vec![0; 16];
        anmf.extend(chunk(*b"VP8 ", &frame));
        let chunks = [chunk(*b"ANIM", &[0; 6]), chunk(*b"ANMF", &anmf)].concat();
        let animated = extended_webp(2, 1, 1, &chunks);
        for bytes in [still, animated] {
            let refused = into_png(bytes).map_err(|(why, _)| why);
            assert_eq!(refused, Err(PictureError::TooManyPixels));
        }
    }

    #[test]
    fn a_webp_animation_frame_of_another_size_than_it_says_is_refused() {
        // A 16 by 16 lossy frame, with an alpha plane, inside an animation frame that says 4 by 4.
        let lossy = &include_bytes!("../tests/fixtures/pictures/lossy-16.webp")[12..];
        let mut anmf = vec![0; 16];
        anmf[6] = 3;
        anmf[9] = 3;
        anmf.extend(chunk(*b"ALPH", &[0; 17]));
        anmf.extend_from_slice(lossy);
        let chunks = [chunk(*b"ANIM", &[0; 6]), chunk(*b"ANMF", &anmf)].concat();
        let bytes = extended_webp(0x12, 4, 4, &chunks);
        let refused = into_png(bytes).map_err(|(why, _)| why);
        assert_eq!(refused, Err(PictureError::Damaged));
    }

    #[test]
    fn the_frame_behind_an_alpha_plane_is_checked_whatever_it_is_called() {
        // The decoder takes the chunk after ALPH for the picture without looking at its name.
        let animated = |canvas: u32, name: &[u8; 4], frame: &[u8]| {
            let mut anmf = vec![0; 16];
            anmf[6] = 3;
            anmf[9] = 3;
            anmf.extend(chunk(*b"ALPH", &[0; 17]));
            anmf.extend(chunk(*name, frame));
            let chunks = [chunk(*b"ANIM", &[0; 6]), chunk(*b"ANMF", &anmf)].concat();
            extended_webp(0x12, canvas, canvas, &chunks)
        };
        let lossy = include_bytes!("../tests/fixtures/pictures/lossy-16.webp");
        let length = u32::from_le_bytes([lossy[16], lossy[17], lossy[18], lossy[19]]);
        let frame = &lossy[20..20 + usize::try_from(length).expect("small")];
        let refused = |bytes| into_png(bytes).map_err(|(why, _)| why);
        assert_eq!(
            refused(animated(4, b"XXXX", frame)),
            Err(PictureError::Damaged)
        );
        let mut huge = frame.to_vec();
        huge[6..10].copy_from_slice(&[0xFF, 0x3F, 0xFF, 0x3F]);
        assert_eq!(
            refused(animated(4, b"XXXX", &huge)),
            Err(PictureError::TooManyPixels)
        );
    }

    #[test]
    fn a_jpeg_padded_two_hundred_thousand_times_is_tidied_in_one_pass() {
        // Stray pairs among the headers, then megabytes of picture data: moving the data once
        // per pair would copy it two hundred thousand times over. The copying is counted.
        let jpeg = noise_jpeg(16, 16);
        let mut padded = jpeg[..2].to_vec();
        padded.extend([0xFF, 0x00].repeat(200_000));
        padded.extend_from_slice(&jpeg[2..jpeg.len() - 2]);
        padded.extend(vec![0x55; 4 << 20]);
        padded.extend_from_slice(&[0xFF, 0xD9]);
        let clean = jpeg.len() - 2 + (4 << 20);
        COPIED.with(|copied| copied.set(0));
        let (tidy, end) = tidy_jpeg(&padded).expect("whole");
        assert_eq!((tidy.len(), end), (clean + 2, clean));
        assert_eq!(COPIED.with(std::cell::Cell::get), clean + 2);
    }

    #[test]
    fn a_decoder_that_panics_is_a_plain_refusal() {
        let refused: Result<(), _> = guarded(|| panic!("a decoder gave up"));
        assert_eq!(refused, Err(PictureError::Damaged));
    }

    #[test]
    fn an_animation_that_arrives_by_itself_is_handed_back_whole() {
        let gif = two_frame_gif([255, 0, 0, 255], [0, 0, 255, 255]);
        let webp = two_frame_webp();
        for bytes in [gif, webp] {
            assert_eq!(still_png(bytes.clone()), Err(bytes.clone()));
            // Chosen as a picture, it gives its first frame.
            assert!(into_png(bytes).is_ok());
        }
        for format in CONVERTED.into_iter().chain([ImageFormat::Png]) {
            let png = still_png(picture(format, 8, 8)).expect("a still picture");
            assert_eq!(decoded(&png).dimensions(), (8, 8), "{format:?}");
        }
        assert_eq!(still_png(b"hello".to_vec()), Err(b"hello".to_vec()));
    }
}
