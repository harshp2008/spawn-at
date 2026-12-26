//! The truth-rig analysis against synthetic phone clips whose truth is known (`truth::synth`):
//! a 960x540 overlay filmed through a tilted, keystoned tripod view by a 640x360 "phone" with
//! noise of +-6 levels, 3 pictures per screen frame unless a test says otherwise.

use spawn_at_verify::truth::analyse::{analyse, calibrate, Options, Verdict};
use spawn_at_verify::truth::layout::Layout;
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
fn calibration_finds_all_four_markers_and_the_true_map() {
    let s = spec(Scenario::Clean);
    let clip = synth_clip(&s);
    let layout = Layout::new(960, 540);
    let cal = calibrate(&clip.frames[..2], &layout).unwrap();
    assert_eq!(cal.markers, vec![0, 1, 2, 3]);
    assert!(cal.residual_px < 1.5, "residual {}", cal.residual_px);
    // The fitted map agrees with the one that made the clip within 1.5 phone pixels everywhere.
    let h = spawn_at_verify::truth::homography::Homography(cal.screen_to_phone);
    for p in [
        (0.0, 0.0),
        (960.0, 0.0),
        (480.0, 270.0),
        (960.0, 540.0),
        (100.0, 500.0),
    ] {
        let (a, b) = (h.apply(p), clip.screen_to_phone.apply(p));
        assert!(
            (a.0 - b.0).abs() < 1.5 && (a.1 - b.1).abs() < 1.5,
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
    assert!(
        v.reasons[0].contains("starts after the launch"),
        "{:?}",
        v.reasons
    );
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
