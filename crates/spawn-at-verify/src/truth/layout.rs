//! Where the overlay draws its markers, frame-code strips and text, for a screen of a given size.
//! The overlay and the analysis both call [`Layout::new`], so the overlay only has to tell the
//! analysis its screen size (the `overlay.json` it writes).
//!
//! At 1920x1080: unit = 90 px, marker side 138 px (6 cells of 23 px), quiet zone 46 px, so each
//! marked corner is a 230 px white square.
//!
//! Layout version 2 keeps the top-left corner clear: windows that flash usually show first at
//! 0,0, and anything drawn there would hide that. So there are three markers (top right, bottom
//! right, bottom left; marker 0's place is left as plain stage), the top strip sits in the top
//! right (x 792..1632, cells of 20 px), and the bottom strip (x 288..1632, cells of 32 px), the ladder and the counter text sit
//! in the bottom band between the two bottom squares. The stage is the whole screen; the parts
//! the overlay draws on ([`Layout::masked`]) are left out of the judgement.

use serde::{Deserialize, Serialize};

use super::code::CELLS;

/// A rectangle in screen pixels: left, top, width, height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Rect {
    /// True when the point is inside (left and top edges included).
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}

/// The overlay geometry for one screen size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Screen width in pixels.
    pub width: u32,
    /// Screen height in pixels.
    pub height: u32,
    /// Side of one marker (6 by 6 cells) in pixels, a multiple of 6.
    pub marker: f64,
    /// Width of the white quiet zone around each marker, 2 marker cells.
    pub quiet: f64,
    /// Height of each band (top and bottom): marker plus two quiet zones.
    pub band: f64,
    /// The top-left corner of markers 0 to 3 (top left, top right, bottom right, bottom left).
    pub marker_origin: [(f64, f64); 4],
    /// The top strip of frame-code cells.
    pub strip_top: Rect,
    /// The bottom strip of frame-code cells.
    pub strip_bottom: Rect,
    /// The 8-cell phase ladder (one cell lit per frame, counter mod 8), in the bottom band.
    pub ladder: Rect,
    /// Where the counter and refresh rate are written as text, right of the ladder.
    pub text_origin: (f64, f64),
    /// Text scale: each glyph pixel of the 10x16 font is this many screen pixels.
    pub text_scale: u32,
    /// The stage: the whole screen. Flashes are judged on it, except on [`Layout::masked`].
    pub stage: Rect,
}

/// Layout format version written into `overlay.json`. Version 1 had four markers and judged only
/// the band between the strips (y 230..850 at 1080p), so a flash at the top left was not seen.
pub const LAYOUT_VERSION: u32 = 2;

/// The markers the overlay draws: top right, bottom right, bottom left. Marker 0 (top left) is
/// not drawn, so that the corner where windows first flash stays plain stage.
pub const SHOWN_MARKERS: [usize; 3] = [1, 2, 3];

/// Characters of the counter text line (`#00001234  60 Hz` and room to spare).
pub const TEXT_CHARS: usize = 24;

impl Layout {
    /// The layout for a `width` by `height` screen. Both must be at least 320 by 240.
    pub fn new(width: u32, height: u32) -> Layout {
        let w = width as f64;
        let h = height as f64;
        let unit = w.min(h) / 12.0;
        let marker = 6.0 * (unit / 4.0).round().max(2.0);
        let quiet = marker / 3.0;
        let band = marker + 2.0 * quiet;
        let marker_origin = [
            (quiet, quiet),
            (w - quiet - marker, quiet),
            (w - quiet - marker, h - quiet - marker),
            (quiet, h - quiet - marker),
        ];
        let gap = quiet;
        let strip_x = band + gap;
        let strip_w = w - 2.0 * strip_x;
        // Whole-pixel cells, so that a cell never straddles a pixel edge on the real screen.
        let cell_w = (strip_w / CELLS as f64).floor();
        let strip_w = cell_w * CELLS as f64;
        let strip_x = ((w - strip_w) / 2.0).floor();
        let strip_h = 2.0 * marker / 6.0;
        // The top strip: smaller cells, right-aligned against the top-right square, so the
        // top-left part of the screen stays clear (at 1080p: x 792..1632).
        let top_cell_w = (cell_w * 0.625).floor().max(4.0);
        let top_w = top_cell_w * CELLS as f64;
        let strip_top = Rect {
            x: strip_x + strip_w - top_w,
            y: quiet,
            w: top_w,
            h: strip_h,
        };
        let strip_bottom = Rect {
            x: strip_x,
            y: h - quiet - strip_h,
            w: strip_w,
            h: strip_h,
        };
        let ladder_cell = strip_h;
        let ladder = Rect {
            x: strip_x,
            y: strip_bottom.y - quiet / 2.0 - ladder_cell,
            w: ladder_cell * 8.0,
            h: ladder_cell,
        };
        let text_scale = ((strip_h / 16.0).floor() as u32).max(1);
        let text_origin = (
            ladder.x + ladder.w + quiet,
            ladder.y + ((ladder.h - 16.0 * text_scale as f64) / 2.0).floor(),
        );
        let stage = Rect {
            x: 0.0,
            y: 0.0,
            w,
            h,
        };
        Layout {
            width,
            height,
            marker,
            quiet,
            band,
            marker_origin,
            strip_top,
            strip_bottom,
            ladder,
            text_origin,
            text_scale,
            stage,
        }
    }

    /// The four outer corners of marker `id` in screen pixels, in the marker's own order: top
    /// left, top right, bottom right, bottom left.
    pub fn marker_corners(&self, id: usize) -> [(f64, f64); 4] {
        let (x, y) = self.marker_origin[id];
        let m = self.marker;
        [(x, y), (x + m, y), (x + m, y + m), (x, y + m)]
    }

    /// The parts of the screen the overlay draws on, each grown by half a quiet zone (23 px at
    /// 1080p) for camera blur and tracking error: the three marker squares, the top strip, and
    /// one block for the ladder, the text and the bottom strip. The analysis does not judge
    /// pixels in them, so a flash only inside them is not seen.
    pub fn masked(&self) -> Vec<Rect> {
        let g = self.quiet / 2.0;
        let grow = |r: Rect| Rect {
            x: r.x - g,
            y: r.y - g,
            w: r.w + 2.0 * g,
            h: r.h + 2.0 * g,
        };
        let mut out: Vec<Rect> = SHOWN_MARKERS
            .iter()
            .map(|&id| {
                let (mx, my) = self.marker_origin[id];
                grow(Rect {
                    x: mx - self.quiet,
                    y: my - self.quiet,
                    w: self.band,
                    h: self.band,
                })
            })
            .collect();
        out.push(grow(self.strip_top));
        let text_w = TEXT_CHARS as f64 * 11.0 * self.text_scale as f64;
        let x1 = (self.strip_bottom.x + self.strip_bottom.w).max(self.text_origin.0 + text_w);
        out.push(grow(Rect {
            x: self.strip_bottom.x,
            y: self.ladder.y,
            w: x1 - self.strip_bottom.x,
            h: self.strip_bottom.y + self.strip_bottom.h - self.ladder.y,
        }));
        out
    }

    /// True when screen point `(x, y)` is in [`Layout::masked`].
    pub fn is_masked(&self, x: f64, y: f64) -> bool {
        self.masked().iter().any(|r| r.contains(x, y))
    }

    /// The centre of strip cell `i` (0 = black reference) of `strip`, and the cell's size.
    pub fn cell_center(strip: &Rect, i: usize) -> ((f64, f64), (f64, f64)) {
        let cw = strip.w / CELLS as f64;
        (
            (strip.x + (i as f64 + 0.5) * cw, strip.y + strip.h / 2.0),
            (cw, strip.h),
        )
    }
}

/// What the overlay writes next to its frame log so that the analysis can rebuild its layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayInfo {
    /// [`LAYOUT_VERSION`] of the overlay that wrote it.
    pub layout_version: u32,
    /// Screen width in physical pixels.
    pub width: u32,
    /// Screen height in physical pixels.
    pub height: u32,
    /// The refresh rate the overlay put into the frame code, in whole Hz.
    pub hz: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_hd_numbers_match_the_module_doc() {
        let l = Layout::new(1920, 1080);
        assert_eq!(l.marker, 138.0);
        assert_eq!(l.quiet, 46.0);
        assert_eq!(l.band, 230.0);
        assert_eq!(
            l.stage,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 1920.0,
                h: 1080.0
            }
        );
        // Bottom: 42 whole-pixel cells of 32 px between the two bottom squares (x 288..1632).
        assert_eq!(l.strip_bottom.w, 42.0 * 32.0);
        assert_eq!(l.strip_bottom.x, 288.0);
        // Top: 42 cells of 20 px, ending where the bottom strip ends (x 792..1632).
        assert_eq!(l.strip_top.w, 42.0 * 20.0);
        assert_eq!(l.strip_top.x, 792.0);
        assert!(l.strip_top.x + l.strip_top.w <= 1920.0 - l.band);
    }

    #[test]
    fn the_top_left_is_not_masked_at_common_sizes() {
        // Catches a layout that puts a marker, strip or text where windows flash first: the
        // analysis does not judge masked pixels.
        // Not 320x240: there the top strip has to start at x 72 to fit.
        for (w, h) in [(1366, 768), (1920, 1080), (2880, 1800), (960, 540)] {
            let l = Layout::new(w, h);
            let (qw, qh) = (w as f64 * 0.4, h as f64 * 0.5);
            for y in (0..qh as usize).step_by(2) {
                for x in (0..qw as usize).step_by(2) {
                    assert!(!l.is_masked(x as f64, y as f64), "{w}x{h} at {x},{y}");
                }
            }
            // The middle of the screen is judged too.
            assert!(!l.is_masked(w as f64 / 2.0, h as f64 / 2.0), "{w}x{h}");
        }
    }

    #[test]
    fn nothing_overlaps_the_markers_at_common_sizes() {
        for (w, h) in [
            (1366, 768),
            (1920, 1080),
            (2560, 1600),
            (2880, 1800),
            (960, 540),
            (320, 240),
        ] {
            let l = Layout::new(w, h);
            let text_w = TEXT_CHARS as f64 * 11.0 * l.text_scale as f64;
            let text = Rect {
                x: l.text_origin.0,
                y: l.text_origin.1,
                w: text_w,
                h: 16.0 * l.text_scale as f64,
            };
            for id in SHOWN_MARKERS {
                let c = l.marker_corners(id);
                for r in [l.strip_top, l.strip_bottom, l.ladder, text] {
                    for (x, y) in c {
                        // Marker corners lie in the corner squares, never inside a strip,
                        // the ladder or the text.
                        assert!(
                            !(x > r.x && x < r.x + r.w && y > r.y && y < r.y + r.h),
                            "{w}x{h} marker {id} in {r:?}"
                        );
                    }
                }
            }
            assert!(
                l.ladder.y > h as f64 - l.band,
                "{w}x{h}: ladder must stay in the bottom band"
            );
            // At 320x240 the text line is wider than the bottom band; it is only for the eye.
            assert!(
                w < 640 || text.x + text.w <= w as f64 - l.band,
                "{w}x{h}: text must end before the bottom-right square"
            );
        }
    }
}
