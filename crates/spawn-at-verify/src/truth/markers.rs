//! The four corner markers. Each is 6 by 6 cells: a black border one cell wide around 4 by 4
//! data cells, like an ArUco 4x4 marker. They are not from the ArUco dictionary: these four
//! 16-bit codes were picked so that any two of them, in any of the 4 rotations, and any code
//! against its own rotations, differ in at least 6 of the 16 cells (checked by a test). A
//! detector can therefore tell the four corners apart and knows which way up each one is.

/// The data cells of markers 0 to 3 (top left, top right, bottom right, bottom left), row by
/// row from the top, most significant bit first; a 1 is a black cell.
pub const MARKER_CODES: [u16; 4] = [0xA6A3, 0x0C5C, 0x128B, 0xD23F];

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
