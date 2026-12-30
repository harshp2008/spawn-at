//! The frame code: the number of the overlay frame and the overlay's refresh rate, drawn as a
//! row of black and white cells so that a phone video can read which screen frame it saw.
//!
//! A strip is [`CELLS`] cells wide: cell 0 is always black and cell 1 always white (the two
//! reference levels for this strip in this phone frame), then [`DATA_BITS`] data cells, most
//! significant bit first: 24 bits of frame counter, 8 bits of refresh rate in whole Hz, and a CRC-8
//! (polynomial 0x07) of those four bytes. A white cell is a 1.
//!
//! A phone frame whose exposure spans two screen frames sees some cells half-way between black and
//! white; [`decode_levels`] refuses such a strip (`Blended`) instead of guessing, and the CRC
//! catches a strip whose cells were read from two different frames.

use serde::{Deserialize, Serialize};

/// Bits of frame counter in a strip. The counter wraps after 16,777,216 frames (77 hours at 60 Hz).
pub const COUNTER_BITS: u32 = 24;
/// Data cells in a strip: 24 counter bits, 8 refresh-rate bits and 8 CRC bits.
pub const DATA_BITS: usize = 40;
/// All cells in a strip: one black and one white reference cell, then the data cells.
pub const CELLS: usize = DATA_BITS + 2;

/// What one strip says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameCode {
    /// The overlay's frame counter, modulo 2^24.
    pub counter: u32,
    /// The refresh rate the overlay believed it ran at, in whole Hz (0 = unknown).
    pub hz: u8,
}

/// Why a strip could not be read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CodeError {
    /// The white reference cell was not at least 40 levels brighter than the black one.
    LowContrast,
    /// This many data cells were between 35% and 65% of the way from black to white.
    Blended(usize),
    /// Every cell was clearly black or white, but the CRC did not match.
    BadCrc,
}

/// CRC-8 with polynomial 0x07, initial value 0, no reflection (the "CRC-8/SMBUS" variant).
pub fn crc8(bytes: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &b in bytes {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

impl FrameCode {
    /// The four bytes the CRC covers: counter (24 bits, big endian) then hz.
    fn payload(&self) -> [u8; 4] {
        let c = self.counter & ((1 << COUNTER_BITS) - 1);
        [(c >> 16) as u8, (c >> 8) as u8, c as u8, self.hz]
    }

    /// The data cells, most significant bit first; `true` is a white cell.
    pub fn to_bits(&self) -> [bool; DATA_BITS] {
        let p = self.payload();
        let bytes = [p[0], p[1], p[2], p[3], crc8(&p)];
        let mut bits = [false; DATA_BITS];
        for (i, bit) in bits.iter_mut().enumerate() {
            *bit = bytes[i / 8] >> (7 - i % 8) & 1 == 1;
        }
        bits
    }

    /// Reads data cells back; `None` if the CRC does not match.
    pub fn from_bits(bits: &[bool; DATA_BITS]) -> Option<Self> {
        let mut bytes = [0u8; 5];
        for (i, &bit) in bits.iter().enumerate() {
            if bit {
                bytes[i / 8] |= 1 << (7 - i % 8);
            }
        }
        if crc8(&bytes[..4]) != bytes[4] {
            return None;
        }
        Some(FrameCode {
            counter: (bytes[0] as u32) << 16 | (bytes[1] as u32) << 8 | bytes[2] as u32,
            hz: bytes[3],
        })
    }
}

/// Decodes one strip from the mean brightness of each of its [`CELLS`] cells (any scale, for
/// example 0 to 255). Cell 0 must be the black reference and cell 1 the white one.
pub fn decode_levels(levels: &[f32; CELLS]) -> Result<FrameCode, CodeError> {
    let black = levels[0];
    let white = levels[1];
    if white - black < 40.0 {
        return Err(CodeError::LowContrast);
    }
    let mut bits = [false; DATA_BITS];
    let mut unsure = 0;
    for (i, bit) in bits.iter_mut().enumerate() {
        let t = (levels[i + 2] - black) / (white - black);
        if t > 0.65 {
            *bit = true;
        } else if t >= 0.35 {
            unsure += 1;
        }
    }
    if unsure > 0 {
        return Err(CodeError::Blended(unsure));
    }
    FrameCode::from_bits(&bits).ok_or(CodeError::BadCrc)
}

/// Cells [`decode_levels_soft`] may try flipping: the least certain ones.
pub const SOFT_CANDIDATES: usize = 4;

/// Like [`decode_levels`], but when the strict read fails it tries flipping one of the
/// [`SOFT_CANDIDATES`] least certain cells (those closest to half-way), and takes the result
/// when exactly one candidate passes the CRC. Every other data cell must still be clearly
/// black or white (under 30% or over 70% of the way). Returns the code and how many cells were
/// flipped (0 or 1).
///
/// Why: on the old laptop's panel a cell going from white to black is still grey a whole frame
/// later, and the lowest counter bit changes on every frame, so the strict read never saw an
/// even frame (93 of 185 screen frames of a real clip, all odd). With one flip allowed, all 185
/// were read, and 1 of 1093 reads was off the expected sequence (MEASURED on clip
/// plant-topleft-002 of the session flash-truth-session-01).
pub fn decode_levels_soft(levels: &[f32; CELLS]) -> Result<(FrameCode, u32), CodeError> {
    let strict = decode_levels(levels);
    let err = match strict {
        Ok(c) => return Ok((c, 0)),
        Err(CodeError::LowContrast) => return Err(CodeError::LowContrast),
        Err(e) => e,
    };
    let black = levels[0];
    let white = levels[1];
    let t: Vec<f32> = (0..DATA_BITS)
        .map(|i| (levels[i + 2] - black) / (white - black))
        .collect();
    let mut order: Vec<usize> = (0..DATA_BITS).collect();
    order.sort_by(|a, b| (t[*a] - 0.5).abs().total_cmp(&(t[*b] - 0.5).abs()));
    if order[SOFT_CANDIDATES..]
        .iter()
        .any(|i| (0.3..=0.7).contains(&t[*i]))
    {
        return Err(err);
    }
    let mut bits = [false; DATA_BITS];
    for (bit, v) in bits.iter_mut().zip(&t) {
        *bit = *v > 0.5;
    }
    let mut found: Option<FrameCode> = FrameCode::from_bits(&bits);
    let mut count = usize::from(found.is_some());
    let mut flips = 0;
    for &i in &order[..SOFT_CANDIDATES] {
        let mut b = bits;
        b[i] = !b[i];
        if let Some(c) = FrameCode::from_bits(&b) {
            if found != Some(c) {
                count += 1;
                found = Some(c);
                flips = 1;
            }
        }
    }
    match (count, found) {
        (1, Some(c)) => Ok((c, flips)),
        _ => Err(err),
    }
}

/// The strip's cell levels as drawn (0 black, 255 white), for tests and the synthetic clips.
pub fn strip_levels(code: FrameCode) -> [f32; CELLS] {
    let mut levels = [0.0; CELLS];
    levels[1] = 255.0;
    for (i, bit) in code.to_bits().iter().enumerate() {
        levels[i + 2] = if *bit { 255.0 } else { 0.0 };
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_decoding_recovers_one_grey_cell_and_refuses_more() {
        let code = FrameCode {
            counter: 0x00_1234,
            hz: 60,
        };
        let mut levels = strip_levels(code);
        assert_eq!(decode_levels_soft(&levels), Ok((code, 0)));
        // The lowest counter bit (cell 2 + 23) is 0 here; a slow panel leaves it at 60% grey.
        levels[2 + 23] = 0.6 * 255.0;
        assert!(decode_levels(&levels).is_err());
        assert_eq!(decode_levels_soft(&levels), Ok((code, 1)));
        // A second cell at 55% grey outside the candidates' reach makes it ambiguous or too
        // uncertain: never a guess with two cells changed.
        let mut two = levels;
        for i in [2, 2 + 23, 2 + 30, 2 + 35, 2 + 38] {
            two[i] = 0.5 * 255.0;
        }
        assert!(decode_levels_soft(&two).is_err());
        // Low contrast is never rescued.
        let mut flat = levels;
        flat[1] = 20.0;
        assert_eq!(decode_levels_soft(&flat), Err(CodeError::LowContrast));
    }

    #[test]
    fn crc8_matches_the_smbus_check_value() {
        // The published check value of CRC-8/SMBUS for the ASCII string "123456789" is 0xF4.
        assert_eq!(crc8(b"123456789"), 0xF4);
    }

    #[test]
    fn round_trips_counters_at_the_edges() {
        for counter in [0, 1, 255, 256, 65_535, 1_000_000, (1 << 24) - 1] {
            for hz in [0, 60, 120, 144, 255] {
                let code = FrameCode { counter, hz };
                assert_eq!(decode_levels(&strip_levels(code)), Ok(code));
            }
        }
    }

    #[test]
    fn counter_above_24_bits_wraps() {
        let code = FrameCode {
            counter: (1 << 24) + 5,
            hz: 60,
        };
        let back = FrameCode::from_bits(&code.to_bits()).unwrap();
        assert_eq!(back.counter, 5);
    }

    #[test]
    fn a_half_grey_cell_is_refused_not_guessed() {
        // A phone frame exposed across frames 7 and 8 sees the cells that differ at mid grey.
        let a = strip_levels(FrameCode { counter: 7, hz: 60 });
        let b = strip_levels(FrameCode { counter: 8, hz: 60 });
        let mut mix = [0.0; CELLS];
        for i in 0..CELLS {
            mix[i] = (a[i] + b[i]) / 2.0;
        }
        assert!(matches!(decode_levels(&mix), Err(CodeError::Blended(n)) if n > 0));
    }

    #[test]
    fn cells_from_two_frames_fail_the_crc() {
        // A torn read: the first half of the cells from frame 0x00FFFF, the rest from 0x010000.
        let a = strip_levels(FrameCode {
            counter: 0x00FFFF,
            hz: 60,
        });
        let b = strip_levels(FrameCode {
            counter: 0x010000,
            hz: 60,
        });
        let mut torn = a;
        torn[CELLS / 2..].copy_from_slice(&b[CELLS / 2..]);
        assert_eq!(decode_levels(&torn), Err(CodeError::BadCrc));
    }

    #[test]
    fn dim_strip_is_low_contrast() {
        let mut levels = strip_levels(FrameCode { counter: 3, hz: 60 });
        for l in levels.iter_mut() {
            *l = 100.0 + *l / 255.0 * 30.0;
        }
        assert_eq!(decode_levels(&levels), Err(CodeError::LowContrast));
    }

    #[test]
    fn dark_but_contrasty_strip_still_reads() {
        // A phone that underexposes the screen: black at 20, white at 90.
        let code = FrameCode {
            counter: 123_456,
            hz: 60,
        };
        let mut levels = strip_levels(code);
        for l in levels.iter_mut() {
            *l = 20.0 + *l / 255.0 * 70.0;
        }
        assert_eq!(decode_levels(&levels), Ok(code));
    }
}
