//! The truth-rig analysis against synthetic phone clips whose truth is known (`truth::synth`):
//! a 960x540 overlay filmed through a tilted, keystoned tripod view by a 640x360 "phone" with
//! noise of +-6 levels, 3 pictures per screen frame unless a test says otherwise.

use spawn_at_verify::truth::analyse::{analyse, calibrate, Options, Verdict};
use spawn_at_verify::truth::layout::{Layout, Rect};
use spawn_at_verify::truth::synth::{synth_clip, Scenario, SynthClip, SynthSpec};
use spawn_at_verify::truth::video::MemoryFrames;

fn spec(scenario: Scenario) -> SynthSpec {
    SynthSpec {
        phone: (640, 360),
        phone_per_screen: 3,
        ..SynthSpec::small(scenario)
    }
}

fn run(spec: &SynthSpec) -> (SynthClip, Verdict) {
    let clip = synth_clip(spec);
    let layout = Layout::new(spec.screen.0, spec.screen.1);
    let mut src = MemoryFrames::new(clip.frames.clone());
    let v = analyse(
        &mut src,
        &layout,
        Some(clip.launch_counter),
        None,
        &Options::default(),
        None,
    )
    .unwrap();
    (clip, v)
}

#[test]
fn calibration_finds_the_three_markers_and_the_true_map() {
    let s = spec(Scenario::Clean);
    let clip = synth_clip(&s);
    let layout = Layout::new(960, 540);
    let cal = calibrate(&clip.frames[..2], &layout).unwrap();
    // Layout version 2 draws no marker at the top left.
    assert_eq!(cal.markers, vec![1, 2, 3]);
    assert!(cal.residual_px < 1.5, "residual {}", cal.residual_px);
    // The fitted map agrees with the one that made the clip within 1.5 phone pixels, except at
    // the top-left corner, which has no marker and is extrapolated from the other three: there
    // within 3 (measured 1.7 at this 640x360 size). Every judged frame uses the same tracked
    // map as "before", so a small fixed offset there moves both alike.
    let h = spawn_at_verify::truth::homography::Homography(cal.screen_to_phone);
    for (p, tol) in [
        ((0.0, 0.0), 3.0),
        ((960.0, 0.0), 1.5),
        ((480.0, 270.0), 1.5),
        ((960.0, 540.0), 1.5),
        ((100.0, 500.0), 1.5),
    ] {
        let (a, b) = (h.apply(p), clip.screen_to_phone.apply(p));
        assert!(
            (a.0 - b.0).abs() < tol && (a.1 - b.1).abs() < tol,
            "{p:?}: {a:?} vs {b:?}"
        );
    }
}

#[test]
fn clean_window_is_clean_and_complete() {
    let (_, v) = run(&spec(Scenario::Clean));
    assert_eq!(v.verdict, "clean", "{v:#?}");
    assert!(v.complete, "{:?}", v.missing_counters);
    assert_eq!(v.screen_hz, 60);
    assert_eq!(v.torn_frames + v.unreadable_frames, 0);
    assert!((v.phone_frames_per_screen_frame - 3.0).abs() < 1e-9);
    // The window box is the synthetic window (x 280..680 of 960, stage y 140-110..400-110 of 320).
    let b = v.window_box.unwrap();
    assert!(
        (b[0] - 280.0 / 960.0).abs() < 0.01 && (b[2] - 680.0 / 960.0).abs() < 0.01,
        "{b:?}"
    );
}

#[test]
fn one_frame_at_the_wrong_place_is_a_misplaced_flash() {
    let (clip, v) = run(&spec(Scenario::Misplaced));
    assert_eq!(v.verdict, "flash", "{v:#?}");
    // The wrong place overlaps the final box, so part of it also counts as other content.
    assert!(v.kinds.contains(&"misplaced".to_string()), "{:?}", v.kinds);
    assert_eq!(v.flash_counters, clip.flash_counters);
}

#[test]
fn a_flash_at_the_top_left_corner_is_found() {
    // A small window shown for one frame at 0,0, wholly inside the top band where layout
    // version 1 drew a marker and judged nothing (0..110 at 960x540): this was invisible.
    for (w, h) in [(100.0, 80.0), (300.0, 200.0)] {
        let (clip, v) = run(&SynthSpec {
            flash_rect: Some(Rect {
                x: 0.0,
                y: 0.0,
                w,
                h,
            }),
            ..spec(Scenario::Misplaced)
        });
        assert_eq!(v.verdict, "flash", "{w}x{h}: {v:#?}");
        assert_eq!(v.kinds, vec!["misplaced"], "{w}x{h}");
        assert_eq!(v.flash_counters, clip.flash_counters, "{w}x{h}");
    }
}

/// The filmed miss, rebuilt: the planted window shows at 0,0 in the frame right after the
/// launch frame, and the last 2 of 4 pictures of every screen frame see the top half of the
/// screen a frame early with the top strip unreadable (as the Galaxy A55 saw the old laptop's
/// panel). Those pictures are filed under the launch frame by the bottom strip.
fn filmed_lead(scenario: Scenario) -> SynthSpec {
    SynthSpec {
        phone_per_screen: 4,
        appear_after: 1,
        lead_top: Some((2, 0.5)),
        flash_rect: Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 150.0,
        }),
        ..spec(scenario)
    }
}

fn run_luma(spec: &SynthSpec) -> (SynthClip, Verdict) {
    let clip = synth_clip(spec);
    let mut src = MemoryFrames::new(clip.frames.clone());
    let opts = Options {
        luma: true,
        shift_px: 1,
        ..Options::default()
    };
    let v = analyse(
        &mut src,
        &Layout::new(spec.screen.0, spec.screen.1),
        Some(clip.launch_counter),
        None,
        &opts,
        None,
    )
    .unwrap();
    (clip, v)
}

#[test]
fn a_top_left_flash_is_found_when_the_camera_sees_the_top_a_frame_early() {
    // Before the fix, "before" was the launch frame, whose middle picture is one of the early
    // ones and already holds the planted window. The planted window then did not count as new,
    // the window's box stretched from 0,0 to the final window, and the clip was called clean
    // (3 of 10 filmed clips) or, by luck, a `content` flash (3 more).
    for (name, opts_luma) in [("per channel", false), ("luma, shift 1", true)] {
        let s = filmed_lead(Scenario::Misplaced);
        let (clip, v) = if opts_luma { run_luma(&s) } else { run(&s) };
        assert_eq!(v.verdict, "flash", "{name}: {v:#?}");
        assert_eq!(v.kinds, vec!["misplaced"], "{name}: {v:#?}");
        // The launch frame's late pictures already show the planted frame at the top; judging
        // each half on a picture that read the frame at that end files the flash under the
        // planted frame itself, not one early.
        assert_eq!(v.flash_counters, clip.flash_counters, "{name}");
        assert!(
            v.before_counter.unwrap() < clip.launch_counter,
            "{name}: before {:?}, launch {}",
            v.before_counter,
            clip.launch_counter
        );
        // The box is the final window (x 280..680 of 960), not stretched to the plant.
        let b = v.window_box.unwrap();
        assert!((b[0] - 280.0 / 960.0).abs() < 0.01, "{name}: {b:?}");
    }
}

#[test]
fn a_clean_window_stays_clean_when_the_camera_sees_the_top_a_frame_early() {
    for opts_luma in [false, true] {
        let s = filmed_lead(Scenario::Clean);
        let (_, v) = if opts_luma { run_luma(&s) } else { run(&s) };
        assert_eq!(v.verdict, "clean", "luma {opts_luma}: {v:#?}");
    }
}

#[test]
fn a_drifting_camera_is_followed() {
    // The first real clip drifted about 17 phone pixels sideways in 3.8 s. With one map for the
    // whole clip the strips stopped reading and the window's edges looked like foreign pixels.
    let base = SynthSpec {
        drift: (17.0, 4.0),
        ..spec(Scenario::Clean)
    };
    let (_, v) = run(&base);
    assert_eq!(v.verdict, "clean", "{v:#?}");
    assert!(v.complete, "{:?}", v.missing_counters);
    assert!(v.refit_frames > 0);
    assert!(
        (v.max_drift_px - (17.0f64.powi(2) + 16.0).sqrt()).abs() < 2.0,
        "drift {}",
        v.max_drift_px
    );
    let (clip, v) = run(&SynthSpec {
        scenario: Scenario::Misplaced,
        ..base
    });
    assert_eq!(v.verdict, "flash", "{v:#?}");
    assert_eq!(v.flash_counters, clip.flash_counters);
}

#[test]
fn black_and_white_blank_frames_are_content_flashes() {
    for scenario in [Scenario::BlackBlank, Scenario::WhiteBlank] {
        let (clip, v) = run(&SynthSpec {
            flash_frames: 2,
            ..spec(scenario)
        });
        assert_eq!(v.verdict, "flash", "{scenario:?}: {v:#?}");
        assert_eq!(v.kinds, vec!["content"], "{scenario:?}");
        assert_eq!(v.flash_counters, clip.flash_counters, "{scenario:?}");
    }
}

#[test]
fn no_window_is_reported_as_such() {
    let (_, v) = run(&spec(Scenario::NoWindow));
    assert_eq!(v.verdict, "no_window", "{v:#?}");
}

#[test]
fn blended_and_torn_pictures_are_skipped_not_misread() {
    // A blended picture at every screen-frame change and every 5th picture torn: the clean
    // window must stay clean, and the flash must still be found.
    let base = SynthSpec {
        blend: true,
        tear_every: Some(5),
        phone_per_screen: 4,
        ..spec(Scenario::Clean)
    };
    let (_, v) = run(&base);
    assert_eq!(v.verdict, "clean", "{v:#?}");
    assert!(
        v.torn_frames > 0 && v.unreadable_frames > 0,
        "torn {} unreadable {}",
        v.torn_frames,
        v.unreadable_frames
    );
    let (clip, v) = run(&SynthSpec {
        scenario: Scenario::Misplaced,
        ..base
    });
    assert_eq!(v.verdict, "flash", "{v:#?}");
    assert_eq!(v.flash_counters, clip.flash_counters);
}

#[test]
fn a_screen_frame_no_picture_saw_makes_clean_incomplete() {
    // One picture per screen frame with every 4th torn: some screen frames are never seen cleanly.
    let (_, v) = run(&SynthSpec {
        phone_per_screen: 1,
        tear_every: Some(4),
        ..spec(Scenario::Clean)
    });
    assert_eq!(v.verdict, "clean", "{v:#?}");
    assert!(!v.complete);
    assert!(v.missing_count > 0);
    assert!(
        v.reasons.iter().any(|r| r.contains("under 2")),
        "{:?}",
        v.reasons
    );
}

#[test]
fn a_clip_that_starts_after_the_launch_cannot_be_judged() {
    let s = spec(Scenario::Clean);
    let clip = synth_clip(&s);
    let mut src = MemoryFrames::new(clip.frames.clone());
    let v = analyse(
        &mut src,
        &Layout::new(960, 540),
        Some(s.first_counter - 10),
        None,
        &Options::default(),
        None,
    )
    .unwrap();
    assert_eq!(v.verdict, "cannot_judge");
    assert!(v.reasons[0].contains("starts too late"), "{:?}", v.reasons);
}

#[test]
fn proof_files_are_written_for_a_flash() {
    let s = spec(Scenario::Misplaced);
    let clip = synth_clip(&s);
    let dir = std::env::temp_dir().join(format!("truth-proof-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut src = MemoryFrames::new(clip.frames.clone());
    let v = analyse(
        &mut src,
        &Layout::new(960, 540),
        Some(clip.launch_counter),
        None,
        &Options::default(),
        Some(&dir),
    )
    .unwrap();
    let c = clip.flash_counters[0];
    for name in [
        format!("flash-{c}.png"),
        format!("flash-{c}-marked.png"),
        "verdict.json".into(),
        "screen-frames.tsv".into(),
    ] {
        assert!(
            dir.join(&name).is_file(),
            "{name} missing; proof {:?}",
            v.proof
        );
    }
    let back: Verdict =
        serde_json::from_str(&std::fs::read_to_string(dir.join("verdict.json")).unwrap()).unwrap();
    assert_eq!(back.flash_counters, v.flash_counters);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_open_animation_at_the_final_place_is_not_a_flash() {
    // 5 screen frames of growing from 85% and fading in (1/6 to 5/6), then the settled window.
    // The 1/6 and 5/6 frames differ from the background or the final window by about 24 levels,
    // under the threshold of 40, so only the middle 3 are flagged at all.
    let s = SynthSpec {
        flash_frames: 5,
        shown_frames: 9,
        ..spec(Scenario::Opening)
    };
    let (clip, v) = run(&s);
    assert_eq!(v.verdict, "clean", "{v:#?}");
    assert_eq!(v.opening_counters.len(), 3, "{v:#?}");
    assert!(clip.flash_counters.is_empty());
    let opening = v.opening_counters.clone();
    // With the exception switched off, the same frames are content flashes.
    let mut src = MemoryFrames::new(clip.frames.clone());
    let off = Options {
        allow_opening: false,
        ..Options::default()
    };
    let v = analyse(
        &mut src,
        &Layout::new(960, 540),
        Some(clip.launch_counter),
        None,
        &off,
        None,
    )
    .unwrap();
    assert_eq!(v.verdict, "flash", "{v:#?}");
    assert_eq!(v.kinds, vec!["content"]);
    assert_eq!(v.flash_counters, opening);
}

/// GNOME Shell 50.1's own open animation (`Scenario::GnomeOpening`): 9 screen frames (150 ms at
/// 60 Hz) of the window growing from its bottom centre and fading in, each keeping 30% of the
/// frame before. Chrome showed this in every filmed run (FLASH-TRUTH-MISSED-PLANTS-01); the
/// centre-only model called it a `content` flash.
#[test]
fn gnome_open_animation_from_the_bottom_centre_is_not_a_flash() {
    let s = SynthSpec {
        flash_frames: 9,
        shown_frames: 14,
        ..spec(Scenario::GnomeOpening)
    };
    let (clip, v) = run(&s);
    assert!(clip.flash_counters.is_empty());
    assert_eq!(v.verdict, "clean", "{v:#?}");
    assert!(!v.opening_counters.is_empty(), "{v:#?}");
    assert!(v
        .frames
        .iter()
        .filter(|f| f.kinds == ["opening"])
        .any(|f| f.opening_model.as_deref() == Some("bottom-centre")));
    // The same frames are content flashes when the exception is off: they really differ.
    let mut src = MemoryFrames::new(clip.frames.clone());
    let off = Options {
        allow_opening: false,
        ..Options::default()
    };
    let v = analyse(
        &mut src,
        &Layout::new(960, 540),
        Some(clip.launch_counter),
        None,
        &off,
        None,
    )
    .unwrap();
    assert_eq!(v.verdict, "flash", "{v:#?}");
}

/// A window revealed at its final corner but before its resize (60% of the final width and
/// height) for 2 frames is a real flash inside the box. The animation models must not explain
/// it: it is not a scaled copy about the centre or the bottom centre.
#[test]
fn a_window_shown_at_the_wrong_size_is_still_a_flash() {
    let (clip, v) = run(&SynthSpec {
        flash_frames: 2,
        ..spec(Scenario::WrongSize)
    });
    assert_eq!(v.verdict, "flash", "{v:#?}");
    assert_eq!(v.kinds, vec!["content"], "{v:#?}");
    assert_eq!(v.flash_counters, clip.flash_counters);
    assert!(v.opening_counters.is_empty(), "{v:#?}");
}

/// What Harsh saw by eye on 31 Dec at about 06:03: a window at the bottom right for a frame,
/// then at the centre. Wherever it first shows outside the final box, it is `misplaced`, for 1
/// and 2 frames, with the opening exception on.
#[test]
fn a_window_shown_at_the_bottom_right_then_the_centre_is_a_flash() {
    for n in [1, 2] {
        let (clip, v) = run(&SynthSpec {
            flash_frames: n,
            flash_rect: Some(Rect {
                x: 700.0,
                y: 400.0,
                w: 200.0,
                h: 120.0,
            }),
            ..spec(Scenario::Misplaced)
        });
        assert_eq!(v.verdict, "flash", "{n}: {v:#?}");
        assert_eq!(v.kinds, vec!["misplaced"], "{n}");
        assert_eq!(v.flash_counters, clip.flash_counters, "{n}");
    }
}

/// Judges `clip` with `opts` instead of the defaults.
fn run_with(clip: &SynthClip, spec: &SynthSpec, opts: &Options) -> Verdict {
    let mut src = MemoryFrames::new(clip.frames.clone());
    analyse(
        &mut src,
        &Layout::new(spec.screen.0, spec.screen.1),
        Some(clip.launch_counter),
        None,
        opts,
        None,
    )
    .unwrap()
}

/// Harsh's rule of 2026-12-31: a full-size window fading in at its own final place is the window
/// opening, not a flash. 1, 2 and 3 frames of fade (1/2; 1/3, 2/3; 1/4 to 3/4) must give clean
/// with each fade frame labelled `own-place`; with `own_place` off, the same clip is a `content`
/// flash, so the frames really differ from both "before" and "final".
#[test]
fn a_full_size_window_fading_in_at_its_place_is_an_opening() {
    for n in [1, 2, 3] {
        let s = SynthSpec {
            flash_frames: n,
            ..spec(Scenario::FadeInPlace)
        };
        let (clip, v) = run(&s);
        assert!(clip.flash_counters.is_empty());
        assert_eq!(v.verdict, "clean", "{n}: {v:#?}");
        assert!(!v.opening_counters.is_empty(), "{n}: {v:#?}");
        assert!(v
            .frames
            .iter()
            .filter(|f| f.kinds == ["opening"])
            .all(|f| matches!(f.opening_model.as_deref(), Some("own-place" | "centre"))));
        let off = Options {
            own_place: false,
            ..Options::default()
        };
        let v = run_with(&clip, &s, &off);
        // The centre model (scale 1.00) can still explain a fade at full size; when it does not,
        // the frame must be a content flash.
        if v.verdict == "flash" {
            assert_eq!(v.kinds, vec!["content"], "{n}");
        }
    }
}

/// VS Code's first frame on film (FLASH-TRUTH-MISSED-PLANTS-01, 5 frames): the window at its place
/// with only its top bar drawn and the body still showing the desktop. Under Harsh's rule it is an
/// opening (`own-place`); with the rule off it is the `content` flash the earlier build reported.
#[test]
fn a_window_partly_drawn_at_its_place_is_an_opening() {
    for n in [1, 2] {
        let s = SynthSpec {
            flash_frames: n,
            ..spec(Scenario::PartlyDrawn)
        };
        let (clip, v) = run(&s);
        assert_eq!(v.verdict, "clean", "{n}: {v:#?}");
        assert!(v
            .frames
            .iter()
            .any(|f| f.opening_model.as_deref() == Some("own-place")));
        let off = Options {
            own_place: false,
            ..Options::default()
        };
        let v = run_with(&clip, &s, &off);
        assert_eq!(v.verdict, "flash", "{n}: {v:#?}");
        assert_eq!(v.kinds, vec!["content"], "{n}");
    }
}

/// The own-place rule must not swallow real blanks: a black or a white rectangle at the final
/// place, 1 and 2 frames, stays a `content` flash at the planted frames with the rule on (the
/// default). Black is darker than both the grey stage and the light window; white is lighter
/// than the stage, the dark title bar and the green block, so neither lies between them.
#[test]
fn black_and_white_blanks_stay_flashes_with_the_own_place_rule() {
    for scenario in [Scenario::BlackBlank, Scenario::WhiteBlank] {
        for n in [1, 2] {
            let (clip, v) = run(&SynthSpec {
                flash_frames: n,
                ..spec(scenario)
            });
            assert_eq!(v.verdict, "flash", "{scenario:?} {n}: {v:#?}");
            assert_eq!(v.kinds, vec!["content"], "{scenario:?} {n}");
            assert_eq!(v.flash_counters, clip.flash_counters, "{scenario:?} {n}");
        }
    }
}
