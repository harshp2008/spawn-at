//! The four corner markers. Each is 6 by 6 cells: a black border one cell wide around 4 by 4
//! data cells, like an ArUco 4x4 marker. They are not from the ArUco dictionary: these four
//! 16-bit codes were picked so that any two of them, in any of the 4 rotations, and any code
//! against its own rotations, differ in at least 6 of the 16 cells (checked by a test). A
//! detector can therefore tell the four corners apart and knows which way up each one is.

/// The data cells of markers 0 to 3 (top left, top right, bottom right, bottom left), row by
/// row from the top, most significant bit first; a 1 is a black cell.
pub const MARKER_CODES: [u16; 4] = [0xA6A3, 0x0C5C, 0x128B, 0xD23F];

use super::homography::Homography;
use super::image::GrayImage;

/// Whether cell (`row`, `col`) of marker `id` is black. Row and column run 0 to 5; the outer
/// ring is always black.
pub fn marker_is_black(id: usize, row: usize, col: usize) -> bool {
    if row == 0 || col == 0 || row == 5 || col == 5 {
        return true;
    }
    let bit = (row - 1) * 4 + (col - 1);
    MARKER_CODES[id] >> (15 - bit) & 1 == 1
}

/// The 4x4 code turned a quarter turn clockwise: new cell (r, c) is old cell (3 - c, r).
pub fn rotate_code(code: u16) -> u16 {
    let mut out = 0u16;
    for r in 0..4 {
        for c in 0..4 {
            let old = (3 - c) * 4 + r;
            if code >> (15 - old) & 1 == 1 {
                out |= 1 << (15 - (r * 4 + c));
            }
        }
    }
    out
}

/// A marker found in a photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Detected {
    /// Which marker, 0 to 3.
    pub id: usize,
    /// Its outer corners in photo pixels, in the marker's own order: top left, top right, bottom
    /// right, bottom left (so the order does not depend on how the phone is turned).
    pub corners: [(f64, f64); 4],
    /// Cells that disagreed with the marker (border plus data); 0 is a perfect read.
    pub errors: u32,
}

/// Dark-pixel mask: darker than 70% of the mean of the surrounding square of side `2r + 1`.
/// A black cell next to a white quiet zone is dark; the dark slate stage, whose surroundings are
/// as dark as itself, is not.
fn dark_mask(img: &GrayImage, r: usize) -> Vec<bool> {
    let (w, h) = (img.w, img.h);
    let mut integral = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0u64;
        for x in 0..w {
            row += img.data[y * w + x] as u64;
            integral[(y + 1) * (w + 1) + x + 1] = integral[y * (w + 1) + x + 1] + row;
        }
    }
    let mut mask = vec![false; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(r);
        let y1 = (y + r + 1).min(h);
        for x in 0..w {
            let x0 = x.saturating_sub(r);
            let x1 = (x + r + 1).min(w);
            let sum = integral[y1 * (w + 1) + x1] + integral[y0 * (w + 1) + x0]
                - integral[y0 * (w + 1) + x1]
                - integral[y1 * (w + 1) + x0];
            let n = ((x1 - x0) * (y1 - y0)) as u64;
            mask[y * w + x] = (img.data[y * w + x] as u64) * 10 * n < sum * 7;
        }
    }
    mask
}

/// The four corners of a roughly convex blob, from its boundary pixels: A is the pixel farthest
/// from the centroid, C the one farthest from A, and B and D the ones farthest from the line AC on
/// either side. Works for any rotation of a quadrilateral.
fn quad_corners(boundary: &[(usize, usize)], centroid: (f64, f64)) -> Option<[(f64, f64); 4]> {
    let pts: Vec<(f64, f64)> = boundary
        .iter()
        .map(|&(x, y)| (x as f64, y as f64))
        .collect();
    let d2 = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
    let a = *pts
        .iter()
        .max_by(|p, q| d2(**p, centroid).total_cmp(&d2(**q, centroid)))?;
    let c = *pts
        .iter()
        .max_by(|p, q| d2(**p, a).total_cmp(&d2(**q, a)))?;
    let side = |p: (f64, f64)| (c.0 - a.0) * (p.1 - a.1) - (c.1 - a.1) * (p.0 - a.0);
    let b = *pts.iter().max_by(|p, q| side(**p).total_cmp(&side(**q)))?;
    let d = *pts.iter().min_by(|p, q| side(**p).total_cmp(&side(**q)))?;
    if side(b) <= 0.0 || side(d) >= 0.0 {
        return None;
    }
    let mut quad = [a, b, c, d];
    // Clockwise on screen (y down) has a positive shoelace sum; the marker's own order is too.
    let area: f64 = (0..4)
        .map(|i| quad[i].0 * quad[(i + 1) % 4].1 - quad[(i + 1) % 4].0 * quad[i].1)
        .sum();
    if area < 0.0 {
        quad.swap(1, 3);
    }
    // Pixel centres sit half a pixel inside the blob's outline: push each corner out by 0.5 px.
    for p in quad.iter_mut() {
        p.0 += 0.5 * (p.0 - centroid.0).signum();
        p.1 += 0.5 * (p.1 - centroid.1).signum();
    }
    Some(quad)
}

/// Reads the 6x6 cells of a quad whose corners are taken as the marker's TL, TR, BR, BL; returns
/// the best-matching marker and the number of disagreeing cells.
fn read_quad(img: &GrayImage, quad: &[(f64, f64); 4]) -> Option<(usize, u32)> {
    let unit = [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)];
    let h = Homography::fit(&unit, quad)?;
    let mut cells = [0.0f32; 36];
    for r in 0..6 {
        for c in 0..6 {
            let mut sum = 0.0;
            let mut n = 0.0;
            for (dx, dy) in [
                (0.0, 0.0),
                (-0.22, -0.22),
                (0.22, -0.22),
                (0.22, 0.22),
                (-0.22, 0.22),
            ] {
                let p = h.apply((c as f64 + 0.5 + dx, r as f64 + 0.5 + dy));
                if let Some(v) = img.sample(p.0, p.1) {
                    sum += v;
                    n += 1.0;
                }
            }
            if n == 0.0 {
                return None;
            }
            cells[r * 6 + c] = sum / n;
        }
    }
    let lo = cells.iter().cloned().fold(f32::MAX, f32::min);
    let hi = cells.iter().cloned().fold(f32::MIN, f32::max);
    if hi - lo < 30.0 {
        return None;
    }
    let t = (lo + hi) / 2.0;
    let black = |r: usize, c: usize| cells[r * 6 + c] < t;
    let mut border_errors = 0;
    for i in 0..6 {
        for (r, c) in [(0, i), (5, i), (i, 0), (i, 5)] {
            if !black(r, c) {
                border_errors += 1;
            }
        }
    }
    let mut code = 0u16;
    for r in 0..4 {
        for c in 0..4 {
            if black(r + 1, c + 1) {
                code |= 1 << (15 - (r * 4 + c));
            }
        }
    }
    MARKER_CODES
        .iter()
        .enumerate()
        .map(|(id, &m)| (id, (m ^ code).count_ones() + border_errors))
        .min_by_key(|&(_, e)| e)
}

/// Finds the markers in a grey photo. A marker is accepted with at most 2 wrong cells of 36; the
/// closest two codes differ in 6 data cells, so 2 errors cannot turn one marker into another.
pub fn detect(img: &GrayImage) -> Vec<Detected> {
    let (w, h) = (img.w, img.h);
    if w < 16 || h < 16 {
        return Vec::new();
    }
    let mask = dark_mask(img, (w.min(h) / 16).max(4));
    let mut seen = vec![false; w * h];
    let mut found: Vec<Detected> = Vec::new();
    let max_side = w.min(h) / 2;
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut pixels = Vec::new();
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            pixels.push((x, y));
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            let mut push = |j: usize| {
                if mask[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                push(i - 1);
            }
            if x + 1 < w {
                push(i + 1);
            }
            if y > 0 {
                push(i - w);
            }
            if y + 1 < h {
                push(i + w);
            }
        }
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        if bw < 12 || bh < 12 || bw > max_side || bh > max_side {
            continue;
        }
        if bw.max(bh) > 3 * bw.min(bh) || pixels.len() * 10 < bw * bh * 3 {
            continue;
        }
        let n = pixels.len() as f64;
        let centroid = (
            pixels.iter().map(|p| p.0 as f64).sum::<f64>() / n,
            pixels.iter().map(|p| p.1 as f64).sum::<f64>() / n,
        );
        let boundary: Vec<(usize, usize)> = pixels
            .iter()
            .copied()
            .filter(|&(x, y)| {
                x == 0
                    || y == 0
                    || x + 1 == w
                    || y + 1 == h
                    || !mask[y * w + x - 1]
                    || !mask[y * w + x + 1]
                    || !mask[(y - 1) * w + x]
                    || !mask[(y + 1) * w + x]
            })
            .collect();
        let Some(quad) = quad_corners(&boundary, centroid) else {
            continue;
        };
        let mut best: Option<Detected> = None;
        for k in 0..4 {
            let q = [
                quad[k],
                quad[(k + 1) % 4],
                quad[(k + 2) % 4],
                quad[(k + 3) % 4],
            ];
            if let Some((id, errors)) = read_quad(img, &q) {
                if errors <= 2 && best.as_ref().is_none_or(|b| errors < b.errors) {
                    best = Some(Detected {
                        id,
                        corners: q,
                        errors,
                    });
                }
            }
        }
        if let Some(d) = best {
            match found.iter_mut().find(|f| f.id == d.id) {
                Some(f) if d.errors < f.errors => *f = d,
                Some(_) => {}
                None => found.push(d),
            }
        }
    }
    found.sort_by_key(|d| d.id);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_rotations_return_the_code() {
        for code in MARKER_CODES {
            let mut c = code;
            for _ in 0..4 {
                c = rotate_code(c);
            }
            assert_eq!(c, code);
        }
    }

    #[test]
    fn codes_differ_in_at_least_6_cells_in_every_rotation() {
        let mut min = 16;
        for (i, &a) in MARKER_CODES.iter().enumerate() {
            let mut r = a;
            for _ in 0..3 {
                r = rotate_code(r);
                min = min.min((a ^ r).count_ones());
            }
            for &b in &MARKER_CODES[i + 1..] {
                let mut r = b;
                for _ in 0..4 {
                    min = min.min((a ^ r).count_ones());
                    r = rotate_code(r);
                }
            }
        }
        assert!(min >= 6, "closest pair differs in {min} cells");
    }
}
