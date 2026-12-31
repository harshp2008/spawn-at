//! Synthetic phone clips: what a phone on a tripod would film while the overlay runs and a window
//! opens, with or without a flash. They stand in for the phone until the tripod is set up, and they
//! are the analysis's test cases: each clip knows its own truth.
//!
//! A clip is built from screen frames (the overlay of [`render`] plus a window) seen through a
//! perspective map onto the phone's picture, with sensor noise. The phone takes `phone_per_screen`
//! pictures per screen frame; options add pictures exposed across two screen frames (`blend`) and
//! pictures whose top half shows one screen frame and bottom half the next (`tear_every`).

use super::code::FrameCode;
use super::homography::Homography;
use super::image::RgbImage;
use super::layout::{Layout, Rect};
use super::render::render;

/// How the window under test behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// It appears at its final place with its final content.
    Clean,
    /// For `flash_frames` screen frames it is drawn at another place (the top-left of the stage),
    /// then at its final place.
    Misplaced,
    /// For `flash_frames` screen frames its final rectangle is black, then it has its content.
    BlackBlank,
    /// For `flash_frames` screen frames its final rectangle is white.
    WhiteBlank,
    /// No window ever appears.
    NoWindow,
    /// For `flash_frames` screen frames it grows from 85% about its centre and fades in over the
    /// background, as a desktop open animation does; this is not a flash.
    Opening,
    /// GNOME Shell 50.1's map animation (`windowManager.js`, `_mapWindow`): for `flash_frames`
    /// screen frames the window grows from its bottom centre, width `0.01 + 0.99 p` and height
    /// `0.05 + 0.95 p`, and fades in by `p`, where `p` is Clutter's ease-out-expo of the time
    /// over 150 ms. Each frame keeps 30% of the previous one, as a slow panel does. Not a flash.
    GnomeOpening,
    /// For `flash_frames` screen frames the window is drawn at its final top-left corner but at
    /// 60% of its final width and height (revealed before the resize), then at its final size.
    /// A flash inside the final box: `content`.
    WrongSize,
    /// For `flash_frames` screen frames the window is at its final place and full size, faded in
    /// over the background by `k / (flash_frames + 1)` at its k-th frame. Not a flash: Harsh's
    /// rule of 2026-12-31 counts it as the window opening.
    FadeInPlace,
    /// For `flash_frames` screen frames only the window's title bar is drawn at its final place;
    /// the rest of its box still shows the background, as VS Code's first frame did on film
    /// (buttons drawn, body see-through). Not a flash under the same rule.
    PartlyDrawn,
}

/// GNOME Shell's open animation at screen frame `k` (1 for the first frame shown) at `hz`:
/// the progress `p` (Clutter's `EASE_OUT_EXPO` over 150 ms) and the rectangle of the window
/// scaled about the bottom centre of `w`.
pub fn gnome_opening(w: Rect, k: usize, hz: f64) -> (f64, Rect) {
    let t = (k as f64 * 1000.0 / hz / 150.0).min(1.0);
    let p = if t >= 1.0 {
        1.0
    } else {
        1.0 - 2f64.powf(-10.0 * t)
    };
    let (sx, sy) = (0.01 + 0.99 * p, 0.05 + 0.95 * p);
    (
        p,
        Rect {
            x: w.x + w.w * (1.0 - sx) / 2.0,
            y: w.y + w.h * (1.0 - sy),
            w: w.w * sx,
            h: w.h * sy,
        },
    )
}

/// Everything about one synthetic clip.
#[derive(Debug, Clone)]
pub struct SynthSpec {
    /// Screen size (the overlay layout).
    pub screen: (u32, u32),
    /// Refresh rate written into the frame code.
    pub hz: u8,
    /// Phone pictures per screen frame (240 fps on 60 Hz is 4).
    pub phone_per_screen: usize,
    /// Phone picture size.
    pub phone: (usize, usize),
    /// Counter of the first screen frame.
    pub first_counter: u32,
    /// Screen frames before the launch.
    pub before_frames: usize,
    /// Screen frames from the launch until the window first shows.
    pub appear_after: usize,
    /// Screen frames from the first show to the end of the clip.
    pub shown_frames: usize,
    /// The window's final rectangle, in screen pixels.
    pub window: Rect,
    /// What the window does.
    pub scenario: Scenario,
    /// How many screen frames the flash lasts.
    pub flash_frames: usize,
    /// Insert one blended picture at every screen-frame change.
    pub blend: bool,
    /// Every n-th picture is torn (top half one frame, bottom half the next).
    pub tear_every: Option<usize>,
    /// Uniform noise amplitude per channel.
    pub noise: u8,
    /// Seed of the noise.
    pub seed: u64,
    /// How far the camera's picture slides over the clip, in phone pixels (x, y), evenly from
    /// the first picture to the last: a tripod that drifts. The first real clip drifted about
    /// (17, 4) in 3.8 s.
    pub drift: (f64, f64),
    /// Where [`Scenario::Misplaced`] draws the window while it flashes; `None`: the final size,
    /// 20 px right of and 10 px below the screen's top-left corner.
    pub flash_rect: Option<Rect>,
    /// `(n, share)`: the last `n` pictures of every screen frame see the top `share` of the
    /// screen already showing the next frame, with the top frame-code strip caught mid-change
    /// (an even mix of the two frames, so it does not decode). Such a picture reads only from
    /// the bottom strip and is filed under the current frame. This is what the Galaxy A55 saw
    /// on the old laptop's panel (FLASH-TRUTH-SESSION-01, round 2): 2 of about 4 pictures per
    /// screen frame read "bottom strip c, top strip unreadable" while the planted window at the
    /// top left was already lit for frame c + 1.
    pub lead_top: Option<(usize, f64)>,
}

impl SynthSpec {
    /// A 960x540 screen at 60 Hz filmed at 4 pictures per screen frame by a 1280x720 phone, a
    /// 400x260 window in the middle of the stage, noise 6, clean.
    pub fn small(scenario: Scenario) -> SynthSpec {
        SynthSpec {
            screen: (960, 540),
            hz: 60,
            phone_per_screen: 4,
            phone: (1280, 720),
            first_counter: 5_000,
            before_frames: 4,
            appear_after: 2,
            shown_frames: 7,
            window: Rect {
                x: 280.0,
                y: 140.0,
                w: 400.0,
                h: 260.0,
            },
            scenario,
            flash_frames: 1,
            blend: false,
            tear_every: None,
            noise: 6,
            seed: 7,
            drift: (0.0, 0.0),
            flash_rect: None,
            lead_top: None,
        }
    }
}

/// A clip and its truth.
#[derive(Debug, Clone)]
pub struct SynthClip {
    /// Phone pictures in order.
    pub frames: Vec<RgbImage>,
    /// Frame counter of the screen frame during which the launch happened.
    pub launch_counter: u32,
    /// Counters of the screen frames that show a flash.
    pub flash_counters: Vec<u32>,
    /// The map from screen pixels to phone pixels used.
    pub screen_to_phone: Homography,
}

/// The window's normal look: a dark header bar, a light body and a green block of content.
pub fn draw_window(img: &mut RgbImage, r: Rect) {
    let (x, y, w, h) = (r.x as i64, r.y as i64, r.w as i64, r.h as i64);
    img.fill_rect(x, y, w, h, [0xEC, 0xEE, 0xF0]);
    img.fill_rect(x, y, w, (h / 10).max(4), [0x2B, 0x30, 0x36]);
    img.fill_rect(x + w / 8, y + h / 4, w / 3, h / 2, [0x04, 0x78, 0x57]);
}

/// A tilted, slightly keystoned view: the screen fills about 80% of the phone picture.
pub fn tripod_view(screen: (u32, u32), phone: (usize, usize)) -> Homography {
    let (sw, sh) = (screen.0 as f64, screen.1 as f64);
    let (pw, ph) = (phone.0 as f64, phone.1 as f64);
    Homography::fit(
        &[(0.0, 0.0), (sw, 0.0), (sw, sh), (0.0, sh)],
        &[
            (0.11 * pw, 0.12 * ph),
            (0.90 * pw, 0.09 * ph),
            (0.92 * pw, 0.90 * ph),
            (0.09 * pw, 0.88 * ph),
        ],
    )
    .expect("the tripod view's corners are not degenerate")
}

struct Noise(u64);

impl Noise {
    fn next(&mut self) -> u64 {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// The phone: where it looks, its picture size and its sensor noise.
struct Camera {
    phone_to_screen: Homography,
    size: (usize, usize),
    noise: u8,
    rng: Noise,
}

/// How one picture mixes screen frames.
enum Exposure<'a> {
    /// One screen frame.
    Single,
    /// Exposed across a change: this share of `next` is in every pixel.
    Blend(&'a RgbImage, f32),
    /// Rolling shutter across a change: screen rows below `cut` come from `next`.
    Torn(&'a RgbImage, f64),
    /// The panel ahead of the camera at the top: screen rows above `cut` come from `next`, and
    /// inside `strip` (the top frame-code strip) the two frames are mixed evenly.
    Lead(&'a RgbImage, f64, Rect),
}

impl Camera {
    /// What the phone sees of one screen picture.
    fn photograph(&mut self, first: &RgbImage, exposure: Exposure) -> RgbImage {
        let (pw, ph) = self.size;
        let mut out = RgbImage::filled(pw, ph, [0, 0, 0]);
        for py in 0..ph {
            for px in 0..pw {
                // Layout coordinates put a pixel's left edge at its index; `sample` puts its
                // centre there, hence the half pixel.
                let (ex, ey) = self.phone_to_screen.apply((px as f64, py as f64));
                let (sx, sy) = (ex - 0.5, ey - 0.5);
                let room = [(38 + py * 24 / ph) as f32, 34.0, 30.0];
                let mut rgb = match first.sample(sx, sy) {
                    None => room,
                    Some(a) => match exposure {
                        Exposure::Torn(b, cut) if sy >= cut => b.sample(sx, sy).unwrap_or(a),
                        Exposure::Lead(b, _, strip) if strip.contains(ex, ey) => {
                            let bb = b.sample(sx, sy).unwrap_or(a);
                            [0, 1, 2].map(|c| (a[c] + bb[c]) / 2.0)
                        }
                        Exposure::Lead(b, cut, _) if sy < cut => b.sample(sx, sy).unwrap_or(a),
                        Exposure::Blend(b, mix) => {
                            let bb = b.sample(sx, sy).unwrap_or(a);
                            [0, 1, 2].map(|c| a[c] * (1.0 - mix) + bb[c] * mix)
                        }
                        _ => a,
                    },
                };
                if self.noise > 0 {
                    let span = 2 * self.noise as u64 + 1;
                    for v in rgb.iter_mut() {
                        *v += (self.rng.next() % span) as f32 - self.noise as f32;
                    }
                }
                out.set(px, py, rgb.map(|v| v.round().clamp(0.0, 255.0) as u8));
            }
        }
        out
    }
}

/// Builds the clip.
pub fn synth_clip(spec: &SynthSpec) -> SynthClip {
    let layout = Layout::new(spec.screen.0, spec.screen.1);
    let view = tripod_view(spec.screen, spec.phone);
    let inverse = view.inverse().expect("the tripod view is invertible");
    let total = spec.before_frames + spec.appear_after + spec.shown_frames;
    let launch_index = spec.before_frames;
    let first_show = launch_index + spec.appear_after;
    let mut flash_counters = Vec::new();
    let screens: Vec<RgbImage> = (0..total)
        .map(|i| {
            let counter = spec.first_counter + i as u32;
            let mut img = render(
                &layout,
                FrameCode {
                    counter,
                    hz: spec.hz,
                },
            );
            if spec.scenario == Scenario::NoWindow || i < first_show {
                return img;
            }
            let flashing = i < first_show + spec.flash_frames;
            let w = spec.window;
            match spec.scenario {
                Scenario::Misplaced if flashing => {
                    flash_counters.push(counter);
                    let other = spec.flash_rect.unwrap_or(Rect {
                        x: layout.stage.x + 20.0,
                        y: layout.stage.y + 10.0,
                        ..w
                    });
                    draw_window(&mut img, other);
                }
                Scenario::BlackBlank if flashing => {
                    flash_counters.push(counter);
                    img.fill_rect(w.x as i64, w.y as i64, w.w as i64, w.h as i64, [0, 0, 0]);
                }
                Scenario::Opening if flashing => {
                    let p = (i - first_show + 1) as f64 / (spec.flash_frames + 1) as f64;
                    let s = 0.85 + 0.15 * p;
                    let grown = Rect {
                        x: w.x + w.w * (1.0 - s) / 2.0,
                        y: w.y + w.h * (1.0 - s) / 2.0,
                        w: w.w * s,
                        h: w.h * s,
                    };
                    let mut full = img.clone();
                    draw_window(&mut full, grown);
                    for (o, n) in img.data.iter_mut().zip(&full.data) {
                        *o = (*o as f64 * (1.0 - p) + *n as f64 * p).round() as u8;
                    }
                }
                Scenario::GnomeOpening if flashing => {
                    // The picture of frame k over the bare screen `base`, faded in by p.
                    let base = img.clone();
                    let shown = |k: usize| {
                        let mut out = base.clone();
                        if k == 0 {
                            return out;
                        }
                        let (p, r) = gnome_opening(w, k, spec.hz as f64);
                        let mut full = base.clone();
                        draw_window(&mut full, r);
                        for (o, n) in out.data.iter_mut().zip(&full.data) {
                            *o = (*o as f64 * (1.0 - p) + *n as f64 * p).round() as u8;
                        }
                        out
                    };
                    let k = i - first_show + 1;
                    let (now, prev) = (shown(k), shown(k - 1));
                    for ((o, n), q) in img.data.iter_mut().zip(&now.data).zip(&prev.data) {
                        *o = (*n as f64 * 0.7 + *q as f64 * 0.3).round() as u8;
                    }
                }
                Scenario::WrongSize if flashing => {
                    flash_counters.push(counter);
                    draw_window(
                        &mut img,
                        Rect {
                            w: w.w * 0.6,
                            h: w.h * 0.6,
                            ..w
                        },
                    );
                }
                Scenario::FadeInPlace if flashing => {
                    let p = (i - first_show + 1) as f64 / (spec.flash_frames + 1) as f64;
                    let mut full = img.clone();
                    draw_window(&mut full, w);
                    for (o, n) in img.data.iter_mut().zip(&full.data) {
                        *o = (*o as f64 * (1.0 - p) + *n as f64 * p).round() as u8;
                    }
                }
                Scenario::PartlyDrawn if flashing => {
                    // Parts at different stages: the green block fully drawn, the title bar
                    // not yet (background), the rest of the box half see-through (50% mix).
                    let mut full = img.clone();
                    draw_window(&mut full, w);
                    let (x, y, ww, h) = (w.x as i64, w.y as i64, w.w as i64, w.h as i64);
                    let bar = (h / 10).max(4);
                    let block = (x + ww / 8, y + h / 4, ww / 3, h / 2);
                    let iw = img.w as i64;
                    for py in y.max(0)..(y + h).min(img.h as i64) {
                        for px in x.max(0)..(x + ww).min(iw) {
                            let k = ((py * iw + px) * 3) as usize;
                            let in_block = px >= block.0
                                && px < block.0 + block.2
                                && py >= block.1
                                && py < block.1 + block.3;
                            for c in 0..3 {
                                img.data[k + c] = if in_block {
                                    full.data[k + c]
                                } else if py < y + bar {
                                    img.data[k + c]
                                } else {
                                    ((img.data[k + c] as u16 + full.data[k + c] as u16) / 2) as u8
                                };
                            }
                        }
                    }
                }
                Scenario::WhiteBlank if flashing => {
                    flash_counters.push(counter);
                    img.fill_rect(
                        w.x as i64,
                        w.y as i64,
                        w.w as i64,
                        w.h as i64,
                        [255, 255, 255],
                    );
                }
                _ => draw_window(&mut img, w),
            }
            img
        })
        .collect();
    let mut camera = Camera {
        phone_to_screen: inverse,
        size: spec.phone,
        noise: spec.noise,
        rng: Noise(spec.seed.max(1)),
    };
    let mut frames = Vec::new();
    let mut shot = 0usize;
    let shots = (screens.len() * spec.phone_per_screen).max(2) - 1;
    for (i, screen) in screens.iter().enumerate() {
        for k in 0..spec.phone_per_screen {
            if spec.drift != (0.0, 0.0) {
                // This picture's view: the tripod view slid by its share of the drift.
                let f = shot as f64 / shots as f64;
                let (dx, dy) = (spec.drift.0 * f, spec.drift.1 * f);
                let h = view.0;
                let slid = Homography([
                    h[0] + dx * h[6],
                    h[1] + dx * h[7],
                    h[2] + dx * h[8],
                    h[3] + dy * h[6],
                    h[4] + dy * h[7],
                    h[5] + dy * h[8],
                    h[6],
                    h[7],
                    h[8],
                ]);
                camera.phone_to_screen = slid.inverse().expect("a slid view is invertible");
            }
            shot += 1;
            let last_of_frame = k + 1 == spec.phone_per_screen;
            let exposure = match screens.get(i + 1) {
                Some(next)
                    if spec
                        .lead_top
                        .is_some_and(|(n, _)| k + n >= spec.phone_per_screen) =>
                {
                    let share = spec.lead_top.map_or(0.0, |l| l.1);
                    Exposure::Lead(next, spec.screen.1 as f64 * share, layout.strip_top)
                }
                Some(next) if spec.tear_every.is_some_and(|n| shot.is_multiple_of(n)) => {
                    Exposure::Torn(next, spec.screen.1 as f64 / 2.0)
                }
                Some(next) if spec.blend && last_of_frame => Exposure::Blend(next, 0.5),
                _ => Exposure::Single,
            };
            frames.push(camera.photograph(screen, exposure));
        }
    }
    SynthClip {
        frames,
        launch_counter: spec.first_counter + launch_index as u32,
        flash_counters,
        screen_to_phone: view,
    }
}
