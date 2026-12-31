//! The truth-rig overlay: a full-screen window behind the window under test that shows corner
//! markers and a frame code that changes on every frame it presents (`winit` + `softbuffer`).
//!
//! It writes into `--log-dir`:
//! - `overlay.json`: screen size and refresh rate (rewritten if the size changes);
//! - `frames.tsv`: one line per presented frame, `counter<TAB>unix_ms<TAB>mono_us<TAB>plant`,
//!   taken just before the frame is handed to the compositor. The runner's launch time is in the
//!   same wall clock, so the analysis can find the frame counter of a launch. `plant` is 0, or 1
//!   while a planted test window flashes and 2 once it settled.
//!
//! A planted test window checks the rig end to end with a known truth: while the file `plant`
//! exists in `--log-dir` with `FX FY FW FH N LX LY LW LH` in it, the overlay draws a window-like
//! rectangle at FX,FY (FWxFH) for N frames, then at LX,LY (LWxLH), until the file is removed.
//! An optional tenth word, `black` or `white`, fills FX,FY (FWxFH) with that colour for the N
//! frames instead (a blank frame; at the final box it is a `content` flash). A new text in the
//! file starts a new plant.
//!
//! On Wayland, `pre_present_notify` makes winit wait for the compositor's frame callback before
//! the next redraw, so the counter steps once per frame the compositor asked for (at most once
//! per refresh). On X11 there is no such pacing; the overlay is meant for GNOME Wayland.

use std::io::Write;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use clap::Parser;
use spawn_at_verify::truth::code::FrameCode;
use spawn_at_verify::truth::layout::{Layout, OverlayInfo, LAYOUT_VERSION};
use spawn_at_verify::truth::render::{draw_dynamic, draw_static, Plant, U32Canvas};
use spawn_at_verify::truth::session::unix_ms;

/// Command-line arguments of the overlay.
#[derive(Parser, Debug)]
#[command(
    name = "truth-overlay",
    about = "Full-screen marker and frame-code overlay for the flash truth rig"
)]
struct Args {
    /// Folder for overlay.json and frames.tsv (created if missing).
    #[arg(long)]
    log_dir: PathBuf,
    /// Refresh rate to put into the frame code, in Hz; default: what the monitor reports.
    #[arg(long)]
    hz: Option<u8>,
    /// Open a normal window of this size (WxH) instead of full screen, for nested test sessions.
    #[arg(long)]
    windowed: Option<String>,
    /// Exit after presenting this many frames (tests).
    #[arg(long)]
    exit_after_frames: Option<u64>,
}

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s.split_once('x').ok_or("size must be WxH")?;
    Ok((
        w.parse().map_err(|_| "bad width")?,
        h.parse().map_err(|_| "bad height")?,
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    std::fs::create_dir_all(&args.log_dir)?;
    let term = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&term))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&term))?;

    let event_loop = winit::event_loop::EventLoopBuilder::new().build()?;
    let mut builder = winit::window::WindowBuilder::new()
        .with_title("spawn-at truth overlay")
        .with_decorations(false);
    match &args.windowed {
        Some(s) => {
            let (w, h) = parse_size(s)?;
            builder = builder.with_inner_size(winit::dpi::PhysicalSize::new(w, h));
        }
        None => {
            builder = builder.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)))
        }
    }
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::WindowBuilderExtWayland;
        builder = WindowBuilderExtWayland::with_name(builder, "spawn-at-truth-overlay", "");
    }
    let window = Rc::new(builder.build(&event_loop)?);
    let context = softbuffer::Context::new(window.clone())?;
    let mut surface = softbuffer::Surface::new(&context, window.clone())?;

    let monitor_hz = window
        .current_monitor()
        .and_then(|m| m.refresh_rate_millihertz())
        .map(|mhz| ((mhz + 500) / 1000).min(255) as u8);
    let hz = args.hz.or(monitor_hz).unwrap_or(0);
    let mut frames =
        std::io::BufWriter::new(std::fs::File::create(args.log_dir.join("frames.tsv"))?);
    writeln!(frames, "# counter\tunix_ms\tmono_us\tplant")?;
    // The planted test window: the file's text (to notice a new plant), the plant, and how
    // many frames it has been on screen.
    let mut plant: Option<(String, Plant, u32)> = None;
    let start = Instant::now();
    let mut counter: u64 = 0;
    let mut base: Vec<u32> = Vec::new();
    let mut size = (0u32, 0u32);
    let mut layout = Layout::new(320, 240);
    window.request_redraw();

    event_loop.run(move |event, target| {
        if term.load(Ordering::Relaxed) {
            target.exit();
        }
        match event {
            winit::event::Event::WindowEvent {
                event: winit::event::WindowEvent::CloseRequested,
                ..
            } => target.exit(),
            winit::event::Event::WindowEvent {
                event: winit::event::WindowEvent::Resized(_),
                ..
            } => window.request_redraw(),
            winit::event::Event::WindowEvent {
                event: winit::event::WindowEvent::RedrawRequested,
                ..
            } => {
                let s = window.inner_size();
                let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height))
                else {
                    return;
                };
                if (s.width, s.height) != size {
                    size = (s.width, s.height);
                    if surface.resize(w, h).is_err() {
                        eprintln!(
                            "truth-overlay: cannot resize the surface to {}x{}",
                            s.width, s.height
                        );
                        target.exit();
                        return;
                    }
                    layout = Layout::new(s.width.max(320), s.height.max(240));
                    base = vec![0u32; (s.width * s.height) as usize];
                    let mut c = U32Canvas {
                        w: s.width as usize,
                        h: s.height as usize,
                        buf: &mut base,
                    };
                    draw_static(&layout, &mut c);
                    let info = OverlayInfo {
                        layout_version: LAYOUT_VERSION,
                        width: s.width,
                        height: s.height,
                        hz,
                    };
                    let json = serde_json::to_string_pretty(&info).unwrap_or_default();
                    if std::fs::write(args.log_dir.join("overlay.json"), json).is_err() {
                        eprintln!("truth-overlay: cannot write overlay.json");
                    }
                    let _ = writeln!(
                        frames,
                        "# size {}x{} from counter {}",
                        s.width, s.height, counter
                    );
                }
                let code = FrameCode {
                    counter: (counter & 0xFF_FFFF) as u32,
                    hz,
                };
                {
                    let mut c = U32Canvas {
                        w: size.0 as usize,
                        h: size.1 as usize,
                        buf: &mut base,
                    };
                    draw_dynamic(&layout, code, &mut c);
                }
                let Ok(mut buffer) = surface.buffer_mut() else {
                    eprintln!("truth-overlay: no buffer");
                    target.exit();
                    return;
                };
                buffer.copy_from_slice(&base);
                // A planted test window, while `plant` exists in the log folder.
                let plant_path = args.log_dir.join("plant");
                match std::fs::read_to_string(&plant_path) {
                    Ok(text) => {
                        if plant.as_ref().map(|(t, _, _)| t != &text).unwrap_or(true) {
                            match Plant::parse(&text) {
                                Ok(p) => plant = Some((text, p, 0)),
                                Err(e) => {
                                    eprintln!("truth-overlay: plant: {e}");
                                    plant = None;
                                }
                            }
                        }
                    }
                    Err(_) => plant = None,
                }
                let mut plant_state = 0u8;
                if let Some((_, p, n)) = plant.as_mut() {
                    let mut c = U32Canvas {
                        w: size.0 as usize,
                        h: size.1 as usize,
                        buf: &mut buffer,
                    };
                    plant_state = p.draw(*n, &mut c);
                    *n += 1;
                }
                window.pre_present_notify();
                let _ = writeln!(
                    frames,
                    "{}\t{}\t{}\t{}",
                    code.counter,
                    unix_ms(),
                    start.elapsed().as_micros(),
                    plant_state
                );
                if buffer.present().is_err() {
                    eprintln!("truth-overlay: present failed");
                    target.exit();
                    return;
                }
                counter += 1;
                if args.exit_after_frames.is_some_and(|n| counter >= n) {
                    let _ = frames.flush();
                    target.exit();
                    return;
                }
                // Flush about twice a second so that a killed overlay loses at most 0.5 s of log.
                if counter.is_multiple_of(30) {
                    let _ = frames.flush();
                }
                window.request_redraw();
            }
            winit::event::Event::LoopExiting => {
                let _ = frames.flush();
            }
            _ => {}
        }
    })?;
    Ok(())
}
