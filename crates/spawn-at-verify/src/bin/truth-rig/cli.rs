//! The commands of `truth-rig` (unix only; `truth-rig.rs` is the entry point). See
//! `docs/DESIGN_FLASH_TRUTH_RIG.md`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use spawn_at_verify::truth::analyse::{analyse, analyse_session, Options, Verdict};
use spawn_at_verify::truth::grade::{grade, labels, markdown, pair_up, read_watch_records};
use spawn_at_verify::truth::layout::{Layout, OverlayInfo, LAYOUT_VERSION};
use spawn_at_verify::truth::session::{app_probe, read_runs, run_plan, Adb, Plan};
use spawn_at_verify::truth::synth::{synth_clip, Scenario, SynthSpec};
use spawn_at_verify::truth::video::{write_mp4, FfmpegFrames};

/// The laptop side of the flash truth rig.
#[derive(Parser, Debug)]
#[command(
    name = "truth-rig",
    about = "Phone slow-motion truth rig for window flashes"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

/// How a clip is judged; shared by `analyse` and `analyse-session`.
#[derive(clap::Args, Debug)]
struct JudgeArgs {
    /// Difference (0 to 255 after normalisation) that counts as a change.
    #[arg(long, default_value_t = 40)]
    threshold: u8,
    /// Compare brightness only, ignoring colour-only changes such as moire.
    #[arg(long)]
    luma: bool,
    /// Shift tolerance in stage pixels (480 wide): a pixel is foreign only if it differs
    /// from every pixel this close in the before and the final picture.
    #[arg(long, default_value_t = 0)]
    shift_px: usize,
    /// Count a full-size window fading in, or partly drawn, at its own place as a flash
    /// (`content`) instead of an opening: the rule before 2026-12-31.
    #[arg(long)]
    no_own_place: bool,
}

impl JudgeArgs {
    fn options(&self) -> Options {
        Options {
            threshold: self.threshold,
            luma: self.luma,
            shift_px: self.shift_px,
            own_place: !self.no_own_place,
            ..Options::default()
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ScenarioArg {
    Clean,
    Misplaced,
    BlackBlank,
    WhiteBlank,
    NoWindow,
    Opening,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Print the overlay layout for a screen size as JSON.
    Layout {
        /// Screen width in pixels.
        width: u32,
        /// Screen height in pixels.
        height: u32,
    },
    /// Ask the phone app for its cameras' video capabilities (read-only) and print probe.json.
    Probe {
        /// The adb program.
        #[arg(long, default_value = "adb")]
        adb: PathBuf,
        /// The phone's serial (`adb devices`).
        #[arg(long)]
        serial: Option<String>,
    },
    /// Run a plan: for each run, start the phone, launch the command, collect the clip.
    Run {
        /// The plan file (TOML; see docs/DESIGN_FLASH_TRUTH_RIG.md, "Plan file").
        #[arg(long)]
        plan: PathBuf,
        /// The session folder to create.
        #[arg(long)]
        out: PathBuf,
        /// The adb program.
        #[arg(long, default_value = "adb")]
        adb: PathBuf,
        /// The phone's serial (`adb devices`), needed when more than one device is attached.
        #[arg(long)]
        serial: Option<String>,
    },
    /// Judge one clip.
    Analyse {
        /// The phone clip.
        #[arg(long)]
        clip: PathBuf,
        /// The overlay's overlay.json (screen size).
        #[arg(long)]
        overlay_json: PathBuf,
        /// Counter of the overlay frame during the launch (see `frames.tsv`).
        #[arg(long)]
        launch_counter: Option<u32>,
        /// Folder for the proof frames and verdict.json.
        #[arg(long)]
        out: PathBuf,
        #[command(flatten)]
        judge: JudgeArgs,
    },
    /// Judge every clip of a session folder made by `run`.
    AnalyseSession {
        /// The session folder.
        #[arg(long)]
        session: PathBuf,
        /// The overlay's --log-dir (overlay.json and frames.tsv).
        #[arg(long)]
        overlay_dir: PathBuf,
        #[command(flatten)]
        judge: JudgeArgs,
    },
    /// Grade the flash watch's records against the session's truth verdicts.
    Grade {
        /// The session folder (runs.jsonl, and the analysis of each run).
        #[arg(long)]
        session: PathBuf,
        /// The flash watch's records.jsonl (copy it from ~/.local/state/spawn-at/flash-watch/).
        #[arg(long)]
        records: PathBuf,
        /// A record belongs to a run when it is at most this long after the launch.
        #[arg(long, default_value_t = 10_000)]
        window_ms: u64,
    },
    /// Write a synthetic phone clip with a known truth (the stand-in for the phone).
    Synth {
        /// What the window does.
        #[arg(long, value_enum)]
        scenario: ScenarioArg,
        /// Folder for phone.mp4, overlay.json and truth.json.
        #[arg(long)]
        out: PathBuf,
        /// Phone pictures per screen frame.
        #[arg(long, default_value_t = 4)]
        phone_per_screen: usize,
        /// Screen frames the flash lasts.
        #[arg(long, default_value_t = 1)]
        flash_frames: usize,
        /// Add blended and torn pictures.
        #[arg(long)]
        rough: bool,
    },
}

fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn print_verdict(v: &Verdict) {
    // `complete` only means something for a clean verdict: every screen frame was seen.
    let head = match (v.verdict.as_str(), v.complete) {
        ("clean", true) => "clean, every screen frame seen".to_string(),
        ("clean", false) => "clean, but not every screen frame was seen".to_string(),
        (other, _) => other.to_string(),
    };
    println!("{head}. {}", v.reasons.join("; "));
}

/// Parses the command line and runs one command; prints the error and returns failure if it fails.
pub fn main() -> ExitCode {
    let cli = Cli::parse();
    let result: Result<(), String> = (|| match cli.command {
        Cmd::Layout { width, height } => {
            if width < 320 || height < 240 {
                return Err("the screen must be at least 320x240".into());
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&Layout::new(width, height))
                    .map_err(|e| e.to_string())?
            );
            Ok(())
        }
        Cmd::Probe { adb, serial } => {
            print!(
                "{}",
                app_probe(&Adb {
                    program: adb,
                    serial
                })?
            );
            Ok(())
        }
        Cmd::Run {
            plan,
            out,
            adb,
            serial,
        } => {
            let text = read(&plan)?;
            let parsed = Plan::from_toml(&text)?;
            if out.exists() {
                return Err(format!(
                    "{} exists; pick a new session folder",
                    out.display()
                ));
            }
            let runs = run_plan(
                &parsed,
                &text,
                &Adb {
                    program: adb,
                    serial,
                },
                &out,
            )?;
            let ok = runs.iter().filter(|r| r.phone.ok).count();
            println!(
                "{} runs, {} with a clip, in {}",
                runs.len(),
                ok,
                out.display()
            );
            Ok(())
        }
        Cmd::Analyse {
            clip,
            overlay_json,
            launch_counter,
            out,
            judge,
        } => {
            let info: OverlayInfo =
                serde_json::from_str(&read(&overlay_json)?).map_err(|e| e.to_string())?;
            if info.layout_version != LAYOUT_VERSION {
                return Err(format!(
                    "{}: layout version {}, this analysis reads version {LAYOUT_VERSION}",
                    overlay_json.display(),
                    info.layout_version
                ));
            }
            let mut src = FfmpegFrames::open(&clip)?;
            let fps = src.info().fps;
            let layout = Layout::new(info.width, info.height);
            let v = analyse(
                &mut src,
                &layout,
                launch_counter,
                fps,
                &judge.options(),
                Some(&out),
            )?;
            print_verdict(&v);
            Ok(())
        }
        Cmd::AnalyseSession {
            session,
            overlay_dir,
            judge,
        } => {
            let opts = judge.options();
            let all = analyse_session(&session, &overlay_dir, &opts)?;
            let flashes = all.values().filter(|v| v.verdict == "flash").count();
            println!(
                "{} clips judged, {} flash; see {}",
                all.len(),
                flashes,
                session.join("verdicts.jsonl").display()
            );
            Ok(())
        }
        Cmd::Grade {
            session,
            records,
            window_ms,
        } => {
            let runs = read_runs(&session.join("runs.jsonl"))?;
            let mut truth: HashMap<String, Verdict> = HashMap::new();
            for r in &runs {
                let p = session
                    .join(&r.run_id)
                    .join("analysis")
                    .join("verdict.json");
                if let Ok(text) = std::fs::read_to_string(&p) {
                    truth.insert(
                        r.run_id.clone(),
                        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?,
                    );
                }
            }
            let recs = read_watch_records(&read(&records)?);
            let pairs = pair_up(&runs, &truth, &recs, window_ms);
            let table = markdown(&grade(&pairs));
            let mut pairs_jsonl = String::new();
            for p in &pairs {
                pairs_jsonl.push_str(&serde_json::to_string(p).map_err(|e| e.to_string())?);
                pairs_jsonl.push('\n');
            }
            let mut labels_jsonl = String::new();
            for l in labels(&pairs, &truth) {
                labels_jsonl.push_str(&serde_json::to_string(&l).map_err(|e| e.to_string())?);
                labels_jsonl.push('\n');
            }
            let w = |name: &str, s: &str| {
                std::fs::write(session.join(name), s).map_err(|e| format!("{name}: {e}"))
            };
            w("grade.md", &table)?;
            w("pairs.jsonl", &pairs_jsonl)?;
            w("truth_labels.jsonl", &labels_jsonl)?;
            print!("{table}");
            Ok(())
        }
        Cmd::Synth {
            scenario,
            out,
            phone_per_screen,
            flash_frames,
            rough,
        } => {
            let scenario = match scenario {
                ScenarioArg::Clean => Scenario::Clean,
                ScenarioArg::Misplaced => Scenario::Misplaced,
                ScenarioArg::BlackBlank => Scenario::BlackBlank,
                ScenarioArg::WhiteBlank => Scenario::WhiteBlank,
                ScenarioArg::NoWindow => Scenario::NoWindow,
                ScenarioArg::Opening => Scenario::Opening,
            };
            let spec = SynthSpec {
                phone_per_screen,
                flash_frames,
                blend: rough,
                tear_every: rough.then_some(7),
                ..SynthSpec::small(scenario)
            };
            let clip = synth_clip(&spec);
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let fps = spec.hz as u32 * phone_per_screen as u32;
            write_mp4(&out.join("phone.mp4"), &clip.frames, fps)?;
            let info = OverlayInfo {
                layout_version: LAYOUT_VERSION,
                width: spec.screen.0,
                height: spec.screen.1,
                hz: spec.hz,
            };
            std::fs::write(
                out.join("overlay.json"),
                serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            let truth = serde_json::json!({
                "scenario": format!("{scenario:?}"), "launch_counter": clip.launch_counter,
                "flash_counters": clip.flash_counters, "phone_frames": clip.frames.len(), "fps": fps,
            });
            std::fs::write(out.join("truth.json"), truth.to_string()).map_err(|e| e.to_string())?;
            println!(
                "{} frames at {fps} fps in {}; launch counter {}",
                clip.frames.len(),
                out.display(),
                clip.launch_counter
            );
            Ok(())
        }
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("truth-rig: {e}");
            ExitCode::FAILURE
        }
    }
}
