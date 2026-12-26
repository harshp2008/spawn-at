//! Grading the built-in flash watch against the truth rig.
//!
//! Each run of a session (`runs.jsonl`) has a truth verdict from its clip ([`Verdict`]). The flash
//! watch (`spawn-at flash-watch`, draft PR #113) writes one line per watched spawn into
//! `~/.local/state/spawn-at/flash-watch/records.jsonl`, with its `key`, its time `unix_ms` and its
//! `verdict` (`clean`, `flash`, `cannot_judge`, `no_result`). A run and a record belong together
//! when the record's time is within `window_ms` after the run's launch; each record is used once.
//!
//! Only the fields named above are read, as plain JSON, so this needs no code from that branch.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::analyse::Verdict;
use super::session::RunRecord;

/// The parts of a flash watch record that grading needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchRecord {
    /// The record's key (`fw-<pid>-<ms>`).
    pub key: String,
    /// When the record's spawn ran, in ms since 1970.
    pub unix_ms: u64,
    /// The app name the record carries, if any.
    pub app: Option<String>,
    /// `clean`, `flash`, `cannot_judge` or `no_result`.
    pub verdict: String,
}

/// Reads `records.jsonl`; lines that are not records (no key, time or verdict) are skipped.
pub fn read_watch_records(text: &str) -> Vec<WatchRecord> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| {
            Some(WatchRecord {
                key: v.get("key")?.as_str()?.to_string(),
                unix_ms: v.get("unix_ms")?.as_u64()?,
                app: v.get("app").and_then(|a| a.as_str()).map(str::to_string),
                verdict: v.get("verdict")?.as_str()?.to_string(),
            })
        })
        .collect()
}

/// One run with both answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    /// The run.
    pub run_id: String,
    /// Its app.
    pub app: String,
    /// The truth rig's verdict (`flash`, `clean`, `no_window`, `cannot_judge`, or `no_clip`).
    pub truth: String,
    /// For a clean truth: whether every screen frame was seen.
    pub truth_complete: bool,
    /// For a flash truth: its kinds (`misplaced`, `content`).
    #[serde(default)]
    pub truth_kinds: Vec<String>,
    /// The matched flash watch record, if any.
    pub watch_key: Option<String>,
    /// Its verdict.
    pub watch: Option<String>,
    /// `true_flash`, `false_positive`, `miss`, `true_clean`, `no_truth` or `no_watch`.
    pub outcome: String,
}

/// Counts for one app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppGrade {
    /// The app.
    pub app: String,
    /// Runs.
    pub runs: usize,
    /// Both said flash.
    pub true_flash: usize,
    /// The watch said flash, the truth clean.
    pub false_positive: usize,
    /// The truth said flash, the watch clean.
    pub miss: usize,
    /// Of `miss`: the truth saw only a misplaced window. The watch compares pictures of the
    /// window itself, not where it is on screen, so it cannot see these.
    pub miss_misplaced_only: usize,
    /// Both said clean.
    pub true_clean: usize,
    /// Of `true_clean` and `false_positive`: truth clean but incomplete (frames missing).
    pub clean_incomplete: usize,
    /// No usable truth (no clip, no window, cannot judge).
    pub no_truth: usize,
    /// No usable watch answer (no record, `cannot_judge`, `no_result`).
    pub no_watch: usize,
}

/// Matches runs to records and classifies each pair.
pub fn pair_up(
    runs: &[RunRecord],
    truth: &HashMap<String, Verdict>,
    records: &[WatchRecord],
    window_ms: u64,
) -> Vec<Pair> {
    let mut used = vec![false; records.len()];
    let mut pairs = Vec::new();
    for r in runs {
        let rec = if r.launch_unix_ms == 0 {
            None
        } else {
            records
                .iter()
                .enumerate()
                .filter(|(i, w)| {
                    !used[*i]
                        && w.unix_ms >= r.launch_unix_ms
                        && w.unix_ms <= r.launch_unix_ms + window_ms
                })
                .min_by_key(|(_, w)| w.unix_ms)
                .map(|(i, w)| {
                    used[i] = true;
                    w.clone()
                })
        };
        let t = truth.get(&r.run_id);
        let truth_v = t
            .map(|v| v.verdict.clone())
            .unwrap_or_else(|| "no_clip".into());
        let watch_v = rec.as_ref().map(|w| w.verdict.clone());
        let outcome = match (truth_v.as_str(), watch_v.as_deref()) {
            ("flash" | "clean", None | Some("cannot_judge") | Some("no_result")) => "no_watch",
            ("flash", Some("flash")) => "true_flash",
            ("flash", Some(_)) => "miss",
            ("clean", Some("flash")) => "false_positive",
            ("clean", Some(_)) => "true_clean",
            _ => "no_truth",
        };
        pairs.push(Pair {
            run_id: r.run_id.clone(),
            app: r.app.clone(),
            truth: truth_v,
            truth_complete: t.is_some_and(|v| v.complete),
            truth_kinds: t.map(|v| v.kinds.clone()).unwrap_or_default(),
            watch_key: rec.as_ref().map(|w| w.key.clone()),
            watch: watch_v,
            outcome: outcome.to_string(),
        });
    }
    pairs
}

/// Per-app counts, apps in the order they first appear.
pub fn grade(pairs: &[Pair]) -> Vec<AppGrade> {
    let mut out: Vec<AppGrade> = Vec::new();
    for p in pairs {
        let g = match out.iter_mut().position(|g| g.app == p.app) {
            Some(i) => &mut out[i],
            None => {
                out.push(AppGrade {
                    app: p.app.clone(),
                    ..Default::default()
                });
                out.last_mut().expect("just pushed")
            }
        };
        g.runs += 1;
        match p.outcome.as_str() {
            "true_flash" => g.true_flash += 1,
            "false_positive" => g.false_positive += 1,
            "miss" => {
                g.miss += 1;
                if p.truth_kinds == ["misplaced"] {
                    g.miss_misplaced_only += 1;
                }
            }
            "true_clean" => g.true_clean += 1,
            "no_watch" => g.no_watch += 1,
            _ => g.no_truth += 1,
        }
        if p.truth == "clean"
            && !p.truth_complete
            && matches!(p.outcome.as_str(), "true_clean" | "false_positive")
        {
            g.clean_incomplete += 1;
        }
    }
    out
}

/// The grading table in Markdown: one row per app, each count out of the row's runs.
pub fn markdown(grades: &[AppGrade]) -> String {
    let mut s = String::from(
        "| App | Runs | Flash, both | Watch flash, truth clean | Truth flash, watch clean | Of those, only misplaced | Clean, both | Clean but incomplete truth | No truth | No watch answer |\n| :-- | --: | --: | --: | --: | --: | --: | --: | --: | --: |\n",
    );
    for g in grades {
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            g.app,
            g.runs,
            g.true_flash,
            g.false_positive,
            g.miss,
            g.miss_misplaced_only,
            g.true_clean,
            g.clean_incomplete,
            g.no_truth,
            g.no_watch
        ));
    }
    s
}

/// One line of `truth_labels.jsonl`: the truth for one flash watch record, keyed by its `key`, to
/// be attached to that record (locally, or as a field of the Firebase record if the owner
/// agrees; see NEEDS_HARSH in the run record).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TruthLabel {
    /// The flash watch record's key.
    pub key: String,
    /// The run that filmed it.
    pub run_id: String,
    /// The truth rig's verdict.
    pub truth: String,
    /// Whether every screen frame was seen.
    pub truth_complete: bool,
    /// Kinds of flash seen (`misplaced`, `content`).
    pub kinds: Vec<String>,
    /// Version of the labelling: `flash-truth-rig/1`.
    pub labeller: String,
}

/// Labels for every pair that has a watch record and a usable truth.
pub fn labels(pairs: &[Pair], truth: &HashMap<String, Verdict>) -> Vec<TruthLabel> {
    pairs
        .iter()
        .filter(|p| p.watch_key.is_some() && (p.truth == "flash" || p.truth == "clean"))
        .map(|p| TruthLabel {
            key: p.watch_key.clone().unwrap_or_default(),
            run_id: p.run_id.clone(),
            truth: p.truth.clone(),
            truth_complete: p.truth_complete,
            kinds: truth
                .get(&p.run_id)
                .map(|v| v.kinds.clone())
                .unwrap_or_default(),
            labeller: "flash-truth-rig/1".into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::analyse::Options;
    use super::super::session::PhoneOutcome;
    use super::*;

    fn run(id: &str, app: &str, launch: u64) -> RunRecord {
        RunRecord {
            run_id: id.into(),
            app: app.into(),
            rep: 1,
            launch: vec![],
            launch_unix_ms: launch,
            launch_ms: 50,
            exit_code: Some(0),
            launch_error: None,
            phone: PhoneOutcome::default(),
        }
    }

    fn verdict(v: &str, complete: bool) -> Verdict {
        let mut x: Verdict = serde_json::from_value(serde_json::json!({
            "verdict": v, "reasons": [], "complete": complete, "kinds": [], "flash_counters": [],
            "phone_frames": 0, "clean_frames": 0, "torn_frames": 0, "unreadable_frames": 0,
            "screen_hz": 60, "phone_frames_per_screen_frame": 4.0, "clip_fps": null,
            "counters_seen": null, "launch_counter": null, "before_counter": null, "final_counter": null,
            "missing_counters": [], "missing_count": 0, "window_box": null, "frames": [],
            "calibration": null, "options": Options::default(), "proof": []
        }))
        .unwrap();
        if v == "flash" {
            x.kinds = vec!["misplaced".into()];
        }
        x
    }

    #[test]
    fn records_join_runs_by_time_and_each_is_used_once() {
        let runs = vec![
            run("a1", "calc", 10_000),
            run("b1", "edit", 20_000),
            run("a2", "calc", 30_000),
            run("b2", "edit", 0),
        ];
        let truth: HashMap<String, Verdict> = [
            ("a1".to_string(), verdict("flash", true)),
            ("b1".to_string(), verdict("clean", false)),
            ("a2".to_string(), verdict("clean", true)),
        ]
        .into();
        let text = [
            r#"{"key":"fw-1","unix_ms":10200,"app":"calc","verdict":"flash"}"#,
            r#"{"key":"fw-2","unix_ms":20300,"verdict":"flash"}"#,
            r#"{"key":"fw-3","unix_ms":30100,"verdict":"clean"}"#,
            r#"{"key":"fw-early","unix_ms":9000,"verdict":"flash"}"#,
            "not json",
        ]
        .join("\n");
        let recs = read_watch_records(&text);
        assert_eq!(recs.len(), 4);
        let pairs = pair_up(&runs, &truth, &recs, 5_000);
        let outcomes: Vec<_> = pairs.iter().map(|p| p.outcome.as_str()).collect();
        // b2 never launched (phone failed): no truth, and the early record matches nothing.
        assert_eq!(
            outcomes,
            ["true_flash", "false_positive", "true_clean", "no_truth"]
        );
        let g = grade(&pairs);
        assert_eq!(
            g[0],
            AppGrade {
                app: "calc".into(),
                runs: 2,
                true_flash: 1,
                true_clean: 1,
                ..Default::default()
            }
        );
        assert_eq!(g[1].false_positive, 1);
        assert_eq!(g[1].clean_incomplete, 1);
        assert_eq!(g[1].no_truth, 1);
        let l = labels(&pairs, &truth);
        assert_eq!(
            l.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(),
            ["fw-1", "fw-2", "fw-3"]
        );
        assert_eq!(l[0].kinds, vec!["misplaced"]);
        assert!(markdown(&g).contains("| calc | 2 | 1 | 0 | 0 | 0 | 1 | 0 | 0 | 0 |"));
    }

    #[test]
    fn a_miss_of_a_misplaced_only_flash_is_counted_apart() {
        // The helper gives every flash truth the kind `misplaced`.
        let runs = vec![run("a1", "calc", 1_000)];
        let truth: HashMap<String, Verdict> = [("a1".to_string(), verdict("flash", true))].into();
        let recs = read_watch_records(r#"{"key":"k","unix_ms":1500,"verdict":"clean"}"#);
        let g = grade(&pair_up(&runs, &truth, &recs, 5_000));
        assert_eq!((g[0].miss, g[0].miss_misplaced_only), (1, 1));
    }

    #[test]
    fn a_watch_that_could_not_judge_is_no_watch_not_a_miss() {
        let runs = vec![run("a1", "calc", 1_000)];
        let truth: HashMap<String, Verdict> = [("a1".to_string(), verdict("flash", true))].into();
        let recs = read_watch_records(r#"{"key":"k","unix_ms":1500,"verdict":"cannot_judge"}"#);
        assert_eq!(pair_up(&runs, &truth, &recs, 5_000)[0].outcome, "no_watch");
    }
}
