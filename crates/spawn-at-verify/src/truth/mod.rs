//! The flash truth rig: a phone films the screen in slow motion while `spawn-at` opens a window,
//! and this module says from the film whether the window flashed.
//!
//! - [`layout`], [`render`], [`markers`] and [`code`]: the overlay the test screen shows behind
//!   the window under test: corner markers to find and straighten the screen, and frame-code
//!   strips that number every overlay frame and carry its refresh rate.
//! - [`session`]: the runner. For each run it asks the phone to record, launches the command and
//!   collects the clip.
//! - [`analyse`] (with [`homography`] and [`video`]): from a clip to a verdict with proof frames.
//! - [`synth`]: synthetic phone clips with a known truth, the stand-in for the phone.
//!
//! Design and owner steps: `docs/DESIGN_FLASH_TRUTH_RIG.md`.

pub mod analyse;
pub mod code;
pub mod grade;
pub mod homography;
pub mod image;
pub mod layout;
pub mod markers;
pub mod render;
pub mod session;
pub mod synth;
pub mod video;

// The 10x16 bitmap font of the fixture window, reused for the overlay's text line.
#[path = "../bin/fixture/font.rs"]
mod font;
