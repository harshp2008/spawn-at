//! xtask: Internal developer and CI tooling for spawn-at.
//!
//! Provides `check-comment-only`, `check-doc-coverage`, `burn-cpu`, the documentation-site
//! commands (`docs-site`, `docs-cli-reference`, `docs-mirror`, `docs-dates`, `docs-check-src`,
//! `docs-check-html`) and the release checks of `release.yml` (`check-release-version`,
//! `check-release-notes`, `release-notes`) without
//! external dependencies.
//! `check-doc-coverage` with no paths gates `crates/spawn-at-verify/src` and only reports a count
//! for `tests/`.
//! `check-doc-coverage` combines a text scan with the compiler's `missing_docs` lint.

mod burn_cpu;
mod comment_only;
mod compiler_docs;
mod doc_coverage;
mod docs_check;
mod docs_cli;
mod docs_dates;
mod docs_html;
mod docs_images;
mod docs_mirror;
mod docs_site;
mod docs_warn;
mod release;

use std::env;
use std::process::exit;

/// Held by every unit test that starts a process. `docs_cli` writes a stand-in script and runs it;
/// a process forked by another test while the script is still open for writing makes that run fail
/// with "Text file busy". The lock keeps the write and the runs of one test apart from the forks
/// of the others, which are the `git` commands of `docs_dates`.
#[cfg(test)]
fn process_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn main() {
    let mut args = env::args().skip(1);
    let subcommand = match args.next() {
        Some(cmd) => cmd,
        None => {
            eprintln!("Usage: cargo xtask <subcommand> [args...]");
            eprintln!("Subcommands:");
            eprintln!("  check-comment-only <git-rev> [path]");
            eprintln!("  check-doc-coverage [path...]");
            eprintln!("  burn-cpu --threads N --seconds S");
            eprintln!(
                "  docs-site [--bin P] [--out DIR] [--clean-install] [--require-full-history]"
            );
            eprintln!("  docs-cli-reference [--bin P] [--out DIR] [--config FILE]");
            eprintln!("  docs-mirror [--docs DIR] [--out DIR] [--config FILE] [--notes-out DIR]");
            eprintln!("  docs-dates [--repo DIR] [--out FILE] [--require-full-history]");
            eprintln!("  docs-check-src [DOCS_DIR] [--config FILE] [--warnings-full]");
            eprintln!("  docs-check-html <site-dir> [--site-prefix P] [--generated-dir DIR]");
            eprintln!("  check-release-version [<tag>]");
            eprintln!("  check-release-notes [<tag>]");
            eprintln!("  release-notes <version> <out-file>");
            exit(1);
        }
    };

    match subcommand.as_str() {
        "check-comment-only" => {
            let base_commit = match args.next() {
                Some(rev) => rev,
                None => {
                    eprintln!("Usage: cargo xtask check-comment-only <git-rev> [path]");
                    exit(1);
                }
            };
            let target_path = args
                .next()
                .unwrap_or_else(|| "crates/spawn-at-verify".to_string());
            comment_only::run_check_comment_only(&base_commit, &target_path);
        }
        "check-doc-coverage" => {
            let paths: Vec<String> = args.collect();
            // Default: src/ is the gate; tests/ gets an informational count only.
            let (target_paths, informational) = if paths.is_empty() {
                (
                    vec!["crates/spawn-at-verify/src".to_string()],
                    vec!["crates/spawn-at-verify/tests".to_string()],
                )
            } else {
                (paths, Vec::new())
            };
            doc_coverage::run_check_doc_coverage(&target_paths, &informational);
        }
        "burn-cpu" => {
            let rest: Vec<String> = args.collect();
            burn_cpu::run_burn_cpu(&rest);
        }
        "docs-site" | "docs-cli-reference" | "docs-mirror" | "docs-dates" | "docs-check-src"
        | "docs-check-html" => {
            let rest: Vec<String> = args.collect();
            let result = match subcommand.as_str() {
                "docs-site" => docs_site::run(&rest),
                "docs-cli-reference" => docs_cli::run(&rest),
                "docs-mirror" => docs_mirror::run(&rest),
                "docs-dates" => docs_dates::run(&rest),
                "docs-check-src" => docs_check::run(&rest),
                _ => docs_html::run(&rest),
            };
            if let Err(message) = result {
                eprintln!("{} failed:\n{}", subcommand, message);
                exit(1);
            }
        }
        "check-release-version" | "check-release-notes" | "release-notes" => {
            let rest: Vec<String> = args.collect();
            let result = match subcommand.as_str() {
                "release-notes" => release::run_release_notes(&rest),
                "check-release-notes" => release::run_check_notes(&rest),
                _ => release::run_check_version(&rest),
            };
            if let Err(message) = result {
                eprintln!("{} failed:\n{}", subcommand, message);
                exit(1);
            }
        }
        other => {
            eprintln!("Unknown subcommand: {}", other);
            eprintln!(
                "Available subcommands: check-comment-only, check-doc-coverage, burn-cpu, \
                 docs-site, docs-cli-reference, docs-mirror, docs-dates, docs-check-src, \
                 docs-check-html, \
                 check-release-version, check-release-notes, release-notes"
            );
            exit(1);
        }
    }
}
