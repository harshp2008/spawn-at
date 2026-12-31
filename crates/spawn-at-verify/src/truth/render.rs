//! Draws the overlay: a mid-grey stage, three white corner squares with a marker each (none at the
//! top left), two frame-code strips, the 8-cell phase ladder and a text line
//! (`#<counter>  <hz> Hz`).
//!
//! The overlay window calls [`draw_static`] once and [`draw_dynamic`] for every frame; the
//! synthetic clips and the tests call [`render`], which does both into an [`RgbImage`].

use super::code::{FrameCode, CELLS};
use super::font;
use super::image::RgbImage;
use super::layout::{Layout, Rect, SHOWN_MARKERS, TEXT_CHARS};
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

/// Everything that never changes: background, and the three corner squares with their markers
/// ([`SHOWN_MARKERS`]; the top-left corner stays plain background).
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
    for id in SHOWN_MARKERS {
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
    // Clear the text line first: up to TEXT_CHARS characters.
    fill_rect(
        c,
        ox,
        oy,
        advance * TEXT_CHARS as f64,
        font::FONT_HEIGHT as f64 * s,
        BACKGROUND,
    );
    for (n, ch) in text.chars().take(TEXT_CHARS).enumerate() {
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

/// A planted test window, drawn by the overlay itself to check the rig end to end: a light body
/// (#ECEEF0), a dark header bar (#2B3036, a tenth of the height, at least 4 px) and a green
/// block (#047857) a third wide and half high, the look of the synthetic clips' window.
pub fn draw_test_window(r: &Rect, c: &mut dyn Canvas) {
    fill_rect(c, r.x, r.y, r.w, r.h, [0xEC, 0xEE, 0xF0]);
    fill_rect(c, r.x, r.y, r.w, (r.h / 10.0).max(4.0), [0x2B, 0x30, 0x36]);
    fill_rect(
        c,
        r.x + r.w / 8.0,
        r.y + r.h / 4.0,
        r.w / 3.0,
        r.h / 2.0,
        [0x04, 0x78, 0x57],
    );
}

/// What a planted flash draws while it flashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantLook {
    /// The test window (a window shown at another place, or at its own place for a clean control).
    Window,
    /// A black rectangle: a blank frame (`content` when at the final place).
    Black,
    /// A white rectangle.
    White,
}

/// A planted flash: `look` at `flash` for `flash_frames` frames, then the test window at `last`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plant {
    /// Where the window shows while it flashes.
    pub flash: Rect,
    /// How many frames it shows there (0: no flash, a clean control).
    pub flash_frames: u32,
    /// Where it settles.
    pub last: Rect,
    /// What it draws while it flashes.
    pub look: PlantLook,
}

impl Plant {
    /// Parses `FX FY FW FH N LX LY LW LH [LOOK]` (screen pixels; N flash frames; LOOK `window`,
    /// the default, `black` or `white`), the content of the overlay's `plant` file.
    pub fn parse(s: &str) -> Result<Plant, String> {
        let mut tokens: Vec<&str> = s.split_whitespace().collect();
        let look = match tokens.last().copied() {
            Some("black") => PlantLook::Black,
            Some("white") => PlantLook::White,
            Some("window") => PlantLook::Window,
            _ => {
                tokens.push("window");
                PlantLook::Window
            }
        };
        tokens.pop();
        let v: Vec<f64> = tokens
            .iter()
            .map(|t| t.parse::<f64>().map_err(|_| format!("not a number: {t}")))
            .collect::<Result<_, _>>()?;
        if v.len() != 9 || v[4] < 0.0 || v[4].fract() != 0.0 {
            return Err(
                "plant wants FX FY FW FH N LX LY LW LH [window|black|white] with N a whole number"
                    .into(),
            );
        }
        let rect = |i: usize| Rect {
            x: v[i],
            y: v[i + 1],
            w: v[i + 2],
            h: v[i + 3],
        };
        Ok(Plant {
            flash: rect(0),
            flash_frames: v[4] as u32,
            last: rect(5),
            look,
        })
    }

    /// Draws frame `n` (0 = the first frame the plant is on screen); returns 1 while flashing,
    /// 2 once settled (the overlay logs it in `frames.tsv`).
    pub fn draw(&self, n: u32, c: &mut dyn Canvas) -> u8 {
        if n < self.flash_frames {
            let r = &self.flash;
            match self.look {
                PlantLook::Window => draw_test_window(r, c),
                PlantLook::Black => fill_rect(c, r.x, r.y, r.w, r.h, [0, 0, 0]),
                PlantLook::White => fill_rect(c, r.x, r.y, r.w, r.h, [255, 255, 255]),
            }
            1
        } else {
            draw_test_window(&self.last, c);
            2
        }
    }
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
    fn everything_outside_the_masked_parts_is_plain_background() {
        // Catches a drawn element (marker, strip, ladder, text) that the mask does not cover:
        // it would change between frames or differ from the stage and read as a flash.
        for (w, h) in [(1920, 1080), (1366, 768), (960, 540), (2880, 1800)] {
            let layout = Layout::new(w, h);
            let a = render(&layout, FrameCode { counter: 1, hz: 60 });
            let b = render(&layout, FrameCode { counter: 2, hz: 60 });
            for y in (0..h as usize).step_by(3) {
                for x in (0..w as usize).step_by(3) {
                    if layout.is_masked(x as f64 + 0.5, y as f64 + 0.5) {
                        continue;
                    }
                    assert_eq!(a.get(x, y), BACKGROUND, "{w}x{h} at {x},{y}");
                    assert_eq!(b.get(x, y), BACKGROUND, "{w}x{h} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_plant_flashes_for_its_frames_then_settles() {
        let p = Plant::parse("0 0 400 300 2 760 290 400 300\n").unwrap();
        assert_eq!(p.flash_frames, 2);
        assert_eq!(p.last.x, 760.0);
        let layout = Layout::new(1920, 1080);
        let mut img = render(&layout, FrameCode { counter: 1, hz: 60 });
        assert_eq!(p.draw(1, &mut img), 1);
        // The header bar at the top-left corner, the screen itself plain stage at the final place.
        assert_eq!(img.get(5, 5), [0x2B, 0x30, 0x36]);
        assert_eq!(img.get(800, 400), BACKGROUND);
        let mut img = render(&layout, FrameCode { counter: 1, hz: 60 });
        assert_eq!(p.draw(2, &mut img), 2);
        assert_eq!(img.get(5, 5), BACKGROUND);
        assert_eq!(img.get(1100, 560), [0xEC, 0xEE, 0xF0]);
        // A wrong count of numbers, a fraction of a frame, or a word is refused.
        assert!(Plant::parse("0 0 400 300 1").is_err());
        assert!(Plant::parse("0 0 400 300 1.5 760 290 400 300").is_err());
        assert!(Plant::parse("0 0 400 300 x 760 290 400 300").is_err());
        assert_eq!(p.look, PlantLook::Window);
    }

    /// A blank planted at the window's own place (`... black` or `... white`): the flash rectangle
    /// is filled with that colour for N frames, then the test window settles there. Used to check
    /// on real clips that the `own-place` opening rule does not hide a blank frame. A tenth token
    /// that is not a look is refused, as before.
    #[test]
    fn a_black_or_white_plant_fills_its_box_then_settles() {
        let layout = Layout::new(1920, 1080);
        for (word, rgb) in [("black", [0u8, 0, 0]), ("white", [255u8, 255, 255])] {
            let p = Plant::parse(&format!("760 290 400 300 1 760 290 400 300 {word}")).unwrap();
            assert_eq!(p.flash_frames, 1);
            let mut img = render(&layout, FrameCode { counter: 1, hz: 60 });
            assert_eq!(p.draw(0, &mut img), 1);
            // The title bar row and the body are both the blank colour.
            assert_eq!(img.get(800, 295), rgb, "{word}");
            assert_eq!(img.get(1100, 560), rgb, "{word}");
            let mut img = render(&layout, FrameCode { counter: 1, hz: 60 });
            assert_eq!(p.draw(1, &mut img), 2);
            assert_eq!(img.get(1100, 560), [0xEC, 0xEE, 0xF0], "{word}");
        }
        assert!(Plant::parse("0 0 400 300 1 760 290 400 300 grey").is_err());
    }

    #[test]
    fn the_top_left_quarter_is_plain_background() {
        // Windows usually flash first at 0,0; layout version 1 drew a marker there.
        let layout = Layout::new(1920, 1080);
        let img = render(&layout, FrameCode { counter: 7, hz: 60 });
        for y in 0..540 {
            for x in 0..780 {
                assert_eq!(img.get(x, y), BACKGROUND, "at {x},{y}");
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
