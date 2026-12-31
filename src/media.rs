//! Portable, path-independent images. Only normalized pixels enter the notebook.
use image::{
    codecs::png::PngEncoder, DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder,
    ImageFormat, ImageReader, Limits, RgbaImage,
};
use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use std::{
    fmt,
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};

const FILE_LIMIT: usize = 20 * 1024 * 1024;
const DECODE_LIMIT: u64 = 128 * 1024 * 1024;
const INPUT_EDGE: u32 = 8192;
const PIXELS: u64 = 24_000_000;
const STORED_EDGE: u32 = 2048;
const INVALID: &str = "Das Bild ist beschädigt oder unvollständig.";
const LARGE: &str = "Bild zu groß. Maximal 20 MiB, 8.192 Pixel je Seite und 24 Megapixel.";

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub id: u64,
    // Sharing the canonical string keeps clones and repeated autosaves inexpensive.
    #[serde(serialize_with = "write_png", deserialize_with = "read_png")]
    png_base64: Arc<str>,
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Picture")
            .field("id", &self.id)
            .field("bytes", &self.bytes_len())
            .finish()
    }
}

impl Picture {
    pub fn from_path(id: u64, path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("Bild lässt sich nicht öffnen. {e}"))?;
        let info = file.metadata().map_err(|e| e.to_string())?;
        if !info.is_file() || info.len() > FILE_LIMIT as u64 {
            return Err(LARGE.into());
        }
        let mut bytes = Vec::with_capacity(info.len() as usize);
        file.take(FILE_LIMIT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Bild lässt sich nicht lesen. {e}"))?;
        Self::new(id, decode(&bytes, false)?)
    }

    pub fn new(id: u64, image: RgbaImage) -> Result<Self, String> {
        check_size(image.width(), image.height())?;
        let image = if image.width().max(image.height()) > STORED_EDGE {
            thumbnail(&image)
        } else {
            image
        };
        Ok(Self {
            id,
            png_base64: encode_png(&image)?,
        })
    }

    pub fn decoded(&self) -> Result<RgbaImage, String> {
        decode(&unbase64(&self.png_base64)?, true)
    }

    pub fn bytes_len(&self) -> usize {
        self.png_base64.len() / 4 * 3
            - usize::from(self.png_base64.ends_with('='))
            - usize::from(self.png_base64.ends_with("=="))
    }
}

// Downscale in one pass, weighting RGB by opacity. Averaging the four
// channels independently lets hidden colors bleed into transparent edges.
fn thumbnail(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    let edge = w.max(h);
    let scaled = |side: u32| ((side * STORED_EDGE + edge / 2) / edge).max(1);
    let (width, height) = (scaled(w), scaled(h));
    RgbaImage::from_fn(width, height, |x, y| {
        let left = (x * w).div_ceil(width);
        let right = ((x + 1) * w).div_ceil(width);
        let top = (y * h).div_ceil(height);
        let bottom = ((y + 1) * h).div_ceil(height);
        let mut rgb = [0u32; 3];
        let mut alpha = 0u32;
        for row in top..bottom {
            for col in left..right {
                let pixel = image[(col, row)];
                let a = u32::from(pixel[3]);
                alpha += a;
                for (sum, &channel) in rgb.iter_mut().zip(pixel.0.iter()) {
                    *sum += u32::from(channel) * a;
                }
            }
        }
        if alpha == 0 {
            return image::Rgba([0; 4]);
        }
        let count = (right - left) * (bottom - top);
        let [r, g, b] = rgb.map(|sum| ((sum + alpha / 2) / alpha) as u8);
        image::Rgba([r, g, b, ((alpha + count / 2) / count) as u8])
    })
}

fn write_png<S: Serializer>(s: &str, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(s)
}

fn read_png<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Arc<str>, D::Error> {
    // A plaintext import is untrusted. Decode and re-encode so even valid images
    // cannot bring EXIF, comments, source paths or trailing data into the store.
    let text = String::deserialize(deserializer)?;
    let bytes = unbase64(&text).map_err(D::Error::custom)?;
    let image = decode(&bytes, true).map_err(D::Error::custom)?;
    encode_png(&image).map_err(D::Error::custom)
}

fn encode_png(image: &RgbaImage) -> Result<Arc<str>, String> {
    let (w, h) = image.dimensions();
    let mut png = Vec::new();
    // An ImageBuffer may own more memory than its visible pixels.
    PngEncoder::new(&mut png)
        .write_image(
            &image.as_raw()[..(w * h * 4) as usize],
            w,
            h,
            ExtendedColorType::Rgba8,
        )
        .map_err(|_| "Bild konnte nicht gespeichert werden.")?;
    if png.len() > FILE_LIMIT {
        return Err(LARGE.into());
    }
    Ok(base64(&png).into())
}

pub(crate) fn check_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err(INVALID.into());
    }
    if w.max(h) > INPUT_EDGE || u64::from(w) * u64::from(h) > PIXELS {
        return Err(LARGE.into());
    }
    Ok(())
}

fn decode(bytes: &[u8], stored: bool) -> Result<RgbaImage, String> {
    if bytes.len() > FILE_LIMIT {
        return Err(LARGE.into());
    }
    let format = match image::guess_format(bytes) {
        Ok(ImageFormat::Png) => {
            check_png_end(bytes)?;
            ImageFormat::Png
        }
        Ok(ImageFormat::Jpeg) if !stored => ImageFormat::Jpeg,
        Ok(ImageFormat::WebP) if !stored => {
            check_riff(bytes)?;
            ImageFormat::WebP
        }
        _ => return Err("Bitte ein Bild im Format PNG, JPEG oder WebP wählen.".into()),
    };
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    let edge = if stored { STORED_EDGE } else { INPUT_EDGE };
    limits.max_image_width = Some(edge);
    limits.max_image_height = Some(edge);
    limits.max_alloc = Some(DECODE_LIMIT);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| match e {
        image::ImageError::Limits(_) => LARGE,
        _ => INVALID,
    })?;
    let (w, h) = decoder.dimensions();
    check_size(w, h)?;
    // Decoder scratch limits are best effort. Independently bound the output.
    if decoder.total_bytes() > DECODE_LIMIT {
        return Err(LARGE.into());
    }
    let orientation = decoder.orientation().map_err(|_| INVALID)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    image.apply_orientation(orientation);
    Ok(image.into_rgba8())
}

// The decoder may stop after the last row, accepting even a truncated
// backup. Walk chunk boundaries to the required zero-length IEND chunk.
fn check_png_end(bytes: &[u8]) -> Result<(), String> {
    const END: &[u8] = b"\0\0\0\0IEND\xae\x42\x60\x82";
    let mut chunks = bytes.get(8..).ok_or(INVALID)?;
    while let Some(header) = chunks.first_chunk::<8>() {
        if &header[4..] == b"IEND" {
            return chunks
                .starts_with(END)
                .then_some(())
                .ok_or_else(|| INVALID.into());
        }
        let len = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        chunks = chunks.get(12 + len..).ok_or(INVALID)?;
    }
    Err(INVALID.into())
}

// Bound every declared WebP metadata block before asking for EXIF orientation.
fn check_riff(bytes: &[u8]) -> Result<(), String> {
    let size = |b: &[u8]| u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
    if bytes.len() < 12 || size(bytes) + 8 != bytes.len() {
        return Err(INVALID.into());
    }
    let mut rest = &bytes[12..];
    while !rest.is_empty() {
        if rest.len() < 8 {
            return Err(INVALID.into());
        }
        let len = size(rest);
        rest = rest.get(8 + len + len % 2..).ok_or(INVALID)?;
    }
    Ok(())
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let word = u32::from_be_bytes([
            0,
            group[0],
            group.get(1).copied().unwrap_or(0),
            group.get(2).copied().unwrap_or(0),
        ]);
        for i in 0..4 {
            out.push(if i > group.len() {
                '='
            } else {
                ALPHABET[((word >> (18 - 6 * i)) & 63) as usize] as char
            });
        }
    }
    out
}

fn unbase64(text: &str) -> Result<Vec<u8>, &'static str> {
    const LUT: [u8; 256] = {
        let mut map = [255; 256];
        let mut i = 0;
        while i < 64 {
            map[ALPHABET[i] as usize] = i as u8;
            i += 1;
        }
        map
    };
    if text.len() > FILE_LIMIT.div_ceil(3) * 4 {
        return Err(LARGE);
    }
    if !text.len().is_multiple_of(4) {
        return Err(INVALID);
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for (index, block) in text.as_bytes().as_chunks::<4>().0.iter().enumerate() {
        let mut word = 0u32;
        let mut pad = 0;
        for &ch in block {
            word <<= 6;
            if ch == b'=' {
                pad += 1;
                if pad > 2 || index + 1 != text.len() / 4 {
                    return Err(INVALID);
                }
            } else {
                let digit = LUT[ch as usize];
                if pad != 0 || digit == 255 {
                    return Err(INVALID);
                }
                word |= u32::from(digit);
            }
        }
        if (pad == 2 && word & 0xffff != 0) || (pad == 1 && word & 0xff != 0) {
            return Err(INVALID);
        }
        out.extend_from_slice(&word.to_be_bytes()[1..4 - pad]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{
        codecs::{jpeg::JpegEncoder, webp::WebPEncoder},
        Rgba,
    };

    #[test]
    fn base64_vectors_and_invalid_padding() {
        for (n, expected) in [
            "", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy",
        ]
        .iter()
        .enumerate()
        {
            let input = &b"foobar"[..n];
            assert_eq!(base64(input), *expected);
            assert_eq!(unbase64(expected).unwrap(), input);
        }
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(unbase64(&base64(&all)).unwrap(), all);
        for bad in [
            "=", "****", "a=a=", "a===", "====", "aabb ==", "Zh==", "Zm9=", "AA==cdef",
        ] {
            assert!(unbase64(bad).is_err());
        }
    }

    #[test]
    fn transparent_png_json_roundtrip() {
        let pixels = RgbaImage::from_raw(2, 1, vec![2, 6, 7, 128, 99, 0, 9, 0]).unwrap();
        let picture = Picture::new(12, pixels.clone()).unwrap();
        let json = serde_json::to_string(&picture).unwrap();
        assert!(json.contains("iVBOR"));
        let decoded: Picture = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, picture);
        assert_eq!(decoded.decoded().unwrap(), pixels);
        assert_eq!(
            picture.bytes_len(),
            unbase64(&picture.png_base64).unwrap().len()
        );
    }

    #[test]
    fn jpeg_orientation_is_applied_and_metadata_dropped() {
        // Little-endian TIFF directory with EXIF orientation 6 (clockwise).
        let mut exif = vec![
            73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ];
        exif.extend_from_slice(b"private-source");
        let mut jpeg = Vec::new();
        let mut encoder = JpegEncoder::new(&mut jpeg);
        encoder.set_exif_metadata(exif).unwrap();
        encoder
            .write_image(&[90; 18], 3, 2, ExtendedColorType::Rgb8)
            .unwrap();
        let pixels = decode(&jpeg, false).unwrap();
        assert_eq!(pixels.dimensions(), (2, 3));
        let picture = Picture::new(1, pixels).unwrap();
        let bytes = unbase64(&picture.png_base64).unwrap();
        assert!(!bytes.windows(14).any(|s| s == b"private-source"));
        assert_eq!(image::guess_format(&bytes).unwrap(), ImageFormat::Png);
    }

    #[test]
    fn webp_import_and_invalid_chunk_lengths() {
        let mut bytes = Vec::new();
        WebPEncoder::new_lossless(&mut bytes)
            .write_image(&[11, 22, 33, 44], 1, 1, ExtendedColorType::Rgba8)
            .unwrap();
        let pixels = decode(&bytes, false).unwrap();
        assert_eq!(pixels.get_pixel(0, 0), &Rgba([11, 22, 33, 44]));
        bytes[16..20].fill(255);
        assert!(decode(&bytes, false).is_err());
    }

    #[test]
    fn scaling_limits_and_corrupt_import() {
        assert!(check_size(8000, 4000).is_err());
        assert!(Picture::new(1, RgbaImage::new(0, 7)).is_err());
        assert!(Picture::new(1, RgbaImage::new(INPUT_EDGE + 1, 1)).is_err());
        let scaled = Picture::new(2, RgbaImage::new(4096, 6)).unwrap();
        assert_eq!(scaled.decoded().unwrap().dimensions(), (2048, 3));
        assert!(decode(b"not an image", false).is_err());
        assert!(decode(b"\x89PNG\r\n\x1a\n", false).is_err());
        assert!(serde_json::from_str::<Picture>(r#"{"id":2,"png_base64":"YWJjZA=="}"#).is_err());
        assert!(Picture::from_path(
            3,
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("src/media.rs")
                .as_path()
        )
        .is_err());
    }

    #[test]
    fn scaling_does_not_mix_hidden_colors_into_visible_pixels() {
        let input = RgbaImage::from_fn(4096, 2, |x, _| {
            if x % 2 == 0 {
                Rgba([255, 0, 0, 0])
            } else {
                Rgba([0, 90, 234, 255])
            }
        });
        let thumbnail = Picture::new(1, input).unwrap().decoded().unwrap();
        assert_eq!(thumbnail.dimensions(), (2048, 1));
        assert_eq!(thumbnail[(0, 0)], Rgba([0, 90, 234, 128]));
    }

    #[test]
    fn scaling_preserves_thin_portraits_and_translucent_pixel_values() {
        let tint = Rgba([251, 17, 103, 1]);
        for (w, h, expected) in [
            (1, 8192, (1, 2048)),
            (4097, 7, (2048, 3)),
            (3, 4096, (2, 2048)),
        ] {
            let picture = Picture::new(1, RgbaImage::from_pixel(w, h, tint)).unwrap();
            let output = picture.decoded().unwrap();
            assert_eq!(output.dimensions(), expected);
            assert!(output.pixels().all(|pixel| *pixel == tint));
        }
    }

    #[test]
    fn visible_rgba_pixels_survive_while_extra_buffer_and_png_data_are_stripped() {
        let mut bytes = vec![37, 76, 254, 228];
        bytes.extend_from_slice(b"unused buffer");
        let input = RgbaImage::from_raw(1, 1, bytes).unwrap();
        let picture = Picture::new(1, input).unwrap();
        assert_eq!(picture.decoded().unwrap().as_raw(), &[37, 76, 254, 228]);
        let mut png = unbase64(&picture.png_base64).unwrap();
        png.extend_from_slice(b"trailing metadata");
        let data = serde_json::json!({"id": 1, "png_base64": base64(&png)});
        assert_eq!(serde_json::from_value::<Picture>(data).unwrap(), picture);
    }

    #[test]
    fn reject_incomplete_png_in_a_backup() {
        let png = encode_png(&RgbaImage::new(2, 2)).unwrap();
        let bytes = unbase64(&png).unwrap();
        for missing in [1, 12] {
            let text = base64(&bytes[..bytes.len() - missing]);
            let backup = serde_json::json!({"id": 1, "png_base64": text});
            assert!(serde_json::from_value::<Picture>(backup).is_err());
        }
        let mut damaged = bytes.clone();
        *damaged.last_mut().unwrap() ^= 1;
        assert!(decode(&damaged, false).is_err());
        damaged[8..12].fill(255);
        assert!(decode(&damaged, false).is_err());
    }
}
