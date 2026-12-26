//! Small RGB and grey images, bilinear sampling and a PNG writer for the proof frames.
//!
//! The PNG writer stores the pixels uncompressed (deflate "stored" blocks), so it needs no
//! compression crate; a 640x194 proof frame is about 373 KB.

use std::io::Write;
use std::path::Path;

/// An 8-bit RGB image, rows top to bottom, 3 bytes per pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct RgbImage {
    /// Width in pixels.
    pub w: usize,
    /// Height in pixels.
    pub h: usize,
    /// `w * h * 3` bytes.
    pub data: Vec<u8>,
}

/// An 8-bit grey image, rows top to bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct GrayImage {
    /// Width in pixels.
    pub w: usize,
    /// Height in pixels.
    pub h: usize,
    /// `w * h` bytes.
    pub data: Vec<u8>,
}

impl RgbImage {
    /// A `w` by `h` image filled with one colour.
    pub fn filled(w: usize, h: usize, rgb: [u8; 3]) -> RgbImage {
        let mut data = Vec::with_capacity(w * h * 3);
        for _ in 0..w * h {
            data.extend_from_slice(&rgb);
        }
        RgbImage { w, h, data }
    }

    /// The pixel at (x, y).
    pub fn get(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    /// Sets the pixel at (x, y).
    pub fn set(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
        let i = (y * self.w + x) * 3;
        self.data[i..i + 3].copy_from_slice(&rgb);
    }

    /// Fills the part of the rectangle that lies inside the image.
    pub fn fill_rect(&mut self, x: i64, y: i64, w: i64, h: i64, rgb: [u8; 3]) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = ((x + w).max(0) as usize).min(self.w);
        let y1 = ((y + h).max(0) as usize).min(self.h);
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.set(xx, yy, rgb);
            }
        }
    }

    /// Grey by the BT.601 weights (0.299 R + 0.587 G + 0.114 B), as video "luma".
    pub fn to_gray(&self) -> GrayImage {
        let mut data = Vec::with_capacity(self.w * self.h);
        for p in self.data.as_chunks::<3>().0 {
            let y = (299 * p[0] as u32 + 587 * p[1] as u32 + 114 * p[2] as u32 + 500) / 1000;
            data.push(y as u8);
        }
        GrayImage {
            w: self.w,
            h: self.h,
            data,
        }
    }

    /// Bilinear sample at (x, y) in pixel-centre coordinates (pixel i covers i-0.5 to i+0.5);
    /// `None` outside the image.
    pub fn sample(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        let (x0, y0, fx, fy) = bilinear_cell(x, y, self.w, self.h)?;
        let mut out = [0.0f32; 3];
        for (c, o) in out.iter_mut().enumerate() {
            let p = |xx: usize, yy: usize| self.data[(yy * self.w + xx) * 3 + c] as f32;
            let top = p(x0, y0) * (1.0 - fx) + p(x0 + 1, y0) * fx;
            let bot = p(x0, y0 + 1) * (1.0 - fx) + p(x0 + 1, y0 + 1) * fx;
            *o = top * (1.0 - fy) + bot * fy;
        }
        Some(out)
    }

    /// Writes the image as an RGB PNG.
    pub fn write_png(&self, path: &Path) -> std::io::Result<()> {
        write_png(path, self.w, self.h, 2, &self.data)
    }
}

impl GrayImage {
    /// The pixel at (x, y).
    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.data[y * self.w + x]
    }

    /// Bilinear sample at (x, y) in pixel-centre coordinates; `None` outside the image.
    pub fn sample(&self, x: f64, y: f64) -> Option<f32> {
        let (x0, y0, fx, fy) = bilinear_cell(x, y, self.w, self.h)?;
        let p = |xx: usize, yy: usize| self.data[yy * self.w + xx] as f32;
        let top = p(x0, y0) * (1.0 - fx) + p(x0 + 1, y0) * fx;
        let bot = p(x0, y0 + 1) * (1.0 - fx) + p(x0 + 1, y0 + 1) * fx;
        Some(top * (1.0 - fy) + bot * fy)
    }

    /// Writes the image as a grey PNG.
    pub fn write_png(&self, path: &Path) -> std::io::Result<()> {
        write_png(path, self.w, self.h, 0, &self.data)
    }
}

/// The top-left pixel of the 2x2 block around (x, y) and the fractions; clamps at the last
/// row and column so that the very edge can still be sampled.
fn bilinear_cell(x: f64, y: f64, w: usize, h: usize) -> Option<(usize, usize, f32, f32)> {
    if w < 2 || h < 2 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    if x < -0.5 || y < -0.5 || x > w as f64 - 0.5 || y > h as f64 - 0.5 {
        return None;
    }
    let xc = x.clamp(0.0, (w - 1) as f64);
    let yc = y.clamp(0.0, (h - 1) as f64);
    let x0 = (xc.floor() as usize).min(w - 2);
    let y0 = (yc.floor() as usize).min(h - 2);
    Some((x0, y0, (xc - x0 as f64) as f32, (yc - y0 as f64) as f32))
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

fn crc32(chunks: &[&[u8]]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for chunk in chunks {
        for &b in *chunk {
            c = CRC_TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
    }
    c ^ 0xFFFF_FFFF
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out.extend_from_slice(&crc32(&[kind, body]).to_be_bytes());
}

/// PNG bytes for 8-bit pixels; `color_type` 0 is grey, 2 is RGB.
pub fn png_bytes(w: usize, h: usize, color_type: u8, pixels: &[u8]) -> Vec<u8> {
    let channels = if color_type == 2 { 3 } else { 1 };
    let row = w * channels;
    let mut raw = Vec::with_capacity((row + 1) * h);
    for y in 0..h {
        raw.push(0); // filter type "none"
        raw.extend_from_slice(&pixels[y * row..(y + 1) * row]);
    }
    // zlib header (deflate, 32 KiB window, no dictionary, fastest), stored blocks, Adler-32.
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    if blocks.peek().is_none() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(block) = blocks.next() {
        let last = blocks.peek().is_none();
        z.push(last as u8);
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &z);
    write_chunk(&mut out, b"IEND", &[]);
    out
}

fn write_png(
    path: &Path,
    w: usize,
    h: usize,
    color_type: u8,
    pixels: &[u8],
) -> std::io::Result<()> {
    let mut f = std::fs::File::create(path)?;
    f.write_all(&png_bytes(w, h, color_type, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_of_iend_is_the_well_known_value() {
        // Every PNG ends with the IEND chunk whose CRC is AE 42 60 82.
        assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
    }

    #[test]
    fn png_has_signature_header_and_end() {
        let img = RgbImage::filled(3, 2, [10, 20, 30]);
        let bytes = png_bytes(img.w, img.h, 2, &img.data);
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&bytes[12..16], b"IHDR");
        assert_eq!(&bytes[bytes.len() - 8..bytes.len() - 4], b"IEND");
    }

    #[test]
    fn bilinear_is_exact_at_centres_and_halfway_between() {
        let mut img = RgbImage::filled(2, 2, [0, 0, 0]);
        img.set(1, 0, [100, 100, 100]);
        assert_eq!(img.sample(1.0, 0.0), Some([100.0; 3]));
        assert_eq!(img.sample(0.5, 0.0), Some([50.0; 3]));
        assert_eq!(img.sample(0.5, 0.5), Some([25.0; 3]));
        assert_eq!(img.sample(-0.6, 0.0), None);
        assert_eq!(img.sample(1.6, 0.0), None);
    }

    #[test]
    fn grey_uses_bt601_weights() {
        let mut img = RgbImage::filled(3, 1, [0, 0, 0]);
        img.set(0, 0, [255, 0, 0]);
        img.set(1, 0, [0, 255, 0]);
        img.set(2, 0, [0, 0, 255]);
        assert_eq!(img.to_gray().data, vec![76, 150, 29]);
    }
}
