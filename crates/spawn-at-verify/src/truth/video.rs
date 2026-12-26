//! Reading clips: an in-memory list of frames (tests, synthetic clips) or a video file decoded by
//! the `ffmpeg` program into raw RGB frames over a pipe, and writing synthetic clips to files.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use super::image::RgbImage;

/// A source of phone frames, in order.
pub trait FrameSource {
    /// The next frame, `Ok(None)` at the end.
    fn next_frame(&mut self) -> Result<Option<RgbImage>, String>;
}

/// Frames already in memory.
pub struct MemoryFrames {
    frames: std::vec::IntoIter<RgbImage>,
}

impl MemoryFrames {
    /// Wraps a list of frames.
    pub fn new(frames: Vec<RgbImage>) -> MemoryFrames {
        MemoryFrames {
            frames: frames.into_iter(),
        }
    }
}

impl FrameSource for MemoryFrames {
    fn next_frame(&mut self) -> Result<Option<RgbImage>, String> {
        Ok(self.frames.next())
    }
}

/// What `ffprobe` says about a clip's video stream.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipInfo {
    /// Width after the clip's rotation is applied (what ffmpeg decodes).
    pub width: usize,
    /// Height after rotation.
    pub height: usize,
    /// The container's average frame rate, if it states one.
    pub fps: Option<f64>,
}

fn parse_rate(s: &str) -> Option<f64> {
    let (n, d) = s.split_once('/')?;
    let (n, d): (f64, f64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    (d > 0.0 && n > 0.0).then_some(n / d)
}

/// Reads size, rotation and frame rate with `ffprobe`.
pub fn probe(path: &Path) -> Result<ClipInfo, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .arg("stream=width,height,avg_frame_rate:stream_side_data=rotation")
        .args(["-of", "default=noprint_wrappers=1"])
        .arg(path)
        .output()
        .map_err(|e| format!("ffprobe: {e} (is ffmpeg installed?)"))?;
    if !out.status.success() {
        return Err(format!(
            "ffprobe {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut w = None;
    let mut h = None;
    let mut fps = None;
    let mut rotation = 0i64;
    for line in text.lines() {
        match line.split_once('=') {
            Some(("width", v)) => w = v.trim().parse::<usize>().ok(),
            Some(("height", v)) => h = v.trim().parse::<usize>().ok(),
            Some(("avg_frame_rate", v)) => fps = parse_rate(v),
            Some(("rotation", v)) => {
                rotation = v.trim().parse::<f64>().map(|r| r as i64).unwrap_or(0)
            }
            _ => {}
        }
    }
    let (w, h) = w
        .zip(h)
        .ok_or_else(|| format!("ffprobe found no video size in {}", path.display()))?;
    // ffmpeg applies the rotation while decoding, so a quarter turn swaps width and height.
    let (width, height) = if rotation.rem_euclid(180) == 90 {
        (h, w)
    } else {
        (w, h)
    };
    Ok(ClipInfo { width, height, fps })
}

/// A video file decoded by `ffmpeg` to raw RGB frames.
pub struct FfmpegFrames {
    child: Child,
    stdout: ChildStdout,
    info: ClipInfo,
}

impl FfmpegFrames {
    /// Starts `ffmpeg -i <path> -f rawvideo -pix_fmt rgb24 -`.
    pub fn open(path: &Path) -> Result<FfmpegFrames, String> {
        let info = probe(path)?;
        let mut child = Command::new("ffmpeg")
            .args(["-v", "error", "-nostdin", "-i"])
            .arg(path)
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        let stdout = child.stdout.take().ok_or("ffmpeg: no stdout")?;
        Ok(FfmpegFrames {
            child,
            stdout,
            info,
        })
    }

    /// Size and rate of the clip.
    pub fn info(&self) -> &ClipInfo {
        &self.info
    }
}

impl FrameSource for FfmpegFrames {
    fn next_frame(&mut self) -> Result<Option<RgbImage>, String> {
        let (w, h) = (self.info.width, self.info.height);
        let mut data = vec![0u8; w * h * 3];
        let mut filled = 0;
        while filled < data.len() {
            match self.stdout.read(&mut data[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) => return Err(format!("reading ffmpeg output: {e}")),
            }
        }
        if filled == 0 {
            return Ok(None);
        }
        if filled < data.len() {
            return Err(format!(
                "ffmpeg stopped inside a frame ({filled} of {} bytes)",
                data.len()
            ));
        }
        Ok(Some(RgbImage { w, h, data }))
    }
}

impl Drop for FfmpegFrames {
    fn drop(&mut self) {
        // Our own child: stop it if the analysis ended early, then reap it.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Encodes frames into an H.264 MP4 at `fps` with `ffmpeg` (CRF 12, close to what a phone
/// records at 40 Mbit/s), for synthetic clips.
pub fn write_mp4(path: &Path, frames: &[RgbImage], fps: u32) -> Result<(), String> {
    let first = frames.first().ok_or("no frames to write")?;
    let mut child = Command::new("ffmpeg")
        .args([
            "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s",
        ])
        .arg(format!("{}x{}", first.w, first.h))
        .args([
            "-r",
            &fps.to_string(),
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "12",
        ])
        .args(["-pix_fmt", "yuv420p"])
        .arg(path)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    {
        let stdin = child.stdin.as_mut().ok_or("ffmpeg: no stdin")?;
        for f in frames {
            stdin
                .write_all(&f.data)
                .map_err(|e| format!("writing to ffmpeg: {e}"))?;
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg encode: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_parse_and_zero_is_none() {
        assert_eq!(parse_rate("240/1"), Some(240.0));
        assert_eq!(
            parse_rate("30000/1001").map(|r| (r * 1000.0).round()),
            Some(29970.0)
        );
        assert_eq!(parse_rate("0/0"), None);
        assert_eq!(parse_rate("x"), None);
    }
}
