//! The marker itself: where the 45 patches lie, which pixels go in, and how to tell whether an
//! application has painted over them. No X11 calls, so everything here is tested without a display.

/// Patches per window: 25 in a 5x5 grid over the inside, 5 along each of the four edges.
pub const PATCHES: usize = 45;
/// The grid patches come first; only these are looked at for "is the picture still half empty".
pub const INNER: usize = 25;
/// A patch is `SIDE` x `SIDE` pixels.
pub const SIDE: u16 = 4;
/// Pixels per patch.
pub const PIXELS: usize = 16;
/// Smaller windows are not marked: the patches would overlap.
pub const MIN_SIDE: u16 = 40;

/// The pixels of one patch, row by row.
pub type Patch = [u32; PIXELS];

/// Top-left corner of patch `k` in a window of `w` x `h` pixels (both at least [`MIN_SIDE`]).
///
/// Grid patches are centred at 10, 30, 50, 70 and 90 % of each side. Edge patches keep 2 pixels
/// distance from the edge: 25 to 29 along the top, 30 to 34 the bottom, 35 to 39 the left and 40
/// to 44 the right side.
pub fn origin(k: usize, w: u16, h: u16) -> (i16, i16) {
    let (w, h) = (i32::from(w), i32::from(h));
    let at = |x: i32, y: i32| (x as i16, y as i16);
    if k < INNER {
        let (col, row) = ((k % 5) as i32, (k / 5) as i32);
        return at(w * (2 * col + 1) / 10 - 2, h * (2 * row + 1) / 10 - 2);
    }
    let (edge, i) = ((k - INNER) / 5, ((k - INNER) % 5) as i32);
    let along = |side: i32| match i {
        0 => 2,
        4 => side - 6,
        _ => side * i / 4 - 2,
    };
    match edge {
        0 => at(along(w), 2),
        1 => at(along(w), h - 6),
        2 => at(2, along(h)),
        _ => at(w - 6, along(h)),
    }
}

/// 32 pseudo-random bits for pixel (`x`, `y`) of the marker made from `seed` (splitmix64).
fn noise(seed: u64, x: i32, y: i32) -> u32 {
    let mut z = seed
        .wrapping_add((x as u32 as u64) << 32 | y as u32 as u64)
        .wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31)) as u32
}

/// Is this pixel one an X server shows for a window nobody has drawn to: clear, or opaque black?
pub fn is_empty(px: u32, depth: u8) -> bool {
    if depth == 32 {
        px == 0 || px == 0xff00_0000
    } else {
        px & 0x00ff_ffff == 0
    }
}

/// The marker pixel that replaces `old`: the lowest bit of red, green and blue flipped where `bits`
/// has it, so at most 1 of 255 away from `old`, and the same alpha. A frame that still held it would
/// look like the window before the marker: empty, or the drawing that was there.
#[cfg(not(feature = "visible-marker"))]
fn mark_pixel(old: u32, bits: u32) -> u32 {
    old ^ (bits & 0x0001_0101)
}

/// Test builds only: full noise, so a leaked marker can be found in captured frames.
#[cfg(feature = "visible-marker")]
fn mark_pixel(_old: u32, bits: u32) -> u32 {
    bits
}

/// What was painted into one window: per pixel the old value, our value, and whether it counts.
pub struct Marker {
    old: [Patch; PATCHES],
    ink: [Patch; PATCHES],
    /// Bit `i` of `ours[k]`: pixel `i` of patch `k` differs from what it replaced, so finding our
    /// value there proves that it is still the marker. About one pixel in eight does not differ.
    ours: [u16; PATCHES],
    /// The bits of a pixel that mean something at this depth (24-bit windows have no alpha).
    bits: u32,
}

impl Marker {
    /// Plans a marker for the patches read from the window. Every pixel is replaced, empty or not:
    /// a drawing that is already there was made before the marker, often at another window size
    /// (the program drew, then `spawn-at` resized the hidden window), so it proves nothing about
    /// the picture at this size (fault G of x11-blank-frame-06). Only a drawing made after the
    /// marker counts. Returns the marker, the patches as they have to be written, and which
    /// patches changed.
    pub fn plan(
        seed: u64,
        (w, h): (u16, u16),
        depth: u8,
        read: &[Patch; PATCHES],
    ) -> (Marker, [Patch; PATCHES], [bool; PATCHES]) {
        let mut marker = Marker {
            old: *read,
            ink: *read,
            ours: [0; PATCHES],
            bits: if depth == 32 { u32::MAX } else { 0x00ff_ffff },
        };
        let mut changed = [false; PATCHES];
        for k in 0..PATCHES {
            let (x0, y0) = origin(k, w, h);
            for (i, &old) in read[k].iter().enumerate() {
                let (x, y) = (
                    i32::from(x0) + (i % 4) as i32,
                    i32::from(y0) + (i / 4) as i32,
                );
                let new = mark_pixel(old, noise(seed, x, y));
                if (new ^ old) & marker.bits != 0 {
                    marker.ink[k][i] = new;
                    marker.ours[k] |= 1 << i;
                    changed[k] = true;
                }
            }
        }
        let write = marker.ink;
        (marker, write, changed)
    }

    fn is_ours(&self, k: usize, i: usize, px: u32) -> bool {
        self.ours[k] >> i & 1 == 1 && (px ^ self.ink[k][i]) & self.bits == 0
    }

    /// Which patches the application has drawn on since the marker went in. One pixel that is not
    /// as we left it is enough. A program that paints the same picture again over a patch that
    /// held a drawing also counts: its pixels are the old ones, which differ from ours.
    pub fn drawn(&self, now: &[Patch; PATCHES]) -> [bool; PATCHES] {
        std::array::from_fn(|k| (0..PIXELS).any(|i| (now[k][i] ^ self.ink[k][i]) & self.bits != 0))
    }

    /// Puts the old value back into `now` wherever our pixel is still there. Returns the patches
    /// that changed; all `false` when nothing of the marker is left.
    pub fn take_out(&self, now: &mut [Patch; PATCHES]) -> [bool; PATCHES] {
        let mut changed = [false; PATCHES];
        for k in 0..PATCHES {
            for (i, px) in now[k].iter_mut().enumerate() {
                if self.is_ours(k, i, *px) {
                    *px = self.old[k][i];
                    changed[k] = true;
                }
            }
        }
        changed
    }
}

/// How many grid patches are completely empty.
pub fn empty_inner(now: &[Patch; PATCHES], depth: u8) -> usize {
    now[..INNER]
        .iter()
        .filter(|p| p.iter().all(|&px| is_empty(px, depth)))
        .count()
}

/// The test without a marker: which patches hold at least one pixel that is not empty.
pub fn has_content(now: &[Patch; PATCHES], depth: u8) -> [bool; PATCHES] {
    std::array::from_fn(|k| now[k].iter().any(|&px| !is_empty(px, depth)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY: [Patch; PATCHES] = [[0; PIXELS]; PATCHES];

    /// A patch outside the window would make every X request for it fail or read garbage.
    #[test]
    fn patches_stay_inside_the_window() {
        for (w, h) in [(40, 40), (41, 300), (410, 666), (1920, 1048), (3840, 2160)] {
            for k in 0..PATCHES {
                let (x, y) = origin(k, w, h);
                assert!(x >= 0 && y >= 0, "patch {k} of {w}x{h} starts at {x},{y}");
                assert!(
                    x as u16 + SIDE <= w && y as u16 + SIDE <= h,
                    "patch {k} of {w}x{h}"
                );
            }
        }
    }

    /// The positions measured in x11-blank-frame-06 (window 1000x663): the patches of the black
    /// dots of run j412 lie at the top edge and at 98,64.
    #[test]
    fn patch_positions_match_the_measured_ones() {
        assert_eq!(origin(0, 1000, 663), (98, 64));
        let top: Vec<_> = (25..30).map(|k| origin(k, 1000, 663)).collect();
        assert_eq!(top, [(2, 2), (248, 2), (498, 2), (748, 2), (994, 2)]);
        assert_eq!(origin(34, 1000, 663), (994, 657));
        assert_eq!(origin(37, 1000, 663), (2, 329));
        assert_eq!(origin(42, 1000, 663), (994, 329));
    }

    /// The ink must not be visible: 1 of 255 at most, alpha untouched.
    #[cfg(not(feature = "visible-marker"))]
    #[test]
    fn ink_is_at_most_one_step_from_the_old_pixel() {
        for old in [0, 0xff00_0000] {
            let read = [[old; PIXELS]; PATCHES];
            let (_, write, changed) = Marker::plan(7, (800, 600), 32, &read);
            assert!(changed.iter().all(|&c| c));
            for px in write.iter().flatten() {
                assert_eq!(px & 0xff00_0000, old & 0xff00_0000);
                assert_eq!(px & 0x00fe_fefe, 0, "{px:08x}");
            }
        }
    }

    #[test]
    fn untouched_marker_is_not_drawn_and_comes_out_whole() {
        for depth in [24, 32] {
            let (marker, write, _) = Marker::plan(7, (800, 600), depth, &EMPTY);
            assert_eq!(marker.drawn(&write), [false; PATCHES]);
            let mut now = write;
            assert_eq!(marker.take_out(&mut now), [true; PATCHES]);
            assert_eq!(now, EMPTY);
            assert_eq!(
                marker.take_out(&mut now),
                [false; PATCHES],
                "second time: nothing left"
            );
        }
    }

    /// The reason for the marker: an application that paints black, or clear, has still painted.
    #[test]
    fn black_and_clear_pictures_count_as_drawn() {
        let (marker, _, _) = Marker::plan(7, (800, 600), 32, &EMPTY);
        for px in [0xff00_0000, 0x0000_0000] {
            assert_eq!(
                marker.drawn(&[[px; PIXELS]; PATCHES]),
                [true; PATCHES],
                "{px:08x}"
            );
        }
    }

    /// 24-bit windows: the server may return any alpha, which must not look like a drawing.
    #[test]
    fn alpha_is_ignored_at_depth_24() {
        let (marker, write, _) = Marker::plan(7, (800, 600), 24, &EMPTY);
        let with_alpha = write.map(|p| p.map(|px| px | 0xff00_0000));
        assert_eq!(marker.drawn(&with_alpha), [false; PATCHES]);
    }

    /// Fault G of x11-blank-frame-06: a drawing that was in the window before the marker came
    /// (made at another size) counted as drawn at once, and Qt and VS Code were shown with a
    /// picture laid out for that size. Such a patch must now be drawn again before it counts.
    #[test]
    fn a_drawing_from_before_the_marker_does_not_count() {
        let mut read = EMPTY;
        read[3] = [0xff12_3456; PIXELS];
        let (marker, write, changed) = Marker::plan(7, (800, 600), 32, &read);
        assert_ne!(write[3], read[3], "the old drawing gets the marker too");
        assert!(changed[3] && changed[4]);
        let drawn = marker.drawn(&write);
        assert!(!drawn[3] && !drawn[4], "nothing was drawn after the marker");
    }

    /// A window made smaller holds a drawing in every patch. Before the fix the plan changed
    /// nothing, no marker was set, and the window counted as drawn with no new drawing at all
    /// (VS Code shrunk from 1200x800 to 800x560: its buttons were cut off for two frames).
    #[test]
    fn a_window_full_of_an_old_drawing_is_not_drawn_yet() {
        let read: [Patch; PATCHES] = std::array::from_fn(|k| [0xff1f_1f1f + k as u32; PIXELS]);
        for depth in [24, 32] {
            let (marker, write, changed) = Marker::plan(9, (800, 560), depth, &read);
            assert_eq!(changed, [true; PATCHES]);
            assert_eq!(marker.drawn(&write), [false; PATCHES]);
        }
    }

    /// The program draws the same picture again after the resize: its pixels are the old values,
    /// which differ from ours, so the patch counts as drawn.
    #[test]
    fn the_same_picture_drawn_again_counts() {
        let read = [[0xff80_8080; PIXELS]; PATCHES];
        let (marker, _, _) = Marker::plan(11, (800, 600), 32, &read);
        assert_eq!(marker.drawn(&read), [true; PATCHES]);
    }

    /// Taking the marker out of a patch that held a drawing puts that drawing back exactly.
    #[test]
    fn take_out_restores_an_old_drawing() {
        let read: [Patch; PATCHES] =
            std::array::from_fn(|k| std::array::from_fn(|i| 0xff40_2010 + (k * 16 + i) as u32));
        let (marker, mut now, _) = Marker::plan(13, (800, 600), 32, &read);
        assert_eq!(marker.take_out(&mut now), [true; PATCHES]);
        assert_eq!(now, read);
    }

    /// The ink over a drawing must not be visible either: each colour moves by at most 1, alpha
    /// stays. Values with the lowest bit set and cleared are both tried.
    #[cfg(not(feature = "visible-marker"))]
    #[test]
    fn ink_over_a_drawing_is_at_most_one_step_away() {
        for old in [0xff12_3456u32, 0x80ff_fefd, 0xffff_ffff, 0x0101_0101] {
            let read = [[old; PIXELS]; PATCHES];
            let (_, write, _) = Marker::plan(17, (800, 600), 32, &read);
            for &px in write.iter().flatten() {
                assert_eq!(px & 0xff00_0000, old & 0xff00_0000, "{px:08x}");
                for shift in [0, 8, 16] {
                    let (a, b) = ((px >> shift) & 0xff, (old >> shift) & 0xff);
                    assert!(a.abs_diff(b) <= 1, "{old:08x} became {px:08x}");
                }
            }
        }
    }

    #[test]
    fn take_out_keeps_what_the_application_drew() {
        let (marker, mut now, _) = Marker::plan(7, (800, 600), 32, &EMPTY);
        now[5] = [0xffab_cdef; PIXELS];
        let changed = marker.take_out(&mut now);
        assert!(!changed[5] && changed[6]);
        assert_eq!(now[5], [0xffab_cdef; PIXELS]);
        assert_eq!(now[6], [0; PIXELS]);
    }

    #[test]
    fn half_empty_picture_is_counted_on_the_inner_grid_only() {
        let mut now = [[0xffff_ffff; PIXELS]; PATCHES];
        now[0] = [0; PIXELS];
        now[24] = [0xff00_0000; PIXELS];
        now[30] = [0; PIXELS];
        assert_eq!(empty_inner(&now, 32), 2);
        assert_eq!(has_content(&now, 32).iter().filter(|&&c| !c).count(), 3);
    }
}
