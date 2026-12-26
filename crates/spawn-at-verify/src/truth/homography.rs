//! A plane-to-plane perspective map (a 3x3 homography), fitted from point pairs.
//!
//! [`Homography::fit`] solves the direct linear transform with h33 = 1 by least squares, after
//! moving each point set to its centroid and scaling it to a mean distance of sqrt(2) (Hartley's
//! normalisation, which keeps the 8x8 normal equations well conditioned for pixel coordinates).

/// Maps (x, y) to ((h0 x + h1 y + h2) / w, (h3 x + h4 y + h5) / w), w = h6 x + h7 y + h8.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homography(pub [f64; 9]);

fn normaliser(pts: &[(f64, f64)]) -> [f64; 9] {
    let n = pts.len() as f64;
    let cx = pts.iter().map(|p| p.0).sum::<f64>() / n;
    let cy = pts.iter().map(|p| p.1).sum::<f64>() / n;
    let d = pts
        .iter()
        .map(|p| ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt())
        .sum::<f64>()
        / n;
    let s = if d > 1e-12 {
        std::f64::consts::SQRT_2 / d
    } else {
        1.0
    };
    [s, 0.0, -s * cx, 0.0, s, -s * cy, 0.0, 0.0, 1.0]
}

fn mul(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let mut out = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = (0..3).map(|k| a[r * 3 + k] * b[k * 3 + c]).sum();
        }
    }
    out
}

/// Solves `a x = b` (n x n, row-major) by Gaussian elimination with partial pivoting.
fn solve(mut a: Vec<f64>, mut b: Vec<f64>, n: usize) -> Option<Vec<f64>> {
    for col in 0..n {
        let pivot =
            (col..n).max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))?;
        if a[pivot * n + col].abs() < 1e-12 {
            return None;
        }
        if pivot != col {
            for k in 0..n {
                a.swap(pivot * n + k, col * n + k);
            }
            b.swap(pivot, col);
        }
        for row in col + 1..n {
            let f = a[row * n + col] / a[col * n + col];
            for k in col..n {
                a[row * n + k] -= f * a[col * n + k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let s: f64 = (row + 1..n).map(|k| a[row * n + k] * x[k]).sum();
        x[row] = (b[row] - s) / a[row * n + row];
    }
    Some(x)
}

impl Homography {
    /// The map that sends each `src[i]` to `dst[i]`; needs at least 4 pairs, no 3 of the first
    /// four on one line. `None` when the points are degenerate.
    pub fn fit(src: &[(f64, f64)], dst: &[(f64, f64)]) -> Option<Homography> {
        if src.len() < 4 || src.len() != dst.len() {
            return None;
        }
        let ts = normaliser(src);
        let td = normaliser(dst);
        let apply = |t: &[f64; 9], p: (f64, f64)| (t[0] * p.0 + t[2], t[4] * p.1 + t[5]);
        let mut ata = vec![0.0; 64];
        let mut atb = vec![0.0; 8];
        for (s, d) in src.iter().zip(dst) {
            let (x, y) = apply(&ts, *s);
            let (u, v) = apply(&td, *d);
            let rows = [
                ([x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u),
                ([0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v),
            ];
            for (row, rhs) in rows {
                for i in 0..8 {
                    atb[i] += row[i] * rhs;
                    for j in 0..8 {
                        ata[i * 8 + j] += row[i] * row[j];
                    }
                }
            }
        }
        let h = solve(ata, atb, 8)?;
        let hn = [h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1.0];
        // Undo the normalisation: H = Td^-1 * Hn * Ts.
        let td_inv = {
            let s = td[0];
            [
                1.0 / s,
                0.0,
                -td[2] / s,
                0.0,
                1.0 / s,
                -td[5] / s,
                0.0,
                0.0,
                1.0,
            ]
        };
        let m = mul(&td_inv, &mul(&hn, &ts));
        let k = m[8];
        if k.abs() < 1e-15 {
            return None;
        }
        Some(Homography(m.map(|v| v / k)))
    }

    /// Maps one point.
    pub fn apply(&self, p: (f64, f64)) -> (f64, f64) {
        let h = &self.0;
        let w = h[6] * p.0 + h[7] * p.1 + h[8];
        (
            (h[0] * p.0 + h[1] * p.1 + h[2]) / w,
            (h[3] * p.0 + h[4] * p.1 + h[5]) / w,
        )
    }

    /// The inverse map; `None` if the matrix is singular.
    pub fn inverse(&self) -> Option<Homography> {
        let m = &self.0;
        let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
            + m[2] * (m[3] * m[7] - m[4] * m[6]);
        if det.abs() < 1e-15 {
            return None;
        }
        let inv = [
            m[4] * m[8] - m[5] * m[7],
            m[2] * m[7] - m[1] * m[8],
            m[1] * m[5] - m[2] * m[4],
            m[5] * m[6] - m[3] * m[8],
            m[0] * m[8] - m[2] * m[6],
            m[2] * m[3] - m[0] * m[5],
            m[3] * m[7] - m[4] * m[6],
            m[1] * m[6] - m[0] * m[7],
            m[0] * m[4] - m[1] * m[3],
        ];
        let k = inv[8];
        if k.abs() < 1e-15 {
            return Some(Homography(inv.map(|v| v / det)));
        }
        Some(Homography(inv.map(|v| v / k)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: (f64, f64), b: (f64, f64), tol: f64) -> bool {
        (a.0 - b.0).abs() < tol && (a.1 - b.1).abs() < tol
    }

    #[test]
    fn four_corners_map_exactly_and_the_inverse_undoes_it() {
        // A 1920x1080 screen seen by a phone at 1280x720, tilted: a typical tripod view.
        let src = [(0.0, 0.0), (1920.0, 0.0), (1920.0, 1080.0), (0.0, 1080.0)];
        let dst = [
            (141.0, 92.0),
            (1170.0, 71.0),
            (1196.0, 655.0),
            (118.0, 640.0),
        ];
        let h = Homography::fit(&src, &dst).unwrap();
        for (s, d) in src.iter().zip(&dst) {
            assert!(close(h.apply(*s), *d, 1e-6), "{:?} -> {:?}", s, h.apply(*s));
        }
        let inv = h.inverse().unwrap();
        for p in [(960.0, 540.0), (10.0, 1000.0), (1900.0, 3.0)] {
            assert!(close(inv.apply(h.apply(p)), p, 1e-6));
        }
    }

    #[test]
    fn least_squares_averages_noisy_points() {
        // 16 points (four markers' corners) with +-0.5 px of alternating error.
        let truth = Homography::fit(
            &[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)],
            &[(10.0, 20.0), (90.0, 18.0), (95.0, 85.0), (8.0, 90.0)],
        )
        .unwrap();
        let mut src = Vec::new();
        let mut dst = Vec::new();
        for i in 0..16 {
            let p = ((i % 4) as f64 * 33.0, (i / 4) as f64 * 33.0);
            let q = truth.apply(p);
            let e = if i % 2 == 0 { 0.5 } else { -0.5 };
            src.push(p);
            dst.push((q.0 + e, q.1 - e));
        }
        let h = Homography::fit(&src, &dst).unwrap();
        assert!(close(h.apply((50.0, 50.0)), truth.apply((50.0, 50.0)), 0.5));
    }

    #[test]
    fn collinear_points_are_refused() {
        let line = [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)];
        assert!(Homography::fit(&line, &line).is_none());
    }
}
