//! The truth rig from clip file to grade, with synthetic clips encoded to H.264 by `ffmpeg`
//! standing in for the phone. Ignored by default because it needs the `ffmpeg` and `ffprobe`
//! programs (with libx264); run with `--ignored`.
//!
//! The session: 2 apps x 3 runs. "calc" flashes (misplaced) in run 2, "edit" shows a black blank
//! frame in run 3, the rest are clean. The stand-in flash watch says: calc run 1 clean, run 2 flash,
//! run 3 flash (a false positive); edit runs 1 and 2 clean, run 3 clean (a miss).

use std::path::PathBuf;

use spawn_at_verify::truth::analyse::{analyse, analyse_session, Options};
use spawn_at_verify::truth::grade::{grade, pair_up, read_watch_records, AppGrade};
use spawn_at_verify::truth::layout::{Layout, OverlayInfo, LAYOUT_VERSION};
use spawn_at_verify::truth::session::{PhoneOutcome, RunRecord};
use spawn_at_verify::truth::synth::{synth_clip, Scenario, SynthSpec};
use spawn_at_verify::truth::video::{probe, write_mp4, FfmpegFrames};

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tempdir(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("truth-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

fn spec(scenario: Scenario, first_counter: u32) -> SynthSpec {
    SynthSpec {
        phone: (640, 360),
        phone_per_screen: 4,
        first_counter,
        ..SynthSpec::small(scenario)
    }
}

#[test]
#[ignore = "needs ffmpeg and ffprobe with libx264"]
fn an_encoded_clip_is_read_back_and_judged() {
    let d = tempdir("one");
    let s = spec(Scenario::Misplaced, 77);
    let clip = synth_clip(&s);
    let path = d.0.join("phone.mp4");
    write_mp4(&path, &clip.frames, 240).unwrap();
    let info = probe(&path).unwrap();
    assert_eq!((info.width, info.height), (640, 360));
    assert_eq!(info.fps, Some(240.0));
    let mut src = FfmpegFrames::open(&path).unwrap();
    let v = analyse(
        &mut src,
        &Layout::new(960, 540),
        Some(clip.launch_counter),
        info.fps,
        &Options::default(),
        None,
    )
    .unwrap();
    assert_eq!(v.phone_frames, clip.frames.len());
    assert_eq!(v.verdict, "flash", "{v:#?}");
    assert_eq!(v.flash_counters, clip.flash_counters);
}

#[test]
#[ignore = "needs ffmpeg and ffprobe with libx264"]
fn a_session_is_analysed_and_the_watch_graded() {
    let d = tempdir("session");
    let session = d.0.join("session");
    let overlay = d.0.join("overlay");
    std::fs::create_dir_all(&overlay).unwrap();
    let info = OverlayInfo {
        layout_version: LAYOUT_VERSION,
        width: 960,
        height: 540,
        hz: 60,
    };
    std::fs::write(
        overlay.join("overlay.json"),
        serde_json::to_string(&info).unwrap(),
    )
    .unwrap();

    // One overlay log for the whole session: counter c shown at 1_000_000 + c * 16 ms.
    let t = |c: u32| 1_000_000u64 + c as u64 * 16;
    let plan = [
        ("calc", 1, Scenario::Clean),
        ("edit", 1, Scenario::Clean),
        ("calc", 2, Scenario::Misplaced),
        ("edit", 2, Scenario::Clean),
        ("calc", 3, Scenario::Clean),
        ("edit", 3, Scenario::BlackBlank),
    ];
    let mut runs = Vec::new();
    let mut frames_tsv = String::from("# counter\tunix_ms\tmono_us\n");
    let mut records = String::new();
    let watch = ["clean", "clean", "flash", "clean", "flash", "clean"];
    for (i, (app, rep, scenario)) in plan.iter().enumerate() {
        let first = 1_000 + i as u32 * 100;
        let s = spec(*scenario, first);
        let clip = synth_clip(&s);
        let run_id = format!("{app}-{rep:03}-{}", t(first));
        std::fs::create_dir_all(session.join(&run_id)).unwrap();
        write_mp4(&session.join(&run_id).join("phone.mp4"), &clip.frames, 240).unwrap();
        for c in first..first + 100 {
            frames_tsv.push_str(&format!("{c}\t{}\t0\n", t(c)));
        }
        // The launch happened 5 ms into the launch frame.
        let launch_ms = t(clip.launch_counter) + 5;
        records.push_str(&format!(
            "{{\"key\":\"fw-{i}\",\"unix_ms\":{},\"app\":\"x\",\"verdict\":\"{}\"}}\n",
            launch_ms + 300,
            watch[i]
        ));
        runs.push(RunRecord {
            run_id: run_id.clone(),
            app: app.to_string(),
            rep: *rep,
            launch: vec!["true".into()],
            launch_unix_ms: launch_ms,
            launch_ms: 40,
            exit_code: Some(0),
            launch_error: None,
            phone: PhoneOutcome {
                ok: true,
                clip: Some(format!("{run_id}/phone.mp4")),
                recording_unix_ms: Some(launch_ms - 800),
                error: None,
                ..PhoneOutcome::default()
            },
        });
    }
    std::fs::write(overlay.join("frames.tsv"), frames_tsv).unwrap();
    let jsonl: String = runs
        .iter()
        .map(|r| serde_json::to_string(r).unwrap() + "\n")
        .collect();
    std::fs::write(session.join("runs.jsonl"), jsonl).unwrap();

    let truth = analyse_session(&session, &overlay, &Options::default()).unwrap();
    let verdicts: Vec<&str> = runs
        .iter()
        .map(|r| truth[&r.run_id].verdict.as_str())
        .collect();
    assert_eq!(
        verdicts,
        ["clean", "clean", "flash", "clean", "clean", "flash"]
    );
    assert!(session.join("verdicts.jsonl").is_file());
    assert!(session
        .join(&runs[2].run_id)
        .join("analysis")
        .join("verdict.json")
        .is_file());

    let pairs = pair_up(&runs, &truth, &read_watch_records(&records), 10_000);
    let g = grade(&pairs);
    assert_eq!(
        g[0],
        AppGrade {
            app: "calc".into(),
            runs: 3,
            true_flash: 1,
            false_positive: 1,
            true_clean: 1,
            ..Default::default()
        }
    );
    assert_eq!(
        g[1],
        AppGrade {
            app: "edit".into(),
            runs: 3,
            miss: 1,
            true_clean: 2,
            ..Default::default()
        }
    );
}
