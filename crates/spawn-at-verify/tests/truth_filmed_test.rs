//! The analysis on real phone pictures: 100-picture excerpts (about 0.5 s, 1280x720, re-encoded
//! with H.264 at CRF 24, about 135 KB each) of four clips the Galaxy A55 filmed of the old
//! laptop's screen on 2026-12-31 (FLASH-TRUTH-SESSION-01, round 2). Three are the planted 1-frame
//! flashes at 0,0 that the analysis then missed or got wrong; the fourth is a clean plant.
//! Ignored by default because it needs the `ffmpeg` and `ffprobe` programs; run with
//! `--ignored`. How the misses happened: `docs/evidence/flash-truth-missed-plants-01/`.

use std::path::PathBuf;

use spawn_at_verify::truth::analyse::{analyse, Options};
use spawn_at_verify::truth::layout::Layout;
use spawn_at_verify::truth::video::FfmpegFrames;

struct Case {
    /// File in `tests/fixtures/truth/`.
    file: &'static str,
    /// The overlay frame during which the plant file was written (from its `frames.tsv`).
    launch: u32,
    /// The overlay frame that drew the planted window at 0,0 (`plant` 1 in `frames.tsv`), or
    /// `None` for a clean plant (the window drawn at its final place only).
    planted: Option<u32>,
}

const CASES: [Case; 4] = [
    // Called clean before the fix: "before" (counter 25949) already showed the plant.
    Case {
        file: "plant-topleft-a-004.mp4",
        launch: 25949,
        planted: Some(25950),
    },
    // Called clean on the full clip before the fix (a `content` flash on this excerpt with the
    // per-channel comparison, with the window's box stretched to 0,0).
    Case {
        file: "plant-topleft-b-003.mp4",
        launch: 21001,
        planted: Some(21002),
    },
    // Called clean before the fix, the plant's frame taken for the open animation.
    Case {
        file: "plant-topleft-b-004.mp4",
        launch: 29479,
        planted: Some(29480),
    },
    Case {
        file: "plant-clean-003.mp4",
        launch: 18564,
        planted: None,
    },
];

#[test]
#[ignore = "needs ffmpeg and ffprobe"]
fn the_filmed_planted_flashes_are_all_found_and_the_clean_plant_stays_clean() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/truth");
    // The settings the filmed sessions are judged with (`--luma --shift-px 1`).
    let opts = Options {
        luma: true,
        shift_px: 1,
        ..Options::default()
    };
    let layout = Layout::new(1920, 1080);
    for case in &CASES {
        let mut src = FfmpegFrames::open(&dir.join(case.file)).unwrap();
        let fps = src.info().fps;
        let v = analyse(&mut src, &layout, Some(case.launch), fps, &opts, None).unwrap();
        let name = case.file;
        // "Before" is never the launch frame (see the comment on `before_idx` in `analyse`).
        assert!(v.before_counter.unwrap() < case.launch, "{name}: {v:#?}");
        // The box is the final window at 760,390 400x300 of 1920x1080 (x 0.396..0.604), not
        // stretched to the plant at 0,0 as it was when "before" held the plant.
        let b = v.window_box.unwrap();
        assert!(
            (b[0] - 0.396).abs() < 0.01 && (b[1] - 0.361).abs() < 0.01,
            "{name}: {b:?}"
        );
        match case.planted {
            Some(p) => {
                assert_eq!(v.verdict, "flash", "{name}: {v:#?}");
                assert_eq!(v.kinds, vec!["misplaced"], "{name}");
                // The planted frame, and at most the next: the camera still sees the plant
                // fading out in that frame's pictures.
                assert_eq!(v.flash_counters.first(), Some(&p), "{name}");
                assert!(
                    v.flash_counters.iter().all(|c| *c == p || *c == p + 1),
                    "{name}: {:?}",
                    v.flash_counters
                );
            }
            None => assert_eq!(v.verdict, "clean", "{name}: {v:#?}"),
        }
    }
}
