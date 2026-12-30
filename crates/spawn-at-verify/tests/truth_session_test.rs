//! The truth-rig runner against a stand-in `adb`: a shell script written into a temporary folder
//! that plays the phone app (it answers `am start`, `cat`, `pull`, `ls` and `input`), so the
//! runner's real process handling is tested without a phone.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use spawn_at_verify::truth::session::{read_runs, run_plan, Adb, Plan};

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let dir = std::env::temp_dir().join(format!("truth-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("phone")).unwrap();
        Sandbox { dir }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Writes the stand-in adb. `mode` is `ok` (records and delivers a clip), `error` (the app says
/// the camera is busy) or `samsung` (a camera folder that gains a file after the second press).
fn fake_adb(dir: &Path, mode: &str) -> PathBuf {
    let phone = dir.join("phone");
    let log = dir.join("adb.log");
    let script = format!(
        r#"#!/bin/sh
[ "$1" = --probe ] && exit 0
PHONE='{phone}'
echo "$@" >> '{log}'
if [ "$1" = "-s" ]; then shift 2; fi
map() {{ echo "$1" | sed "s#^/sdcard#$PHONE#"; }}
case "$1" in
  shell)
    shift
    case "$1" in
      am)
        id=""; while [ $# -gt 0 ]; do if [ "$1" = run_id ]; then id="$2"; fi; shift; done
        d="$PHONE/Android/data/dev.harshp.flashtruth/files/runs"; mkdir -p "$d"
        if [ '{mode}' = error ]; then echo "error camera busy" > "$d/$id.status"; exit 0; fi
        echo "recording 1" > "$d/$id.status"; printf 'clip' > "$d/$id.mp4"; echo "done 4" >> "$d/$id.status" ;;
      dumpsys)
        if [ '{mode}' = samsung-closed ]; then
          echo "  mCurrentFocus=Window{{d370424 u0 com.example.launcher/.Home}}"
        else
          echo "  mCurrentFocus=Window{{1a2b u0 com.sec.android.app.camera/com.sec.android.app.camera.Camera}}"
        fi ;;
      input)
        [ "$3" = KEYCODE_VOLUME_DOWN ] || exit 0
        n=$(cat "$PHONE/presses" 2>/dev/null || echo 0); n=$((n+1)); echo $n > "$PHONE/presses"
        mkdir -p "$PHONE/DCIM/Camera"
        if [ $n -eq 2 ]; then printf 'slowmo' > "$PHONE/DCIM/Camera/20261226_new.mp4"; fi ;;
      uiautomator*)
        n=$(cat "$PHONE/presses" 2>/dev/null || echo 0)
        if [ '{mode}' != samsung-busy ] && [ $((n % 2)) -eq 0 ]; then
          echo '<node package="com.sec.android.app.camera" content-desc="Start recording" />'
        fi ;;
      ls*)
        set -- $1; ls -t "$(map "$3")" 2>/dev/null ;;
      cat*)
        set -- $1; cat "$(map "$2")" 2>/dev/null ;;
    esac ;;
  logcat)
    n=$(cat "$PHONE/presses" 2>/dev/null || echo 0)
    if [ $((n % 2)) -eq 1 ]; then
      echo "$(date +%s).500 1 2 I RecordingManager: changeRecordingState : STARTING -> RECORDING"
    fi ;;
  pull)
    cp "$(map "$2")" "$3" ;;
esac
"#,
        phone = phone.display(),
        log = log.display(),
        mode = mode
    );
    let path = dir.join("adb");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Another test thread that forks while this one holds the script open for writing keeps a
    // copy of that file handle until its exec, and running the script meanwhile fails with
    // "Text file busy" (os error 26; seen in 1 of 4 runs of this file on 2026-12-31). Wait
    // until the script runs.
    for _ in 0..100 {
        match std::process::Command::new(&path).arg("--probe").status() {
            Ok(_) => break,
            Err(e) if e.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Err(e) => panic!("{}: {e}", path.display()),
        }
    }
    path
}

fn plan(extra: &str) -> (Plan, String) {
    let text = format!(
        "reps = 2\nlead_ms = 10\nrecord_ms = 500\nbetween_ms = 0\n{extra}\n[[app]]\nname = \"calc\"\nlaunch = [\"sh\", \"-c\", \"echo launched\"]\nafter = [\"true\"]\n[[app]]\nname = \"edit\"\nlaunch = [\"sh\", \"-c\", \"exit 3\"]\n"
    );
    (Plan::from_toml(&text).unwrap(), text)
}

#[test]
fn app_mode_records_launches_and_pulls_each_clip() {
    let sb = Sandbox::new("ok");
    let adb = Adb {
        program: fake_adb(&sb.dir, "ok"),
        serial: Some("R5TEST".into()),
    };
    let (plan, text) = plan("");
    let out = sb.dir.join("session");
    let runs = run_plan(&plan, &text, &adb, &out).unwrap();
    // Interleaved: calc 1, edit 1, calc 2, edit 2.
    let order: Vec<_> = runs.iter().map(|r| (r.app.as_str(), r.rep)).collect();
    assert_eq!(order, [("calc", 1), ("edit", 1), ("calc", 2), ("edit", 2)]);
    for r in &runs {
        assert!(r.phone.ok, "{r:?}");
        let clip = out.join(r.phone.clip.as_ref().unwrap());
        assert_eq!(std::fs::read(clip).unwrap(), b"clip");
        assert!(r.launch_unix_ms >= r.phone.recording_unix_ms.unwrap());
    }
    assert_eq!(runs[0].exit_code, Some(0));
    assert_eq!(
        std::fs::read_to_string(out.join(&runs[0].run_id).join("launch.stdout")).unwrap(),
        "launched\n"
    );
    assert_eq!(runs[1].exit_code, Some(3));
    assert_eq!(read_runs(&out.join("runs.jsonl")).unwrap(), runs);
    assert_eq!(
        std::fs::read_to_string(out.join("plan.toml")).unwrap(),
        text
    );
    let log = std::fs::read_to_string(sb.dir.join("adb.log")).unwrap();
    assert!(log.lines().all(|l| l.starts_with("-s R5TEST ")), "{log}");
    assert!(log.contains("--el duration_ms 510"), "{log}");
}

#[test]
fn a_phone_error_means_no_launch() {
    let sb = Sandbox::new("error");
    let adb = Adb {
        program: fake_adb(&sb.dir, "error"),
        serial: None,
    };
    let (mut plan, text) = plan("");
    plan.reps = 1;
    plan.apps[0].launch = vec![
        "sh".into(),
        "-c".into(),
        format!("touch {}", sb.dir.join("launched").display()),
    ];
    let runs = run_plan(&plan, &text, &adb, &sb.dir.join("session")).unwrap();
    assert_eq!(runs[0].phone.error.as_deref(), Some("phone: camera busy"));
    assert_eq!(runs[0].launch_unix_ms, 0);
    assert!(!sb.dir.join("launched").exists());
}

#[test]
fn samsung_mode_presses_twice_and_pulls_the_new_file() {
    let sb = Sandbox::new("samsung");
    let adb = Adb {
        program: fake_adb(&sb.dir, "samsung"),
        serial: None,
    };
    // The camera folder already holds an older clip, which must not be taken.
    std::fs::create_dir_all(sb.dir.join("phone/DCIM/Camera")).unwrap();
    std::fs::write(sb.dir.join("phone/DCIM/Camera/20261225_old.mp4"), b"old").unwrap();
    let (mut plan, text) = plan("phone = \"samsung\"");
    plan.reps = 1;
    plan.apps.truncate(1);
    let out = sb.dir.join("session");
    let runs = run_plan(&plan, &text, &adb, &out).unwrap();
    assert!(runs[0].phone.ok, "{:?}", runs[0]);
    assert_eq!(
        std::fs::read(out.join(runs[0].phone.clip.as_ref().unwrap())).unwrap(),
        b"slowmo"
    );
    let log = std::fs::read_to_string(sb.dir.join("adb.log")).unwrap();
    assert_eq!(log.matches("KEYCODE_VOLUME_DOWN").count(), 2, "{log}");
    // The screen is woken before the start press.
    let wake = log.find("KEYCODE_WAKEUP").expect("no wake-up press");
    assert!(wake < log.find("KEYCODE_VOLUME_DOWN").unwrap(), "{log}");
}

#[test]
fn samsung_mode_does_not_press_or_launch_when_the_camera_is_closed() {
    // Catches a run that presses volume-down on the launcher (only the volume changes, no
    // clip) and then launches the app unfilmed.
    refuses_without_pressing("samsung-closed", "not in front");
}

#[test]
fn samsung_mode_does_not_press_or_launch_when_the_camera_is_already_recording() {
    // Catches a run whose start press would stop a recording the camera started by itself
    // (its voice commands did so 3 times on 2026-12-31), so the clip and the run disagree.
    refuses_without_pressing("samsung-busy", "not idle");
}

#[test]
fn samsung_mode_confirms_the_recording_from_the_camera_log() {
    let sb = Sandbox::new("samsung-confirm");
    let adb = Adb {
        program: fake_adb(&sb.dir, "samsung"),
        serial: None,
    };
    std::fs::create_dir_all(sb.dir.join("phone/DCIM/Camera")).unwrap();
    let (mut plan, text) = plan("phone = \"samsung\"");
    plan.reps = 1;
    plan.apps.truncate(1);
    let runs = run_plan(&plan, &text, &adb, &sb.dir.join("session")).unwrap();
    assert!(runs[0].phone.recording_confirmed, "{:?}", runs[0]);
    let log = std::fs::read_to_string(sb.dir.join("adb.log")).unwrap();
    assert!(log.contains("logcat -d -v epoch"), "{log}");
}

fn refuses_without_pressing(mode: &str, why: &str) {
    let sb = Sandbox::new(mode);
    let adb = Adb {
        program: fake_adb(&sb.dir, mode),
        serial: None,
    };
    let (mut plan, text) = plan("phone = \"samsung\"");
    plan.reps = 1;
    plan.apps.truncate(1);
    plan.apps[0].launch = vec![
        "sh".into(),
        "-c".into(),
        format!("touch {}", sb.dir.join("launched").display()),
    ];
    let runs = run_plan(&plan, &text, &adb, &sb.dir.join("session")).unwrap();
    let err = runs[0].phone.error.as_deref().unwrap_or("");
    assert!(err.contains(why), "{err}");
    assert_eq!(runs[0].launch_unix_ms, 0);
    assert!(!sb.dir.join("launched").exists());
    let log = std::fs::read_to_string(sb.dir.join("adb.log")).unwrap();
    assert!(!log.contains("KEYCODE_VOLUME_DOWN"), "{log}");
}
