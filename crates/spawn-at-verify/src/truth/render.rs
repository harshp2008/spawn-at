//! Draws the overlay: a mid-grey stage, four white corner squares with a marker each, two frame-code
//! strips, the 8-cell phase ladder and a text line (`#<counter>  <hz> Hz`).
//!
//! The overlay window calls [`draw_static`] once and [`draw_dynamic`] for every frame; the
//! synthetic clips and the tests call [`render`], which does both into an [`RgbImage`].

use super::code::{FrameCode, CELLS};
use super::font;
use super::image::RgbImage;
use super::layout::{Layout, Rect};
use super::markers::marker_is_black;

/// Colour of the stage and the bands: a mid slate grey (luma about 100), so that a black blank
/// frame (about 100 levels darker), a white one (about 155 brighter) and ordinary light or dark
/// windows all differ from it by more than the analysis threshold of 40. A dark stage would hide
/// black blank frames.
pub const BACKGROUND: [u8; 3] = [0x5C, 0x66, 0x70];
/// Black cells.
pub const BLACK: [u8; 3] = [0, 0, 0];
/// White cells and quiet zones.
pub const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
/// The lit cell of the phase ladder.
pub const LADDER_ON: [u8; 3] = [0x34, 0xD3, 0x99];
/// The unlit cells of the phase ladder.
pub const LADDER_OFF: [u8; 3] = [0x3A, 0x4A, 0x45];

/// Something the overlay can be drawn into.
pub trait Canvas {
    /// Width in pixels.
    fn width(&self) -> usize;
    /// Height in pixels.
    fn height(&self) -> usize;
    /// Fills x0..x1, y0..y1 (already clipped to the canvas).
    fn fill(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, rgb: [u8; 3]);
}

impl Canvas for RgbImage {
    fn width(&self) -> usize {
        self.w
    }
    fn height(&self) -> usize {
        self.h
    }
    fn fill(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, rgb: [u8; 3]) {
        for y in y0..y1 {
            let row = &mut self.data[(y * self.w + x0) * 3..(y * self.w + x1) * 3];
            for p in row.as_chunks_mut::<3>().0 {
                p.copy_from_slice(&rgb);
            }
        }
    }
}

/// A `0x00RRGGBB` buffer, the pixel format `softbuffer` presents.
pub struct U32Canvas<'a> {
    /// Width in pixels.
    pub w: usize,
    /// Height in pixels.
    pub h: usize,
    /// `w * h` pixels.
    pub buf: &'a mut [u32],
}

impl Canvas for U32Canvas<'_> {
    fn width(&self) -> usize {
        self.w
    }
    fn height(&self) -> usize {
        self.h
    }
    fn fill(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, rgb: [u8; 3]) {
        let v = (rgb[0] as u32) << 16 | (rgb[1] as u32) << 8 | rgb[2] as u32;
        for y in y0..y1 {
            self.buf[y * self.w + x0..y * self.w + x1].fill(v);
        }
    }
}

/// Fills a rectangle given in fractional screen pixels, rounded to whole pixels and clipped.
fn fill_rect(c: &mut dyn Canvas, x: f64, y: f64, w: f64, h: f64, rgb: [u8; 3]) {
    let x0 = x.round().max(0.0) as usize;
    let y0 = y.round().max(0.0) as usize;
    let x1 = ((x + w).round().max(0.0) as usize).min(c.width());
    let y1 = ((y + h).round().max(0.0) as usize).min(c.height());
    if x0 < x1 && y0 < y1 {
        c.fill(x0, y0, x1, y1, rgb);
    }
}

/// Everything that never changes: background, corner squares and markers.
pub fn draw_static(layout: &Layout, c: &mut dyn Canvas) {
    fill_rect(
        c,
        0.0,
        0.0,
        layout.width as f64,
        layout.height as f64,
        BACKGROUND,
    );
    let cell = layout.marker / 6.0;
    for id in 0..4 {
        let (mx, my) = layout.marker_origin[id];
        fill_rect(
            c,
            mx - layout.quiet,
            my - layout.quiet,
            layout.band,
            layout.band,
            WHITE,
        );
        for r in 0..6 {
            for col in 0..6 {
                if marker_is_black(id, r, col) {
                    fill_rect(
                        c,
                        mx + col as f64 * cell,
                        my + r as f64 * cell,
                        cell,
                        cell,
                        BLACK,
                    );
                }
            }
        }
    }
}

fn draw_strip(strip: &Rect, code: FrameCode, c: &mut dyn Canvas) {
    let cw = strip.w / CELLS as f64;
    let bits = code.to_bits();
    for i in 0..CELLS {
        let white = match i {
            0 => false,
            1 => true,
            _ => bits[i - 2],
        };
        let x = strip.x + i as f64 * cw;
        fill_rect(
            c,
            x,
            strip.y,
            cw,
            strip.h,
            if white { WHITE } else { BLACK },
        );
    }
}

fn draw_text(layout: &Layout, text: &str, c: &mut dyn Canvas) {
    let s = layout.text_scale as f64;
    let (ox, oy) = layout.text_origin;
    let advance = (font::FONT_WIDTH as f64 + 1.0) * s;
    // Clear the text line first: up to 24 characters.
    fill_rect(
        c,
        ox,
        oy,
        advance * 24.0,
        font::FONT_HEIGHT as f64 * s,
        BACKGROUND,
    );
    for (n, ch) in text.chars().take(24).enumerate() {
        let code = ch as u32;
        if !(32..=126).contains(&code) {
            continue;
        }
        let glyph = font::FONT_DATA[(code - 32) as usize];
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..font::FONT_WIDTH {
                if (bits >> (9 - col)) & 1 == 1 {
                    let x = ox + n as f64 * advance + col as f64 * s;
                    fill_rect(c, x, oy + row as f64 * s, s, s, WHITE);
                }
            }
        }
    }
}

/// The parts that change every frame: both strips, the ladder and the text.
pub fn draw_dynamic(layout: &Layout, code: FrameCode, c: &mut dyn Canvas) {
    draw_strip(&layout.strip_top, code, c);
    draw_strip(&layout.strip_bottom, code, c);
    let cell = layout.ladder.w / 8.0;
    for i in 0..8u32 {
        let on = code.counter % 8 == i;
        let x = layout.ladder.x + i as f64 * cell;
        // A one-pixel gap between ladder cells keeps them countable by eye in a video still.
        fill_rect(
            c,
            x,
            layout.ladder.y,
            cell - 1.0,
            layout.ladder.h,
            if on { LADDER_ON } else { LADDER_OFF },
        );
    }
    draw_text(layout, &format!("#{:08}  {} Hz", code.counter, code.hz), c);
}

/// One whole overlay frame as an image.
pub fn render(layout: &Layout, code: FrameCode) -> RgbImage {
    let mut img = RgbImage::filled(layout.width as usize, layout.height as usize, BACKGROUND);
    draw_static(layout, &mut img);
    draw_dynamic(layout, code, &mut img);
    img
}

#[cfg(test)]
mod tests {
    use super::super::code::decode_levels;
    use super::*;

    fn read_strip(
        img: &RgbImage,
        strip: &Rect,
    ) -> Result<FrameCode, super::super::code::CodeError> {
        let gray = img.to_gray();
        let mut levels = [0.0f32; CELLS];
        for (i, l) in levels.iter_mut().enumerate() {
            let ((x, y), _) = Layout::cell_center(strip, i);
            *l = gray.sample(x, y).unwrap();
        }
        decode_levels(&levels)
    }

    #[test]
    fn both_strips_read_back_the_drawn_code() {
        for (w, h) in [(1920, 1080), (1366, 768), (960, 540)] {
            let layout = Layout::new(w, h);
            let code = FrameCode {
                counter: 4_242_424,
                hz: 60,
            };
            let img = render(&layout, code);
            assert_eq!(read_strip(&img, &layout.strip_top), Ok(code), "{w}x{h} top");
            assert_eq!(
                read_strip(&img, &layout.strip_bottom),
                Ok(code),
                "{w}x{h} bottom"
            );
        }
    }

    #[test]
    fn stage_is_plain_background_so_the_overlay_never_looks_like_a_flash() {
        let layout = Layout::new(1920, 1080);
        let a = render(&layout, FrameCode { counter: 1, hz: 60 });
        let b = render(&layout, FrameCode { counter: 2, hz: 60 });
        let s = layout.stage;
        for y in (s.y as usize..(s.y + s.h) as usize).step_by(7) {
            for x in (0..1920).step_by(7) {
                assert_eq!(a.get(x, y), BACKGROUND);
                assert_eq!(b.get(x, y), BACKGROUND);
            }
        }
    }

    #[test]
    fn u32_canvas_matches_the_rgb_render() {
        let layout = Layout::new(640, 360);
        let code = FrameCode {
            counter: 77,
            hz: 120,
        };
        let img = render(&layout, code);
        let mut buf = vec![0u32; 640 * 360];
        let mut c = U32Canvas {
            w: 640,
            h: 360,
            buf: &mut buf,
        };
        draw_static(&layout, &mut c);
        draw_dynamic(&layout, code, &mut c);
        for (i, px) in buf.iter().enumerate() {
            let p = &img.data[i * 3..i * 3 + 3];
            assert_eq!(*px, (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32);
        }
    }

    #[test]
    fn ladder_lights_counter_mod_8() {
        let layout = Layout::new(960, 540);
        let img = render(
            &layout,
            FrameCode {
                counter: 13,
                hz: 60,
            },
        );
        let cell = layout.ladder.w / 8.0;
        let y = (layout.ladder.y + layout.ladder.h / 2.0) as usize;
        for i in 0..8 {
            let x = (layout.ladder.x + (i as f64 + 0.5) * cell) as usize;
            let want = if i == 13 % 8 { LADDER_ON } else { LADDER_OFF };
            assert_eq!(img.get(x, y), want, "cell {i}");
        }
    }
}
