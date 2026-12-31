//! From a phone clip to a verdict: flash or no flash, with the frames saved as proof.
//!
//! 1. Calibrate: find the three corner markers (layout version 2 draws none at the top left) in
//!    the first frames and fit the map from screen pixels to phone pixels from their 12 corners.
//!    Then track: the markers are found again in every phone frame and the map refitted when at
//!    least 2 are seen, since a tripod can still drift (17 phone pixels in 3.8 s on the first real
//!    clip). A frame where fewer are seen keeps the last map.
//! 2. Read every phone frame's two frame-code strips. A frame is clean when both strips read the
//!    same code, or one decodes and the other does not (covered or caught mid-change). Torn
//!    frames (the two strips disagree) and frames with neither strip are skipped.
//! 3. Group consecutive clean frames by counter: one group per screen frame. Its middle frame is
//!    warped to a flat view of the whole screen, `stage_width` pixels wide, with brightness
//!    normalised by the strip's black and white cells. The parts the overlay draws on
//!    ([`Layout::masked`]) are painted one fixed colour in the view, so they never count.
//! 4. Compare every screen frame after the launch with the frame before the launch ("before") and
//!    the last frame of the clip ("final", the settled window). A pixel is foreign when it differs
//!    from both by more than `threshold` (after a 3x3 erosion that removes single-pixel noise).
//!    Foreign pixels outside the final window's box (grown by `margin`) mean the window was shown
//!    somewhere else: `misplaced`. Foreign pixels inside it, over `content_share` of the box, mean
//!    it showed other content, such as a black or white frame: `content`. Either is a flash.
//!    Exception: a frame with only `content` that matches the final window scaled and faded in
//!    over "before" is the desktop's open animation at the right place, labelled `opening` and
//!    not counted as a flash (`allow_opening`). Two scalings are tried: about the window's centre
//!    (0.70 to 1.00), and GNOME Shell's own map animation, which grows the window from its bottom
//!    centre (`OpeningModel::BottomCentre`); the latter must not shrink from frame to frame. The
//!    model may add part of the previous frame's picture (the panel's after-image). When neither
//!    scaling fits, a frame whose box holds only colours between "before" and "final" (the window
//!    at full size at its own place, fading in or partly drawn) is `opening` too, model
//!    `own-place` (`own_place`, Harsh's rule of 2026-12-31). Anything outside the box is never an
//!    animation: a window shown elsewhere first stays `misplaced`.
//! 5. Screen frames that no clean phone frame saw are listed; a clean verdict with any of them in
//!    the judged range is marked incomplete, since a flash could have been in a missing frame.

use std::path::Path;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::code::{decode_levels_soft, CodeError, FrameCode, CELLS};
use super::homography::Homography;
use super::image::{GrayImage, RgbImage};
use super::layout::{Layout, Rect};
use super::markers::{detect, Detected};
use super::video::FrameSource;

/// Tuning of the analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Options {
    /// Width of the flat stage view in pixels.
    pub stage_width: usize,
    /// Per-channel difference (0 to 255, after normalisation) that counts as a change.
    pub threshold: u8,
    /// Share of the stage's pixels that must be foreign outside the window's box.
    pub misplaced_share: f64,
    /// Share of the window's box that must be foreign inside it.
    pub content_share: f64,
    /// Growth of the window's box on each side, as a share of the stage width (shadows, borders).
    pub margin: f64,
    /// How many frames from the start are searched for the markers.
    pub calibration_frames: usize,
    /// Do not count the desktop's open animation (grow and fade in at the final place) as a flash.
    pub allow_opening: bool,
    /// Compare brightness only (BT.601 luma) instead of each colour channel: ignores the colour
    /// moire a close camera sees on the screen's pixel grid.
    #[serde(default)]
    pub luma: bool,
    /// Shift tolerance in stage pixels: a pixel is foreign only if it differs from every
    /// pixel within this distance in the before and the final picture (see `diff_mask_near`).
    #[serde(default)]
    pub shift_px: usize,
    /// With `allow_opening`: also call a frame `opening` when the window appears at its own place
    /// at full size, fading in or partly drawn, with nothing in its box outside the range between
    /// "before" and "final" (`own_place_share`). Harsh's rule of 2026-12-31: a full-size window
    /// fading in at its own final place for a frame is an opening, not a flash.
    #[serde(default = "default_own_place")]
    pub own_place: bool,
}

fn default_own_place() -> bool {
    true
}

impl Default for Options {
    fn default() -> Options {
        Options {
            stage_width: 480,
            threshold: 40,
            misplaced_share: 0.002,
            content_share: 0.05,
            margin: 0.02,
            calibration_frames: 12,
            allow_opening: true,
            luma: false,
            shift_px: 0,
            own_place: true,
        }
    }
}

/// The map found by calibration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Calibration {
    /// Screen pixels to phone pixels, row-major 3x3.
    pub screen_to_phone: [f64; 9],
    /// The markers found (0 top left, 1 top right, 2 bottom right, 3 bottom left).
    pub markers: Vec<usize>,
    /// Mean distance between the found corners and where the map puts them, in phone pixels.
    pub residual_px: f64,
    /// The phone frame they were found in.
    pub frame: usize,
}

/// Finds the markers in up to `n` frames and fits the map from the frame with the most markers.
pub fn calibrate(frames: &[RgbImage], layout: &Layout) -> Result<Calibration, String> {
    let mut best: Option<Calibration> = None;
    for (i, f) in frames.iter().enumerate() {
        let found = detect(&f.to_gray());
        if found.len() < 3 {
            continue;
        }
        let mut src = Vec::new();
        let mut dst = Vec::new();
        for d in &found {
            for (s, p) in layout.marker_corners(d.id).iter().zip(d.corners) {
                src.push(*s);
                dst.push(p);
            }
        }
        let Some(h) = Homography::fit(&src, &dst) else {
            continue;
        };
        let residual = src
            .iter()
            .zip(&dst)
            .map(|(s, d)| {
                let p = h.apply(*s);
                ((p.0 - d.0).powi(2) + (p.1 - d.1).powi(2)).sqrt()
            })
            .sum::<f64>()
            / src.len() as f64;
        let better = match &best {
            None => true,
            Some(b) => {
                found.len() > b.markers.len()
                    || (found.len() == b.markers.len() && residual < b.residual_px)
            }
        };
        if better {
            best = Some(Calibration {
                screen_to_phone: h.0,
                markers: found.iter().map(|d| d.id).collect(),
                residual_px: residual,
                frame: i,
            });
        }
        if best
            .as_ref()
            .is_some_and(|b| b.markers.len() == 4 && b.residual_px < 1.5)
        {
            break;
        }
    }
    best.ok_or_else(|| {
        format!(
            "fewer than 3 corner markers found in the first {} frames",
            frames.len()
        )
    })
}

/// Follows the camera from one phone frame to the next. With 3 or more markers found the map is
/// refitted from their corners (`true`). With 1 or 2 (a window can cover a marker) a full refit
/// from two tight clusters of corners would extrapolate badly, so the current map is only
/// shifted by the mean distance between where it puts those corners and where they were found
/// (`false`). With none, `None`: keep the current map.
fn track(found: &[Detected], layout: &Layout, current: &Homography) -> Option<(Homography, bool)> {
    if found.is_empty() {
        return None;
    }
    let mut src = Vec::new();
    let mut dst = Vec::new();
    for d in found {
        for (s, p) in layout.marker_corners(d.id).iter().zip(d.corners) {
            src.push(*s);
            dst.push(p);
        }
    }
    if found.len() >= 3 {
        if let Some(h) = Homography::fit(&src, &dst) {
            return Some((h, true));
        }
    }
    let n = src.len() as f64;
    let (mut dx, mut dy) = (0.0, 0.0);
    for (s, p) in src.iter().zip(&dst) {
        let q = current.apply(*s);
        dx += (p.0 - q.0) / n;
        dy += (p.1 - q.1) / n;
    }
    let h = current.0;
    Some((
        Homography([
            h[0] + dx * h[6],
            h[1] + dx * h[7],
            h[2] + dx * h[8],
            h[3] + dy * h[6],
            h[4] + dy * h[7],
            h[5] + dy * h[8],
            h[6],
            h[7],
            h[8],
        ]),
        false,
    ))
}

/// The farthest a screen corner lands from where map `a` puts it, under map `b`, in phone pixels.
fn drift(a: &Homography, b: &Homography, layout: &Layout) -> f64 {
    let (w, h) = (layout.width as f64, layout.height as f64);
    [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
        .iter()
        .map(|p| {
            let (pa, pb) = (a.apply(*p), b.apply(*p));
            ((pa.0 - pb.0).powi(2) + (pa.1 - pb.1).powi(2)).sqrt()
        })
        .fold(0.0, f64::max)
}

/// How one phone frame's strips read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FrameRead {
    /// One screen frame, cleanly.
    Clean(FrameCode),
    /// One screen frame, read from one strip only (0 the top strip, 1 the bottom one); the
    /// other did not decode.
    OneStrip(FrameCode, usize),
    /// The strips show two different screen frames.
    Torn(FrameCode, FrameCode),
    /// Neither strip could be used.
    Unreadable(Option<CodeError>, Option<CodeError>),
}

struct Sampler {
    /// Per strip, per cell: points in phone pixels.
    cells: [Vec<Vec<(f64, f64)>>; 2],
    /// Per stage-view pixel: the point in phone pixels.
    stage: Vec<(f64, f64)>,
    /// Per stage-view pixel: in [`Layout::masked`], so not judged.
    masked: Vec<bool>,
    stage_w: usize,
    stage_h: usize,
}

impl Sampler {
    fn new(layout: &Layout, h: &Homography, stage_width: usize) -> Sampler {
        // Layout coordinates are pixel edges; phone samples are taken at pixel centres.
        let to_phone = |p: (f64, f64)| {
            let q = h.apply(p);
            (q.0 - 0.5, q.1 - 0.5)
        };
        let strip_points = |strip: &Rect| {
            (0..CELLS)
                .map(|i| {
                    let ((cx, cy), (cw, ch)) = Layout::cell_center(strip, i);
                    let mut pts = Vec::new();
                    for dy in [-0.25, 0.0, 0.25] {
                        for dx in [-0.25, 0.0, 0.25] {
                            pts.push(to_phone((cx + dx * cw, cy + dy * ch)));
                        }
                    }
                    pts
                })
                .collect()
        };
        let s = layout.stage;
        let scale = stage_width as f64 / s.w;
        let stage_h = (s.h * scale).round().max(1.0) as usize;
        let masked_rects = layout.masked();
        let mut stage = Vec::with_capacity(stage_width * stage_h);
        let mut masked = Vec::with_capacity(stage_width * stage_h);
        for y in 0..stage_h {
            for x in 0..stage_width {
                let p = (
                    s.x + (x as f64 + 0.5) / scale,
                    s.y + (y as f64 + 0.5) / scale,
                );
                masked.push(masked_rects.iter().any(|r| r.contains(p.0, p.1)));
                stage.push(to_phone(p));
            }
        }
        Sampler {
            cells: [
                strip_points(&layout.strip_top),
                strip_points(&layout.strip_bottom),
            ],
            stage,
            masked,
            stage_w: stage_width,
            stage_h,
        }
    }

    /// Unmasked pixels of the stage view.
    fn judged_px(&self) -> usize {
        self.masked.iter().filter(|m| !**m).count()
    }

    /// The mean brightness of each cell of strip `which`; `None` if a cell falls off the picture.
    fn strip_levels(&self, gray: &GrayImage, which: usize) -> Option<[f32; CELLS]> {
        let mut levels = [0.0f32; CELLS];
        for (i, pts) in self.cells[which].iter().enumerate() {
            let vals: Vec<f32> = pts.iter().filter_map(|p| gray.sample(p.0, p.1)).collect();
            if vals.is_empty() {
                return None;
            }
            levels[i] = vals.iter().sum::<f32>() / vals.len() as f32;
        }
        Some(levels)
    }

    fn read(&self, gray: &GrayImage) -> (FrameRead, Option<(f32, f32)>) {
        let levels = [self.strip_levels(gray, 0), self.strip_levels(gray, 1)];
        // Soft decoding: one grey cell may be settled by the CRC (see `decode_levels_soft`).
        let code = |l: &Option<[f32; CELLS]>| match l {
            Some(l) => decode_levels_soft(l).map(|(c, _)| c),
            None => Err(CodeError::LowContrast),
        };
        let (top, bottom) = (code(&levels[0]), code(&levels[1]));
        // Brightness references: the black and white cells of every strip that is not covered
        // (white at least 40 levels over black), whether or not its data decoded. Those two
        // cells never change, so they are good even in a picture caught mid-change. Taking
        // only the strip that decoded made the scale jump between pictures: the camera sees
        // the top and the bottom of the screen at different brightness, and a screen where
        // nothing changed looked "still changing" in 13 of 20 such clips (2026-12-31).
        let refs: Vec<(f32, f32)> = levels
            .iter()
            .flatten()
            .filter(|l| l[1] - l[0] >= 40.0)
            .map(|l| (l[0], l[1]))
            .collect();
        let scale = (!refs.is_empty()).then(|| {
            let n = refs.len() as f32;
            (
                refs.iter().map(|r| r.0).sum::<f32>() / n,
                refs.iter().map(|r| r.1).sum::<f32>() / n,
            )
        });
        match (top, bottom) {
            (Ok(a), Ok(c)) if a == c => (FrameRead::Clean(a), scale),
            (Ok(a), Ok(c)) => (FrameRead::Torn(a, c), scale),
            // One strip decoded (its CRC holds) and the other did not, for any reason: a test
            // window or a desktop banner can cover a strip, and on a slow LCD panel one strip
            // can be caught mid-change while the other has settled. Throwing such pictures
            // away hid whole screen frames (on the first real clip, 755 of 810 pictures).
            (Ok(a), Err(_)) => (FrameRead::OneStrip(a, 0), scale),
            (Err(_), Ok(c)) => (FrameRead::OneStrip(c, 1), scale),
            (t, b) => (FrameRead::Unreadable(t.err(), b.err()), None),
        }
    }

    /// The flat stage view, brightness mapped so that the strip's black is 0 and white 255.
    /// Masked pixels are [`MASKED`] in every view, so they never differ between frames.
    fn warp(&self, img: &RgbImage, black: f32, white: f32) -> Vec<u8> {
        let gain = 255.0 / (white - black).max(1.0);
        let mut out = Vec::with_capacity(self.stage.len() * 3);
        for (p, m) in self.stage.iter().zip(&self.masked) {
            if *m {
                out.extend_from_slice(&MASKED);
                continue;
            }
            let rgb = img.sample(p.0, p.1).unwrap_or([0.0; 3]);
            for v in rgb {
                out.push(((v - black) * gain).round().clamp(0.0, 255.0) as u8);
            }
        }
        out
    }
}

/// Pictures to wait before a counter's group is closed: 3 screen frames at 4 pictures each.
const GROUP_WINDOW: usize = 12;

/// How a picture in a group was read: one strip, both strips agreeing, or torn across this
/// screen frame and the next or previous one.
const KIND_ONE_STRIP: u8 = 0;
const KIND_TWO_STRIPS: u8 = 1;
const KIND_TORN: u8 = 2;

/// Which strips of a picture read its group's counter: bit 0 the top strip, bit 1 the bottom.
const READ_TOP: u8 = 1;
const READ_BOTTOM: u8 = 2;

/// A picture waiting in its counter's group: phone frame index, the picture, the strip's black
/// and white levels, the sampler of its tracked map, its kind, and which strips read the
/// counter ([`READ_TOP`], [`READ_BOTTOM`]).
type Pending = (usize, RgbImage, f32, f32, Rc<Sampler>, u8, u8);

/// Adds a closed group's pictures to the verdict's counts: clean (and one-strip) when kept,
/// implausible when dropped for lack of support. Torn pictures are already counted as torn;
/// a kept group made only of torn pictures is counted in `torn_only_groups`.
fn count_group(v: &mut Verdict, pics: &[Pending], kept: bool) {
    let not_torn = pics.iter().filter(|p| p.5 != KIND_TORN).count();
    let ones = pics.iter().filter(|p| p.5 == KIND_ONE_STRIP).count();
    if kept {
        v.clean_frames += not_torn;
        v.one_strip_frames += ones;
        if not_torn == 0 {
            v.torn_only_groups += 1;
        }
    } else {
        v.implausible_frames += not_torn;
    }
}

/// The colour of masked pixels in the stage views and proof pictures: a dark violet that the
/// overlay never draws, so masked parts stand out in a proof picture.
const MASKED: [u8; 3] = [0x30, 0x00, 0x40];

/// One screen frame as the phone saw it.
struct Group {
    counter: u32,
    first_phone_frame: usize,
    phone_frames: usize,
    /// Judged from a torn picture only: part of it may show the next or the previous frame,
    /// so it can show a flash but never serves as the before or final reference.
    torn: bool,
    stage: Vec<u8>,
    /// The views the `misplaced` check judges the top half and the bottom half of the stage
    /// on: the middle picture whose top strip read this counter, and the middle one whose
    /// bottom strip did. `None`: the same picture as `stage`, or no such picture.
    ///
    /// Why: the camera sees the top of the screen about a frame ahead of the bottom. A picture
    /// whose bottom strip reads c can already show frame c + 1 at the top, and one whose top
    /// strip reads c can still show c - 1 at the bottom. Each half is taken from a picture
    /// that read this frame at that end of the screen.
    top: Option<Vec<u8>>,
    bottom: Option<Vec<u8>>,
}

impl Group {
    /// The view the `misplaced` check judges stage row `y` on (of `h` rows).
    fn half(&self, y: usize, h: usize) -> &[u8] {
        let side = if 2 * y < h { &self.top } else { &self.bottom };
        side.as_deref().unwrap_or(&self.stage)
    }

    /// The whole stage (`w` x `h`, RGB) put together from [`Group::half`]: every row from a
    /// picture that read this frame at that end of the screen.
    fn composed(&self, w: usize, h: usize) -> Vec<u8> {
        (0..h)
            .flat_map(|y| self.half(y, h)[y * w * 3..(y + 1) * w * 3].iter().copied())
            .collect()
    }
}

/// The judgement of one screen frame after the launch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenFrame {
    /// Its frame counter.
    pub counter: u32,
    /// The first phone frame that saw it cleanly, and how many did.
    pub phone_frames: (usize, usize),
    /// Foreign pixels outside the window's box, as a share of the stage.
    pub misplaced: f64,
    /// Foreign pixels inside the box, as a share of the box.
    pub content: f64,
    /// `misplaced`, `content`, both, `opening`, or none.
    pub kinds: Vec<String>,
    /// For `opening`: the fitted scale (or progress, for `bottom-centre`) and fade. For
    /// `own-place`: 1.0 and the share of the box the rule explains (1 minus the misses).
    #[serde(default)]
    pub opening: Option<[f64; 2]>,
    /// For `opening`: which model explained it, `centre`, `bottom-centre` or `own-place`.
    #[serde(default)]
    pub opening_model: Option<String>,
    /// For `opening`: the weight of the previous frame's picture in the fit (0 to 1).
    #[serde(default)]
    pub opening_ghost: Option<f64>,
}

/// The analysis of one clip.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verdict {
    /// `flash`, `clean`, `no_window` or `cannot_judge`.
    pub verdict: String,
    /// Why, in words.
    pub reasons: Vec<String>,
    /// For `clean`: every screen frame from before the launch to the settled window was seen.
    pub complete: bool,
    /// Which kinds of flash were seen.
    pub kinds: Vec<String>,
    /// Counters of the screen frames that flashed.
    pub flash_counters: Vec<u32>,
    /// Counters of the screen frames taken as the open animation, not a flash.
    #[serde(default)]
    pub opening_counters: Vec<u32>,
    /// Phone frames in the clip, and how they read.
    pub phone_frames: usize,
    /// Phone frames that read one screen frame cleanly.
    pub clean_frames: usize,
    /// Of the clean frames, those read from one strip only (the other did not decode). Such a
    /// picture cannot be checked for tearing.
    #[serde(default)]
    pub one_strip_frames: usize,
    /// Reads thrown away because their counter had no support (one picture, one strip, and no
    /// neighbouring counter read): misreads that passed the CRC.
    #[serde(default)]
    pub implausible_frames: usize,
    /// Two-strip reads of a screen frame whose group was already closed (more than 12 pictures
    /// after its last one), not used.
    #[serde(default)]
    pub late_frames: usize,
    /// Screen frames judged from a torn picture only (one that also shows the next or the
    /// previous frame), because no clean picture saw them.
    #[serde(default)]
    pub torn_only_groups: usize,
    /// Phone frames where all three markers were found again and the map refitted.
    #[serde(default)]
    pub refit_frames: usize,
    /// Phone frames where only 1 or 2 markers were found and the map was shifted to them.
    #[serde(default)]
    pub shifted_frames: usize,
    /// The farthest any screen corner moved in the phone picture from the calibration map, in
    /// phone pixels: how much the camera drifted during the clip.
    #[serde(default)]
    pub max_drift_px: f64,
    /// Phone frames whose two strips disagreed.
    pub torn_frames: usize,
    /// Phone frames with no usable strip.
    pub unreadable_frames: usize,
    /// The overlay's refresh rate from the frame code (0 = it did not know).
    pub screen_hz: u8,
    /// Mean clean phone frames per screen frame seen.
    pub phone_frames_per_screen_frame: f64,
    /// The container's frame rate, if the clip states one.
    pub clip_fps: Option<f64>,
    /// First and last counters seen.
    pub counters_seen: Option<(u32, u32)>,
    /// The launch's counter, the "before" frame's and the settled one's.
    pub launch_counter: Option<u32>,
    /// Counter of the frame used as "before".
    pub before_counter: Option<u32>,
    /// Counter of the settled frame.
    pub final_counter: Option<u32>,
    /// Screen frames between "before" and "final" that no clean phone frame saw (at most 50 listed).
    pub missing_counters: Vec<u32>,
    /// How many were missing.
    pub missing_count: usize,
    /// The settled window's box in the stage view: x0, y0, x1, y1 as shares of its width and height.
    pub window_box: Option<[f64; 4]>,
    /// Every judged screen frame.
    pub frames: Vec<ScreenFrame>,
    /// The map from calibration.
    pub calibration: Option<Calibration>,
    /// The options used.
    pub options: Options,
    /// Files written as proof, relative to the output folder.
    pub proof: Vec<String>,
}

/// Pixels that differ by more than `t`: in any one channel, or with `luma` in brightness only
/// (BT.601 weights), which ignores colour-only changes such as the colour moire a camera sees
/// on a screen's pixel grid.
fn diff_mask(a: &[u8], b: &[u8], t: u8, luma: bool) -> Vec<bool> {
    let y = |p: &[u8]| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    a.chunks(3)
        .zip(b.chunks(3))
        .map(|(p, q)| {
            if luma {
                (y(p) - y(q)).abs() > t as f32
            } else {
                (0..3).any(|c| p[c].abs_diff(q[c]) > t)
            }
        })
        .collect()
}

/// Like [`diff_mask`], but a pixel of `a` counts as different only if it differs from every
/// pixel of `b` within `r` pixels (a square of side 2r+1): a picture misplaced by up to `r`
/// pixels (camera shake, a tracking error) then shows no change along sharp edges. `r` 0 is
/// [`diff_mask`].
fn diff_mask_near(a: &[u8], b: &[u8], t: u8, luma: bool, w: usize, r: usize) -> Vec<bool> {
    let mut out = diff_mask(a, b, t, luma);
    if r == 0 || w == 0 {
        return out;
    }
    let h = out.len() / w;
    let y = |p: &[u8]| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    let differs = |p: &[u8], q: &[u8]| {
        if luma {
            (y(p) - y(q)).abs() > t as f32
        } else {
            (0..3).any(|c| p[c].abs_diff(q[c]) > t)
        }
    };
    for py in 0..h {
        for px in 0..w {
            let i = py * w + px;
            if !out[i] {
                continue;
            }
            let p = &a[i * 3..i * 3 + 3];
            'near: for qy in py.saturating_sub(r)..=(py + r).min(h - 1) {
                for qx in px.saturating_sub(r)..=(px + r).min(w - 1) {
                    let j = qy * w + qx;
                    if !differs(p, &b[j * 3..j * 3 + 3]) {
                        out[i] = false;
                        break 'near;
                    }
                }
            }
        }
    }
    out
}

fn erode(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut out = vec![false; mask.len()];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            out[y * w + x] = (0..3).all(|dy| (0..3).all(|dx| mask[(y + dy - 1) * w + x + dx - 1]));
        }
    }
    out
}

/// One way a frame can be the desktop's open animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpeningModel {
    /// The final window scaled evenly about the centre of its box, 0.70 to 1.00.
    Centre,
    /// GNOME Shell's map animation for a normal window (`windowManager.js`, `_mapWindow`, read on
    /// GNOME Shell 50.1): pivot at the bottom centre (`set_pivot_point(0.5, 1.0)`), width scale
    /// `0.01 + 0.99 p` and height scale `0.05 + 0.95 p`, opacity `p`, for progress `p`.
    BottomCentre,
}

/// The best explanation of a frame as the open animation.
#[derive(Debug, Clone, Copy)]
struct OpeningFit {
    model: OpeningModel,
    /// The scale (`Centre`) or the progress `p` (`BottomCentre`).
    scale: f64,
    /// For a picture that holds two steps of the animation: the later progress.
    scale2: Option<f64>,
    /// The fade of the scaled window over "before", 0 to 1.
    alpha: f64,
    /// The weight of the previous screen frame's picture (the panel's after-image), 0 to 1.
    ghost: f64,
    /// Part of the window's box the model leaves unexplained.
    share: f64,
}

/// The bounding box (inclusive) of the largest 4-connected set of `true` pixels in `mask`, or
/// `None` when it is empty. The settled window is one such set; a dock or panel that changed
/// elsewhere on the screen is another, and must not move the pivot of the animation model.
fn largest_component(mask: &[bool], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let mut label = vec![false; mask.len()];
    let mut best: Option<(usize, (usize, usize, usize, usize))> = None;
    let mut stack = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || label[start] {
            continue;
        }
        let (mut n, mut b) = (0usize, (w, h, 0usize, 0usize));
        label[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            n += 1;
            b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
            let mut visit = |j: usize| {
                if mask[j] && !label[j] {
                    label[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < w {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - w);
            }
            if y + 1 < h {
                visit(i + w);
            }
        }
        if best.is_none_or(|(m, _)| n > m) {
            best = Some((n, b));
        }
    }
    best.map(|(_, b)| b)
}

/// How well a frame is explained as the desktop's open animation: the final window (its box
/// `win`, inclusive stage pixels) scaled about a pivot and faded in over `before`, plus some of
/// the previous screen frame's picture `prev` (a panel that is slow to change keeps an
/// after-image; the planted window fades over about 1.5 frames). Two models are tried:
/// [`OpeningModel::Centre`] (scales 0.70 to 1.00) and [`OpeningModel::BottomCentre`] (progress
/// 0.20 to 1.00), in steps of 0.01. For each, the fade and the after-image weight are the
/// least-squares fit over the grown box `grown`. A pixel is missed when the model is more than
/// `t` off and the pixel is foreign (`foreign`: differs from both "before" and "final") or the
/// model puts a window where the frame shows none. The share is the missed pixels after a 3x3
/// erosion, out of the box's area. When no single step leaves at most `enough` unexplained,
/// pairs of bottom-centre steps up to 0.30 apart are tried, one of them within 0.03 of the best
/// single step. Returns the best fit.
#[allow(clippy::too_many_arguments)]
fn opening_fit(
    frame: &[u8],
    before: &[u8],
    fin: &[u8],
    prev: &[u8],
    foreign: &[bool],
    (sw, sh): (usize, usize),
    win: (usize, usize, usize, usize),
    grown: (usize, usize, usize, usize),
    t: u8,
    enough: f64,
) -> OpeningFit {
    let (x0, y0, x1, y1) = win;
    let (gx0, gy0, gx1, gy1) = grown;
    let box_px = ((x1 - x0 + 1) * (y1 - y0 + 1)) as f64;
    let px = |img: &[u8], i: usize| {
        [
            img[i * 3] as f64,
            img[i * 3 + 1] as f64,
            img[i * 3 + 2] as f64,
        ]
    };
    let mut candidates = Vec::new();
    for step in 0..=30 {
        let s = 0.70 + step as f64 * 0.01;
        candidates.push((OpeningModel::Centre, s, s, s, 0.5));
    }
    for step in 0..=80 {
        let p = 0.20 + step as f64 * 0.01;
        candidates.push((
            OpeningModel::BottomCentre,
            p,
            0.01 + 0.99 * p,
            0.05 + 0.95 * p,
            1.0,
        ));
    }
    let (gw, gh) = (gx1 - gx0 + 1, gy1 - gy0 + 1);
    let n = gw * gh * 3;
    // Per grown-box pixel and channel: frame - before, prev - before.
    let mut d = vec![0f32; n];
    let mut q = vec![0f32; n];
    for y in gy0..=gy1 {
        for x in gx0..=gx1 {
            let (i, k) = (y * sw + x, ((y - gy0) * gw + (x - gx0)) * 3);
            let (f, b, p) = (px(frame, i), px(before, i), px(prev, i));
            for c in 0..3 {
                d[k + c] = (f[c] - b[c]) as f32;
                q[k + c] = (p[c] - b[c]) as f32;
            }
        }
    }
    // Per candidate: the scaled final window minus before (0 where it does not cover).
    let px0 = (x0 + x1) as f64 / 2.0;
    let warped: Vec<Vec<f32>> = candidates
        .iter()
        .map(|&(_, _, sx, sy, pivot_y)| {
            let py0 = y0 as f64 + (y1 - y0) as f64 * pivot_y;
            let mut m = vec![0f32; n];
            for y in gy0..=gy1 {
                for x in gx0..=gx1 {
                    let (u, v) = (
                        (px0 + (x as f64 - px0) / sx).round(),
                        (py0 + (y as f64 - py0) / sy).round(),
                    );
                    if u >= x0 as f64 && u <= x1 as f64 && v >= y0 as f64 && v <= y1 as f64 {
                        let (i, j) = (y * sw + x, v as usize * sw + u as usize);
                        let (w, b) = (px(fin, j), px(before, i));
                        let k = ((y - gy0) * gw + (x - gx0)) * 3;
                        for c in 0..3 {
                            m[k + c] = (w[c] - b[c]) as f32;
                        }
                    }
                }
            }
            m
        })
        .collect();
    let mut best = OpeningFit {
        model: OpeningModel::Centre,
        scale: 1.0,
        scale2: None,
        alpha: 1.0,
        ghost: 0.0,
        share: f64::INFINITY,
    };
    // The misses of one try, over the grown box only (nothing outside it can miss).
    let mut miss = vec![false; gw * gh];
    let mut try_combo = |i: usize, j: Option<usize>, best: &mut OpeningFit| {
        // Least squares for frame - before = sum of weights times (regressor), the regressors
        // being the scaled window(s) and the previous picture; weights kept in 0..1.
        let mut regs: Vec<&[f32]> = vec![&warped[i]];
        if let Some(j) = j {
            regs.push(&warped[j]);
        }
        regs.push(&q);
        let weights = least_squares_01(&regs, &d);
        let thr = t as f32;
        let w32: Vec<f32> = weights.iter().map(|w| *w as f32).collect();
        for y in gy0..=gy1 {
            for x in gx0..=gx1 {
                let l = (y - gy0) * gw + (x - gx0);
                let k = l * 3;
                let (mut off, mut drawn) = (false, false);
                for c in 0..3 {
                    let mut pred = 0f32;
                    for (r, w) in regs.iter().zip(&w32) {
                        pred += r[k + c] * w;
                    }
                    off |= (d[k + c] - pred).abs() > thr;
                    drawn |= pred.abs() > thr;
                }
                miss[l] = off && (foreign[y * sw + x] || drawn);
            }
        }
        // The same count as `erode` over the whole stage: a pixel counts when it and its 8
        // neighbours miss; pixels on the stage's edge never count.
        let mut kept = 0usize;
        for y in gy0.max(1)..=gy1.min(sh.saturating_sub(2)) {
            for x in gx0.max(1)..=gx1.min(sw.saturating_sub(2)) {
                let all = (0..3).all(|dy| {
                    (0..3).all(|dx| {
                        let (yy, xx) = (y + dy - 1, x + dx - 1);
                        yy >= gy0
                            && yy <= gy1
                            && xx >= gx0
                            && xx <= gx1
                            && miss[(yy - gy0) * gw + (xx - gx0)]
                    })
                });
                kept += all as usize;
            }
        }
        let share = kept as f64 / box_px;
        if share < best.share {
            *best = OpeningFit {
                model: candidates[i].0,
                scale: candidates[i].1,
                scale2: j.map(|j| candidates[j].1),
                alpha: weights[0],
                ghost: *weights.last().unwrap_or(&0.0),
                share,
            };
        }
        share
    };
    // Each candidate alone first.
    let mut best_bottom = (f64::INFINITY, 0usize);
    let models: Vec<OpeningModel> = candidates.iter().map(|c| c.0).collect();
    for (i, model) in models.into_iter().enumerate() {
        let share = try_combo(i, None, &mut best);
        if model == OpeningModel::BottomCentre && share < best_bottom.0 {
            best_bottom = (share, i);
        }
    }
    if best.share <= enough {
        return best;
    }
    // Then pairs: one camera picture can hold two steps of GNOME's animation (the camera sees
    // the top of the screen about a frame early), so a bottom-centre step may be mixed with
    // one up to 0.30 further on. Only pairs with a member within 0.03 of the best single
    // bottom-centre step are tried, to keep the search small.
    if best_bottom.0.is_finite() {
        let bi = best_bottom.1;
        let bottom: Vec<usize> = (0..candidates.len())
            .filter(|i| candidates[*i].0 == OpeningModel::BottomCentre)
            .collect();
        for &i in &bottom {
            for &j in &bottom {
                let (pi, pj) = (candidates[i].1, candidates[j].1);
                let near = |k: usize| (candidates[k].1 - candidates[bi].1).abs() <= 0.03 + 1e-9;
                if pj > pi + 1e-9 && pj - pi <= 0.30 + 1e-9 && (near(i) || near(j)) {
                    try_combo(i, Some(j), &mut best);
                }
            }
        }
    }
    best
}

/// How much of the window's box a frame leaves unexplained as the window appearing at its own
/// place: every pixel of the grown box `grown` is either not foreign, or lies between "before" and
/// "final" (each channel, or the BT.601 luma with `luma`, within `[min - t, max + t]` of the two).
/// That holds for a full-size window fading in, and for one whose parts are drawn while the rest
/// still shows the desktop behind it (VS Code's first frame: buttons drawn, body see-through). It
/// does not hold for a black or white blank, unless the final window is itself that dark or light
/// there. The misses are counted after a 3x3 erosion, out of the box's area, as in
/// [`opening_fit`].
#[allow(clippy::too_many_arguments)]
fn own_place_share(
    frame: &[u8],
    before: &[u8],
    fin: &[u8],
    foreign: &[bool],
    (sw, sh): (usize, usize),
    win: (usize, usize, usize, usize),
    grown: (usize, usize, usize, usize),
    t: u8,
    luma: bool,
) -> f64 {
    let (x0, y0, x1, y1) = win;
    let (gx0, gy0, gx1, gy1) = grown;
    let box_px = ((x1 - x0 + 1) * (y1 - y0 + 1)) as f64;
    let (gw, gh) = (gx1 - gx0 + 1, gy1 - gy0 + 1);
    let y = |p: &[u8]| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    let between = |v: f32, a: f32, b: f32| v >= a.min(b) - t as f32 && v <= a.max(b) + t as f32;
    let mut miss = vec![false; gw * gh];
    for yy in gy0..=gy1 {
        for xx in gx0..=gx1 {
            let i = yy * sw + xx;
            if !foreign[i] {
                continue;
            }
            let (f, b, w) = (
                &frame[i * 3..i * 3 + 3],
                &before[i * 3..i * 3 + 3],
                &fin[i * 3..i * 3 + 3],
            );
            let inside = if luma {
                between(y(f), y(b), y(w))
            } else {
                (0..3).all(|c| between(f[c] as f32, b[c] as f32, w[c] as f32))
            };
            miss[(yy - gy0) * gw + (xx - gx0)] = !inside;
        }
    }
    let mut kept = 0usize;
    for yy in gy0.max(1)..=gy1.min(sh.saturating_sub(2)) {
        for xx in gx0.max(1)..=gx1.min(sw.saturating_sub(2)) {
            let all = (0..3).all(|dy| {
                (0..3).all(|dx| {
                    let (a, b) = (yy + dy - 1, xx + dx - 1);
                    a >= gy0 && a <= gy1 && b >= gx0 && b <= gx1 && miss[(a - gy0) * gw + (b - gx0)]
                })
            });
            kept += all as usize;
        }
    }
    kept as f64 / box_px
}

/// Least squares for `target = sum w_k regs[k]` with every `w_k` kept in 0..=1: the free fit,
/// then each weight outside the range is fixed at its bound and the rest fitted again (at most
/// as many rounds as there are weights). A regressor that is all zero gets weight 0.
fn least_squares_01(regs: &[&[f32]], target: &[f32]) -> Vec<f64> {
    let m = regs.len();
    let mut fixed: Vec<Option<f64>> = vec![None; m];
    for (k, r) in regs.iter().enumerate() {
        if r.iter().all(|v| *v == 0.0) {
            fixed[k] = Some(0.0);
        }
    }
    let dot = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| *x as f64 * *y as f64)
            .sum::<f64>()
    };
    for _ in 0..=m {
        let free: Vec<usize> = (0..m).filter(|k| fixed[*k].is_none()).collect();
        // target minus the fixed part, projected on the free regressors.
        let mut a = vec![vec![0.0; free.len()]; free.len()];
        let mut rhs = vec![0.0; free.len()];
        for (r, &k) in free.iter().enumerate() {
            rhs[r] = dot(regs[k], target)
                - (0..m)
                    .filter_map(|l| fixed[l].map(|w| w * dot(regs[k], regs[l])))
                    .sum::<f64>();
            for (c, &l) in free.iter().enumerate() {
                a[r][c] = dot(regs[k], regs[l]);
            }
        }
        let sol = solve(a, rhs).unwrap_or_else(|| vec![0.0; free.len()]);
        let mut out = true;
        for (r, &k) in free.iter().enumerate() {
            if !(0.0..=1.0).contains(&sol[r]) {
                fixed[k] = Some(sol[r].clamp(0.0, 1.0));
                out = false;
            }
        }
        if out {
            let mut w: Vec<f64> = fixed.iter().map(|f| f.unwrap_or(0.0)).collect();
            for (r, &k) in free.iter().enumerate() {
                w[k] = sol[r];
            }
            return w;
        }
    }
    fixed.iter().map(|f| f.unwrap_or(0.0)).collect()
}

/// Gaussian elimination with partial pivoting; `None` when the system is singular.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let piv = (col..n).max_by(|i, j| a[*i][col].abs().total_cmp(&a[*j][col].abs()))?;
        if a[piv][col].abs() < 1e-9 * a[piv][col].abs().max(1.0) || a[piv][col] == 0.0 {
            return None;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        for r in col + 1..n {
            let f = a[r][col] / a[col][col];
            let pivot_row = a[col].clone();
            for (x, p) in a[r].iter_mut().zip(&pivot_row).skip(col) {
                *x -= f * p;
            }
            b[r] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        x[r] = (b[r] - (r + 1..n).map(|c| a[r][c] * x[c]).sum::<f64>()) / a[r][r];
    }
    Some(x)
}

/// Reads all frames and judges the clip. `launch_counter` is the overlay frame during which the
/// launch command started (from the overlay's `frames.tsv`); without it, the first screen frame
/// of the clip is taken as "before". With `proof_dir`, proof images and a per-frame table are
/// written there.
pub fn analyse(
    source: &mut dyn FrameSource,
    layout: &Layout,
    launch_counter: Option<u32>,
    clip_fps: Option<f64>,
    opts: &Options,
    proof_dir: Option<&Path>,
) -> Result<Verdict, String> {
    let mut v = Verdict {
        verdict: "cannot_judge".into(),
        reasons: Vec::new(),
        complete: false,
        kinds: Vec::new(),
        flash_counters: Vec::new(),
        opening_counters: Vec::new(),
        phone_frames: 0,
        clean_frames: 0,
        one_strip_frames: 0,
        implausible_frames: 0,
        late_frames: 0,
        torn_only_groups: 0,
        refit_frames: 0,
        shifted_frames: 0,
        max_drift_px: 0.0,
        torn_frames: 0,
        unreadable_frames: 0,
        screen_hz: 0,
        phone_frames_per_screen_frame: 0.0,
        clip_fps,
        counters_seen: None,
        launch_counter,
        before_counter: None,
        final_counter: None,
        missing_counters: Vec::new(),
        missing_count: 0,
        window_box: None,
        frames: Vec::new(),
        calibration: None,
        options: opts.clone(),
        proof: Vec::new(),
    };

    // 1. Calibration on the first frames (kept, then read like the rest).
    let mut head = Vec::new();
    while head.len() < opts.calibration_frames {
        match source.next_frame()? {
            Some(f) => head.push(f),
            None => break,
        }
    }
    if head.is_empty() {
        v.reasons.push("the clip has no frames".into());
        return Ok(v);
    }
    let cal = match calibrate(&head, layout) {
        Ok(c) => c,
        Err(e) => {
            v.reasons.push(e);
            v.phone_frames = head.len();
            return Ok(v);
        }
    };
    let cal_map = Homography(cal.screen_to_phone);
    let mut map = cal_map;
    let mut sampler = Rc::new(Sampler::new(layout, &map, opts.stage_width));
    let judged_px = sampler.judged_px();
    v.calibration = Some(cal);

    // 2 and 3. Track, read, group, warp.
    // Pictures are grouped by counter, not strictly in arrival order: a torn picture whose only
    // readable strip shows the next screen frame can arrive before the last pictures of the
    // current one. A counter's group is closed once its newest picture is GROUP_WINDOW pictures
    // old, smallest counter first.
    //
    // A single strip is checked only by its CRC-8, which passes about 1 in 256 misreads, and on
    // the real screen the two strips are rarely readable in the same picture (the panel and the
    // camera both scan top to bottom, so they are seen at different moments). So a group is kept
    // only with support: 2 or more pictures read its counter, or one read both strips, or a
    // neighbouring counter (one less or one more) was read too. A misread lands on a random
    // 24-bit counter and has none of these; it is dropped and counted as implausible.
    let mut groups: Vec<Group> = Vec::new();
    let mut open: std::collections::BTreeMap<u32, Vec<Pending>> = Default::default();
    let mut seen: std::collections::HashSet<u32> = Default::default();
    let close = |counter: u32,
                 pics: &[Pending],
                 seen: &std::collections::HashSet<u32>,
                 groups: &mut Vec<Group>|
     -> bool {
        let supported = pics.len() >= 2
            || pics.iter().any(|p| p.5 != KIND_ONE_STRIP)
            || seen.contains(&counter.wrapping_sub(1))
            || seen.contains(&(counter + 1));
        if !supported {
            return false;
        }
        // Clean pictures if there are any; torn ones only when this screen frame has no other.
        let clean: Vec<&Pending> = pics.iter().filter(|p| p.5 != KIND_TORN).collect();
        let use_pics: Vec<&Pending> = if clean.is_empty() {
            pics.iter().collect()
        } else {
            clean
        };
        // The middle picture of the group: the least likely to be exposed across a change.
        let main = use_pics[use_pics.len() / 2];
        let (_, img, b, w, s, _, _) = main;
        // The middle picture whose `strip` read this counter, if it is not `main`.
        let side = |strip: u8| {
            let read: Vec<&Pending> = pics.iter().filter(|p| p.6 & strip != 0).collect();
            let (i, img, b, w, s, _, _) = read.get(read.len() / 2)?;
            (*i != main.0).then(|| s.warp(img, *b, *w))
        };
        groups.push(Group {
            counter,
            first_phone_frame: use_pics[0].0,
            phone_frames: use_pics.len(),
            torn: use_pics.iter().all(|p| p.5 == KIND_TORN),
            stage: s.warp(img, *b, *w),
            top: side(READ_TOP),
            bottom: side(READ_BOTTOM),
        });
        true
    };
    let mut closed_up_to: Option<u32> = None;
    let mut hz_seen = 0u8;
    let mut index = 0usize;
    let mut head = head.into_iter();
    loop {
        let frame = match head.next() {
            Some(f) => f,
            None => match source.next_frame()? {
                Some(f) => f,
                None => break,
            },
        };
        let gray = frame.to_gray();
        if let Some((m, refit)) = track(&detect(&gray), layout, &map) {
            map = m;
            sampler = Rc::new(Sampler::new(layout, &map, opts.stage_width));
            if refit {
                v.refit_frames += 1;
            } else {
                v.shifted_frames += 1;
            }
            v.max_drift_px = v.max_drift_px.max(drift(&cal_map, &map, layout));
        }
        let (mut read, levels) = sampler.read(&gray);
        // A read of a group that is already closed came too late to be used.
        if let (FrameRead::Clean(code) | FrameRead::OneStrip(code, _), Some(c)) =
            (&read, closed_up_to)
        {
            if code.counter <= c {
                read = FrameRead::Unreadable(None, None);
                v.late_frames += 1;
            }
        }
        match read {
            FrameRead::Clean(code) | FrameRead::OneStrip(code, _) => {
                let (kind, strips) = match read {
                    FrameRead::OneStrip(_, 0) => (KIND_ONE_STRIP, READ_TOP),
                    FrameRead::OneStrip(..) => (KIND_ONE_STRIP, READ_BOTTOM),
                    _ => (KIND_TWO_STRIPS, READ_TOP | READ_BOTTOM),
                };
                if code.hz != 0 {
                    hz_seen = code.hz;
                }
                seen.insert(code.counter);
                let (b, w) = levels.unwrap_or((0.0, 255.0));
                open.entry(code.counter).or_default().push((
                    index,
                    frame,
                    b,
                    w,
                    Rc::clone(&sampler),
                    kind,
                    strips,
                ));
            }
            // Torn across two adjacent screen frames (the panel and the camera both scan top
            // to bottom): every pixel shows one of the two real frames, so the picture is kept
            // for both, as a fallback when a frame has no clean picture. Any other pair is a
            // misread and skipped.
            FrameRead::Torn(a, c) if a.counter.abs_diff(c.counter) == 1 => {
                v.torn_frames += 1;
                let late = closed_up_to.is_some_and(|x| a.counter.min(c.counter) <= x);
                if !late {
                    let (b, w) = levels.unwrap_or((0.0, 255.0));
                    // `a` is the top strip's read and `c` the bottom one's.
                    for (code, strips) in [(a, READ_TOP), (c, READ_BOTTOM)] {
                        seen.insert(code.counter);
                        open.entry(code.counter).or_default().push((
                            index,
                            frame.clone(),
                            b,
                            w,
                            Rc::clone(&sampler),
                            KIND_TORN,
                            strips,
                        ));
                    }
                }
            }
            FrameRead::Torn(..) => v.torn_frames += 1,
            FrameRead::Unreadable(..) => v.unreadable_frames += 1,
        }
        // Close groups whose newest picture is old enough, smallest counter first.
        while let Some(entry) = open.first_entry() {
            let newest = entry.get().last().map_or(0, |p| p.0);
            if newest + GROUP_WINDOW > index {
                break;
            }
            let (c, pics) = entry.remove_entry();
            let kept = close(c, &pics, &seen, &mut groups);
            count_group(&mut v, &pics, kept);
            // Only a kept group closes the counters below it: a dropped misread far ahead
            // must not make the real frames that follow look late.
            if kept {
                closed_up_to = Some(c);
            }
        }
        index += 1;
    }
    while let Some((c, pics)) = open.pop_first() {
        count_group(&mut v, &pics, close(c, &pics, &seen, &mut groups));
    }
    v.screen_hz = hz_seen;
    v.phone_frames = index;
    if groups.is_empty() {
        v.reasons
            .push("no phone frame showed a readable frame code".into());
        return Ok(v);
    }
    v.counters_seen = Some((groups[0].counter, groups[groups.len() - 1].counter));
    v.phone_frames_per_screen_frame = v.clean_frames as f64 / groups.len() as f64;
    if groups.windows(2).any(|w| w[1].counter <= w[0].counter) {
        v.reasons.push(
            "the frame counter went backwards; is the overlay restarted during the clip?".into(),
        );
        return Ok(v);
    }

    // 4. Before, final, window box.
    let (sw, sh) = (sampler.stage_w, sampler.stage_h);
    // "Before" is the last screen frame before the launch frame, not the launch frame itself. A
    // picture is filed under the counter of the one strip that read, and the camera sees the top
    // of the screen about one frame ahead of the bottom (on the filmed clips the top strip read
    // one more than the bottom in most two-strip pictures). So a picture filed under counter c
    // by its bottom strip can show frame c + 1 at the top. With "before" at the launch frame L,
    // such a picture showed frame L + 1, the first one a window can be in: in 3 of 10 filmed
    // clips (FLASH-TRUTH-SESSION-01, round 2) "before" already held the planted flash at 0,0,
    // so the flash did not count as new and the clip was called clean. Frame L - 1's pictures
    // show at most frame L, which is still the screen before the launch.
    let before_idx = match launch_counter {
        Some(l) => match groups.iter().rposition(|g| g.counter < l && !g.torn) {
            Some(i) => i,
            None => {
                v.reasons.push(format!(
                    "the clip starts too late: no screen frame before the launch frame was seen (first counter {}, launch {l})",
                    groups[0].counter
                ));
                return Ok(v);
            }
        },
        None => {
            v.reasons
                .push("no launch counter given: the first screen frame is used as before".into());
            0
        }
    };
    let final_idx = groups.iter().rposition(|g| !g.torn).unwrap_or(0);
    if final_idx <= before_idx {
        v.reasons
            .push("no screen frame after the launch was seen".into());
        return Ok(v);
    }
    let before = &groups[before_idx];
    let fin = &groups[final_idx];
    v.before_counter = Some(before.counter);
    v.final_counter = Some(fin.counter);
    // Shares of the stage count only the judged (unmasked) pixels.
    let stage_px = judged_px.max(1) as f64;
    let t = opts.threshold;
    // Settled: the last three screen frames agree.
    for k in 1..=2usize {
        if final_idx < before_idx + k {
            break;
        }
        let other = &groups[final_idx - k];
        let changed = erode(&diff_mask(&other.stage, &fin.stage, t, opts.luma), sw, sh)
            .iter()
            .filter(|b| **b)
            .count();
        if changed as f64 > opts.misplaced_share * stage_px {
            v.reasons.push(format!(
                "the window was still changing at the end of the clip ({changed} pixels differ between counters {} and {}); film longer",
                other.counter, fin.counter
            ));
            return Ok(v);
        }
    }
    let region = erode(&diff_mask(&before.stage, &fin.stage, t, opts.luma), sw, sh);
    let region_px = region.iter().filter(|b| **b).count();
    if (region_px as f64) < opts.misplaced_share * stage_px {
        v.verdict = "no_window".into();
        v.reasons.push(format!(
            "the settled frame differs from before in only {region_px} pixels: no window appeared"
        ));
        return Ok(v);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (sw, sh, 0, 0);
    for (i, _) in region.iter().enumerate().filter(|(_, b)| **b) {
        let (x, y) = (i % sw, i / sw);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    v.window_box = Some([
        x0 as f64 / sw as f64,
        y0 as f64 / sh as f64,
        (x1 + 1) as f64 / sw as f64,
        (y1 + 1) as f64 / sh as f64,
    ]);
    let m = (opts.margin * sw as f64).round() as usize;
    let (bx0, by0, bx1, by1) = (
        x0.saturating_sub(m),
        y0.saturating_sub(m),
        (x1 + m).min(sw - 1),
        (y1 + m).min(sh - 1),
    );
    let box_px = ((x1 - x0 + 1) * (y1 - y0 + 1)) as f64;
    let in_box = |i: usize| {
        let (x, y) = (i % sw, i / sw);
        x >= bx0 && x <= bx1 && y >= by0 && y <= by1
    };

    // The window itself, for the open animation's pivot: the largest connected part of the
    // settled change. The box above can also hold a dock that appeared at the screen's edge
    // (Chrome, round 3 of FLASH-TRUTH-MISSED-PLANTS-01).
    let win = largest_component(&region, sw, sh).unwrap_or((x0, y0, x1, y1));
    let mut last_p = 0.0_f64;
    let mut prev_flash = false;

    let mut flagged: Vec<(f64, usize, Vec<bool>)> = Vec::new();
    for (gi, g) in groups
        .iter()
        .enumerate()
        .take(final_idx)
        .skip(before_idx + 1)
    {
        let r = opts.shift_px;
        let foreign_of = |view: &[u8]| {
            let changed = diff_mask_near(view, &before.stage, t, opts.luma, sw, r);
            let off_final = diff_mask_near(view, &fin.stage, t, opts.luma, sw, r);
            let foreign: Vec<bool> = changed
                .iter()
                .zip(&off_final)
                .map(|(a, b)| *a && *b)
                .collect();
            erode(&foreign, sw, sh)
        };
        // Inside the window's box: the group's middle picture, as always. Outside it: each
        // half of the stage from a picture that read this frame at that end (`Group::half`).
        let main = foreign_of(&g.stage);
        let top = g.top.as_deref().map(foreign_of);
        let bottom = g.bottom.as_deref().map(foreign_of);
        let foreign: Vec<bool> = (0..main.len())
            .map(|i| {
                let side = if 2 * (i / sw) < sh { &top } else { &bottom };
                match side {
                    Some(m) if !in_box(i) => m[i],
                    _ => main[i],
                }
            })
            .collect();
        let (mut outside, mut inside) = (0usize, 0usize);
        for (i, f) in foreign.iter().enumerate() {
            if *f {
                if in_box(i) {
                    inside += 1;
                } else {
                    outside += 1;
                }
            }
        }
        let misplaced = outside as f64 / stage_px;
        let content = inside as f64 / box_px;
        let mut kinds = Vec::new();
        if misplaced > opts.misplaced_share {
            kinds.push("misplaced".to_string());
        }
        if content > opts.content_share {
            kinds.push("content".to_string());
        }
        let mut opening = None;
        let mut opening_model = None;
        let mut opening_ghost = None;
        if opts.allow_opening && kinds == ["content"] {
            // Fitted twice: on the group's middle picture, and on the stage put together from
            // pictures that read this frame at each end (the camera sees the top of the screen
            // about a frame early, so one picture can hold two steps of the animation).
            let fit_on = |frame: &[u8], prev: &[u8]| {
                opening_fit(
                    frame,
                    &before.stage,
                    &fin.stage,
                    prev,
                    &foreign,
                    (sw, sh),
                    win,
                    (bx0, by0, bx1, by1),
                    t,
                    opts.content_share,
                )
            };
            // The after-image may only come from a frame that was not a flash itself: otherwise
            // the second frame of a 2-frame black flash is "explained" by the first. The
            // composed view is tried only when the middle picture is not explained.
            let none = before.stage.clone();
            let prev_main: &[u8] = if prev_flash {
                &none
            } else {
                &groups[gi - 1].stage
            };
            let mut fit = fit_on(&g.stage, prev_main);
            if fit.share > opts.content_share {
                let prev_comp = if prev_flash {
                    none.clone()
                } else {
                    groups[gi - 1].composed(sw, sh)
                };
                let b = fit_on(&g.composed(sw, sh), &prev_comp);
                if b.share < fit.share {
                    fit = b;
                }
            }
            // GNOME's animation only grows: a frame whose progress is clearly below that of an
            // earlier animation frame is not explained by it.
            let grows = fit.model != OpeningModel::BottomCentre || fit.scale + 0.05 >= last_p;
            if fit.share <= opts.content_share && grows {
                if fit.model == OpeningModel::BottomCentre {
                    last_p = last_p.max(fit.scale2.unwrap_or(fit.scale));
                }
                opening = Some([fit.scale, fit.alpha]);
                opening_ghost = Some(fit.ghost);
                opening_model = Some(
                    match fit.model {
                        OpeningModel::Centre => "centre",
                        OpeningModel::BottomCentre => "bottom-centre",
                    }
                    .to_string(),
                );
                kinds = vec!["opening".to_string()];
                v.opening_counters.push(g.counter);
            } else if opts.own_place {
                // Not a scaled copy: the window at full size at its own place, fading in or with
                // parts not drawn yet. Tried on the middle picture, then on the composed one.
                let own = |frame: &[u8]| {
                    own_place_share(
                        frame,
                        &before.stage,
                        &fin.stage,
                        &foreign,
                        (sw, sh),
                        win,
                        (bx0, by0, bx1, by1),
                        t,
                        opts.luma,
                    )
                };
                let mut share = own(&g.stage);
                if share > opts.content_share {
                    share = share.min(own(&g.composed(sw, sh)));
                }
                if share <= opts.content_share {
                    opening = Some([1.0, 1.0 - share]);
                    opening_ghost = Some(0.0);
                    opening_model = Some("own-place".to_string());
                    kinds = vec!["opening".to_string()];
                    v.opening_counters.push(g.counter);
                }
            }
        }
        prev_flash = kinds.iter().any(|k| k != "opening");
        if prev_flash {
            v.flash_counters.push(g.counter);
            for k in &kinds {
                if !v.kinds.contains(k) {
                    v.kinds.push(k.clone());
                }
            }
            flagged.push((misplaced.max(content), gi, foreign));
        }
        v.frames.push(ScreenFrame {
            counter: g.counter,
            phone_frames: (g.first_phone_frame, g.phone_frames),
            misplaced,
            content,
            kinds,
            opening,
            opening_model,
            opening_ghost,
        });
    }

    // 5. Missing screen frames in the judged range: those no clean picture saw. A frame seen
    // only in torn pictures counts as missing too, since part of it was hidden by its
    // neighbour; such frames were still judged, and can still show a flash.
    let seen: std::collections::HashSet<u32> = groups
        .iter()
        .filter(|g| !g.torn)
        .map(|g| g.counter)
        .collect();
    let missing: Vec<u32> = (before.counter..=fin.counter)
        .filter(|c| !seen.contains(c))
        .collect();
    let torn_seen = groups
        .iter()
        .filter(|g| g.torn && g.counter > before.counter && g.counter < fin.counter)
        .count();
    v.missing_count = missing.len();
    v.missing_counters = missing.into_iter().take(50).collect();
    if !v.opening_counters.is_empty() {
        v.reasons.push(format!(
            "{} screen frames looked like the open animation at the final place (not counted)",
            v.opening_counters.len()
        ));
    }
    if v.flash_counters.is_empty() {
        v.verdict = "clean".into();
        v.complete = v.missing_count == 0;
        if !v.complete {
            v.reasons.push(format!(
                "{} screen frames in the judged range were not seen cleanly ({torn_seen} of them only in torn pictures); a flash could hide there",
                v.missing_count
            ));
        }
    } else {
        v.verdict = "flash".into();
        v.reasons.push(format!(
            "{} screen frames flashed ({})",
            v.flash_counters.len(),
            v.kinds.join(", ")
        ));
    }
    if v.phone_frames_per_screen_frame < 1.5 {
        v.reasons.push(format!(
            "only {:.2} clean phone frames per screen frame: under 2, a one-frame flash can be missed",
            v.phone_frames_per_screen_frame
        ));
    }

    if let Some(dir) = proof_dir {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let save = |name: &str, data: &[u8], proof: &mut Vec<String>| -> Result<(), String> {
            RgbImage {
                w: sw,
                h: sh,
                data: data.to_vec(),
            }
            .write_png(&dir.join(name))
            .map_err(|e| format!("{name}: {e}"))?;
            proof.push(name.to_string());
            Ok(())
        };
        save(
            &format!("before-{}.png", before.counter),
            &before.stage,
            &mut v.proof,
        )?;
        save(
            &format!("final-{}.png", fin.counter),
            &fin.stage,
            &mut v.proof,
        )?;
        flagged.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, gi, foreign) in flagged.iter().take(6) {
            let g = &groups[*gi];
            // The view as judged: the middle picture inside the window's box, and outside it
            // the top and bottom halves from their own pictures (`Group::half`).
            let mut judged = g.stage.clone();
            for i in (0..sw * sh).filter(|i| !in_box(*i)) {
                let src = g.half(i / sw, sh);
                judged[i * 3..i * 3 + 3].copy_from_slice(&src[i * 3..i * 3 + 3]);
            }
            save(&format!("flash-{}.png", g.counter), &judged, &mut v.proof)?;
            // The same frame with foreign pixels painted: red outside the window's box, yellow inside.
            let mut marked = judged;
            for (i, f) in foreign.iter().enumerate() {
                if *f {
                    let c = if in_box(i) {
                        [255, 214, 0]
                    } else {
                        [230, 20, 20]
                    };
                    marked[i * 3..i * 3 + 3].copy_from_slice(&c);
                }
            }
            save(
                &format!("flash-{}-marked.png", g.counter),
                &marked,
                &mut v.proof,
            )?;
        }
        let mut tsv =
            String::from("counter\tfirst_phone_frame\tphone_frames\tmisplaced\tcontent\tkinds\n");
        for f in &v.frames {
            tsv.push_str(&format!(
                "{}\t{}\t{}\t{:.5}\t{:.5}\t{}\n",
                f.counter,
                f.phone_frames.0,
                f.phone_frames.1,
                f.misplaced,
                f.content,
                f.kinds.join(",")
            ));
        }
        std::fs::write(dir.join("screen-frames.tsv"), tsv).map_err(|e| e.to_string())?;
        v.proof.push("screen-frames.tsv".into());
        let json = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("verdict.json"), json).map_err(|e| e.to_string())?;
    }
    Ok(v)
}

/// Analyses every run of a session folder that has a clip: the launch counter comes from the
/// overlay's `frames.tsv` in `overlay_dir`, the screen size from its `overlay.json`. Proof goes to
/// `<session>/<run_id>/analysis/`, and one line per run to `<session>/verdicts.jsonl`.
pub fn analyse_session(
    session: &Path,
    overlay_dir: &Path,
    opts: &Options,
) -> Result<std::collections::HashMap<String, Verdict>, String> {
    use super::layout::OverlayInfo;
    use super::session::read_runs;
    use super::video::FfmpegFrames;
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let info: OverlayInfo = serde_json::from_str(&read(&overlay_dir.join("overlay.json"))?)
        .map_err(|e| format!("overlay.json: {e}"))?;
    if info.layout_version != super::layout::LAYOUT_VERSION {
        return Err(format!(
            "overlay.json has layout version {}, this analysis reads version {}: film again with this overlay",
            info.layout_version,
            super::layout::LAYOUT_VERSION
        ));
    }
    let frames_tsv = read(&overlay_dir.join("frames.tsv"))?;
    let layout = Layout::new(info.width, info.height);
    let runs = read_runs(&session.join("runs.jsonl"))?;
    let mut out = std::collections::HashMap::new();
    let mut lines = String::new();
    for r in &runs {
        let Some(clip) = &r.phone.clip else { continue };
        let launch = counter_at(&frames_tsv, r.launch_unix_ms);
        let mut src = FfmpegFrames::open(&session.join(clip))?;
        let fps = src.info().fps;
        let proof = session.join(&r.run_id).join("analysis");
        // A rerun must not leave the proof pictures of an older run beside the new ones: remove
        // the .png files this analysis writes (before-, final-, flash-*.png) first.
        if let Ok(entries) = std::fs::read_dir(&proof) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let ours = ["before-", "final-", "flash-"]
                    .iter()
                    .any(|p| name.starts_with(p));
                if ours && name.ends_with(".png") {
                    std::fs::remove_file(e.path()).map_err(|e| e.to_string())?;
                }
            }
        }
        let v = analyse(&mut src, &layout, launch, fps, opts, Some(&proof))?;
        eprintln!("{}: {} {}", r.run_id, v.verdict, v.reasons.join("; "));
        // `analyse` writes verdict.json only when it got as far as judging frames; write it here
        // for every clip, so the early verdicts (cannot_judge, no_window) can be looked into too
        // and a rerun never leaves an older verdict.json behind.
        std::fs::create_dir_all(&proof).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
        std::fs::write(proof.join("verdict.json"), json).map_err(|e| e.to_string())?;
        lines.push_str(
            &serde_json::to_string(&serde_json::json!({
                "run_id": r.run_id, "app": r.app, "verdict": v.verdict, "complete": v.complete,
                "kinds": v.kinds, "flash_counters": v.flash_counters, "reasons": v.reasons,
                "residual_px": v.calibration.as_ref().map(|c| c.residual_px),
                "phone_frames": v.phone_frames, "clean_frames": v.clean_frames,
                "one_strip_frames": v.one_strip_frames,
                "implausible_frames": v.implausible_frames, "late_frames": v.late_frames,
                "torn_only_groups": v.torn_only_groups,
                "refit_frames": v.refit_frames, "shifted_frames": v.shifted_frames,
                "max_drift_px": v.max_drift_px,
                "torn_frames": v.torn_frames, "unreadable_frames": v.unreadable_frames,
                "phone_frames_per_screen_frame": v.phone_frames_per_screen_frame,
                "missing_count": v.missing_count,
                "opening_counters": v.opening_counters,
            }))
            .map_err(|e| e.to_string())?,
        );
        lines.push('\n');
        out.insert(r.run_id.clone(), v);
    }
    std::fs::write(session.join("verdicts.jsonl"), lines).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The counter of the overlay frame that was on screen at `unix_ms`: the last line of the
/// overlay's `frames.tsv` at or before that time.
pub fn counter_at(frames_tsv: &str, unix_ms: u64) -> Option<u32> {
    let mut best = None;
    for line in frames_tsv.lines().filter(|l| !l.starts_with('#')) {
        let mut cols = line.split('\t');
        let (Some(c), Some(t)) = (cols.next(), cols.next()) else {
            continue;
        };
        let (Ok(c), Ok(t)) = (c.parse::<u32>(), t.parse::<u64>()) else {
            continue;
        };
        if t <= unix_ms {
            best = Some(c);
        } else {
            break;
        }
    }
    best
}

/// The overlay's refresh rate from `frames.tsv`: 1000 / the median gap between frames, in Hz.
pub fn hz_from_log(frames_tsv: &str) -> Option<f64> {
    let times: Vec<u64> = frames_tsv
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').nth(1)?.parse().ok())
        .collect();
    let mut gaps: Vec<u64> = times
        .windows(2)
        .map(|w| w[1].saturating_sub(w[0]))
        .filter(|g| *g > 0)
        .collect();
    if gaps.is_empty() {
        return None;
    }
    gaps.sort_unstable();
    Some(1000.0 / gaps[gaps.len() / 2] as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 20 by 20 grey picture with a white square at (x, y), 8 pixels on a side.
    fn square_at(x: usize, y: usize) -> Vec<u8> {
        let mut px = vec![100u8; 20 * 20 * 3];
        for yy in y..y + 8 {
            for xx in x..x + 8 {
                px[(yy * 20 + xx) * 3..(yy * 20 + xx) * 3 + 3].fill(250);
            }
        }
        px
    }

    #[test]
    fn a_one_pixel_shift_is_forgiven_but_a_moved_window_is_not() {
        let fin = square_at(6, 6);
        // The same square one pixel lower and one to the right: with r 0 its two edges differ
        // (the band that flagged counters 1417, 1419 and 1429 of a real clip); with r 1 nothing does.
        let shaken = square_at(7, 7);
        assert!(diff_mask_near(&shaken, &fin, 40, true, 20, 0)
            .iter()
            .any(|b| *b));
        assert!(!diff_mask_near(&shaken, &fin, 40, true, 20, 1)
            .iter()
            .any(|b| *b));
        // Moved by 6 pixels: most of it still differs with r 1.
        let moved = square_at(12, 12);
        let n = diff_mask_near(&moved, &fin, 40, true, 20, 1)
            .iter()
            .filter(|b| **b)
            .count();
        assert!(n >= 30, "{n} pixels differ");
    }

    #[test]
    fn a_colour_only_change_differs_per_channel_but_not_in_brightness() {
        // Moire on a screen shifts colour: red up 60, blue down so brightness stays put.
        let a = vec![120u8, 120, 120];
        let b = vec![180u8, 120, 0];
        assert_eq!(diff_mask(&a, &b, 40, false), vec![true]);
        // Luma: 0.299*180 + 0.587*120 + 0.114*0 = 124.3 versus 120: under 40.
        assert_eq!(diff_mask(&a, &b, 40, true), vec![false]);
    }

    #[test]
    fn a_covered_strip_leaves_the_other_to_read_the_frame() {
        // Screen pixels straight into a same-size "photo": the identity map.
        let layout = Layout::new(960, 540);
        let code = FrameCode {
            counter: 1234,
            hz: 60,
        };
        let mut img = super::super::render::render(&layout, code);
        let id = Homography([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let sampler = Sampler::new(&layout, &id, 240);
        assert_eq!(sampler.read(&img.to_gray()).0, FrameRead::Clean(code));
        // A window or a banner over the middle of the top strip: its cells read mid-grey
        // (blended), which used to throw the whole picture away.
        let s = layout.strip_top;
        img.fill_rect(
            (s.x + s.w / 3.0) as i64,
            0,
            (s.w / 3.0) as i64,
            (s.y + s.h) as i64,
            [0x90, 0x90, 0x90],
        );
        // Read from strip 1, the bottom one.
        assert_eq!(sampler.read(&img.to_gray()).0, FrameRead::OneStrip(code, 1));
    }

    #[test]
    fn counter_at_takes_the_frame_on_screen() {
        let log = "# counter\tunix_ms\tmono_us\n# size 1920x1080 from counter 0\n0\t1000\t0\n1\t1016\t0\n2\t1033\t0\n";
        assert_eq!(counter_at(log, 999), None);
        assert_eq!(counter_at(log, 1000), Some(0));
        assert_eq!(counter_at(log, 1032), Some(1));
        assert_eq!(counter_at(log, 5000), Some(2));
        assert_eq!(hz_from_log(log).map(|h| h.round()), Some(59.0));
    }

    #[test]
    fn erosion_drops_thin_lines_and_keeps_blocks() {
        let (w, h) = (8, 8);
        let mut m = vec![false; w * h];
        for x in 0..w {
            m[3 * w + x] = true; // a one-pixel line
        }
        assert!(erode(&m, w, h).iter().all(|b| !b));
        let mut block = vec![false; w * h];
        for y in 2..6 {
            for x in 2..6 {
                block[y * w + x] = true;
            }
        }
        assert_eq!(erode(&block, w, h).iter().filter(|b| **b).count(), 4);
    }
}
