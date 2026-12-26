//! `truth-rig`: the laptop side of the flash truth rig. See `docs/DESIGN_FLASH_TRUTH_RIG.md`.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use spawn_at_verify::truth::layout::Layout;
use spawn_at_verify::truth::session::{run_plan, Adb, Plan};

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

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Print the overlay layout for a screen size as JSON.
    Layout {
        /// Screen width in pixels.
        width: u32,
        /// Screen height in pixels.
        height: u32,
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
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result: Result<(), String> = match cli.command {
        Cmd::Layout { width, height } => {
            if width < 320 || height < 240 {
                Err("the screen must be at least 320x240".into())
            } else {
                serde_json::to_string_pretty(&Layout::new(width, height))
                    .map(|s| println!("{s}"))
                    .map_err(|e| e.to_string())
            }
        }
        Cmd::Run {
            plan,
            out,
            adb,
            serial,
        } => (|| {
            let text =
                std::fs::read_to_string(&plan).map_err(|e| format!("{}: {e}", plan.display()))?;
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
        })(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("truth-rig: {e}");
            ExitCode::FAILURE
        }
    }
}
