//! Where the overlay draws its markers, frame-code strips and text, for a screen of a given size.
//! The overlay and the analysis both call [`Layout::new`], so the overlay only has to tell the
//! analysis its screen size (the `overlay.json` it writes).
//!
//! At 1920x1080: unit = 90 px, marker side 138 px (6 cells of 23 px), quiet zone 46 px, so each
//! corner is a 230 px white square. The two bands (top 0..230 and bottom 850..1080) hold the
//! strips; the stage, where test windows should appear, is y 230..850 over the full width.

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
    /// Where the counter and refresh rate are written as text, in the top band.
    pub text_origin: (f64, f64),
    /// Text scale: each glyph pixel of the 10x16 font is this many screen pixels.
    pub text_scale: u32,
    /// The stage, between the bands: where test windows appear and flashes are judged.
    pub stage: Rect,
}

/// Layout format version written into `overlay.json`.
pub const LAYOUT_VERSION: u32 = 1;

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
        let strip_top = Rect {
            x: strip_x,
            y: quiet,
            w: strip_w,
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
        let text_origin = (strip_x, strip_top.y + strip_h + quiet / 2.0);
        let stage = Rect {
            x: 0.0,
            y: band,
            w,
            h: h - 2.0 * band,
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
                y: 230.0,
                w: 1920.0,
                h: 620.0
            }
        );
        // 42 whole-pixel cells of 32 px between the two corner squares.
        assert_eq!(l.strip_top.w, 42.0 * 32.0);
        assert!(l.strip_top.x >= l.band);
        assert!(l.strip_top.x + l.strip_top.w <= 1920.0 - l.band);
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
            for id in 0..4 {
                let c = l.marker_corners(id);
                for r in [l.strip_top, l.strip_bottom, l.ladder, l.stage] {
                    for (x, y) in c {
                        // Marker corners lie in the corner squares, never inside a strip or the stage.
                        assert!(
                            !(x > r.x && x < r.x + r.w && y > r.y && y < r.y + r.h),
                            "{w}x{h} marker {id} in {r:?}"
                        );
                    }
                }
            }
            assert!(l.stage.h > 0.0, "{w}x{h}");
            assert!(
                l.ladder.y > l.stage.y + l.stage.h,
                "{w}x{h}: ladder must stay in the bottom band"
            );
        }
    }
}
