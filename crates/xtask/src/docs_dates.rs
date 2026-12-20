//! `docs-dates`: writes the dates that every documentation page shows, read from git.
//!
//! The output is `docs-site/src/generated/page-dates.json` (git ignores it), a map from page file
//! to its dates, which `docs-site/src/components/PageDates.astro` reads:
//!
//! ```json
//! { "history": "full", "pages": {
//!   "src/content/docs/install.md": { "created": "2026-10-16" },
//!   "src/content/docs/project/config.md": { "created": "2026-10-11", "updated": "2026-10-21" }
//! } }
//! ```
//!
//! - `created` is the author date of the oldest commit that added the file, following renames.
//! - `updated` is the committer date of the newest commit that touched it. It is written only for
//!   a generated page: Starlight's own `lastUpdated` finds the date of a page that git tracks, and
//!   finds nothing for a page that git ignores.
//! - A generated page has no history, so it takes its dates from the file its text comes from:
//!   `docs/<file>` for a mirrored page, `HELP_SOURCES` for a page of the CLI reference.
//! - All dates are UTC days, `YYYY-MM-DD`.
//!
//! In a shallow clone git reports the oldest commit it has as the one that added every file, so
//! the dates would be wrong without looking wrong. `history` is then `shallow` (or `none` when
//! there is no repository), `pages` is empty and the site shows no dates. With
//! `--require-full-history`, which CI passes, that is an error instead.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::docs_mirror;

/// The Astro project, relative to the repository. Page keys are relative to this folder, because
/// that is how Astro writes `entry.filePath`.
const SITE_DIR: &str = "docs-site";
/// The pages, relative to `SITE_DIR`.
const CONTENT_DIR: &str = "src/content/docs";
/// Where the map is written, relative to the repository.
const DEFAULT_OUT: &str = "docs-site/src/generated/page-dates.json";

/// The files that hold the text of `spawn-at ... --help` (clap takes it from their doc comments
/// and attributes), so the files a CLI reference page is made from. They are shared by all
/// commands: every reference page has the same two dates.
const HELP_SOURCES: [&str; 6] = [
    "src/cli/mod.rs",
    "src/cli/args.rs",
    "src/platform/mod.rs",
    "src/platform/linux/mod.rs",
    "src/platform/linux/gnome/args.rs",
    "src/update.rs",
];

/// How much history the repository has.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum History {
    /// Every commit is there, so the dates can be trusted.
    Full,
    /// A clone made with `--depth`, as `actions/checkout` does unless `fetch-depth: 0` is set.
    Shallow,
    /// Not a git repository, or git cannot be run.
    Missing,
}

impl History {
    /// The value of `history` in the map. The site shows dates only for `full`.
    fn name(self) -> &'static str {
        match self {
            History::Full => "full",
            History::Shallow => "shallow",
            History::Missing => "none",
        }
    }
}

/// The dates of one page in the map. `updated` is `None` for a page that git tracks.
#[derive(Debug, PartialEq, Clone)]
pub struct PageDates {
    pub created: String,
    pub updated: Option<String>,
}

/// `git -C repo`. A git hook runs its commands with these variables set to the hook's repository,
/// and they win over `-C`; without the removal, a test run from a hook would commit there.
fn git_in(repo: &Path) -> Command {
    let mut cmd = Command::new("git");
    for var in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        cmd.env_remove(var);
    }
    cmd.arg("-C").arg(repo);
    cmd
}

/// stdout of `git -C repo <args>`. Dates are printed in UTC, and signature lines are kept out of
/// the log even if the user's config turns them on.
fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = git_in(repo)
        .args(["-c", "log.showSignature=false"])
        .args(args)
        .env("TZ", "UTC")
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// How much history `repo` has.
pub fn history(repo: &Path) -> History {
    match git(repo, &["rev-parse", "--is-shallow-repository"]) {
        Ok(text) if text.trim() == "false" => History::Full,
        Ok(_) => History::Shallow,
        Err(_) => History::Missing,
    }
}

/// UTC day of the oldest commit that added `file`, following renames, or `None` when no commit
/// did (a new file that is not committed yet).
fn first_added(repo: &Path, file: &str) -> Result<Option<String>, String> {
    let log = git(
        repo,
        &[
            "log",
            "--follow",
            "--diff-filter=A",
            "--date=format-local:%Y-%m-%d",
            "--format=%ad",
            "--",
            file,
        ],
    )?;
    // `--format` leaves no blank lines; the days sort as text.
    Ok(log.lines().min().map(str::to_string))
}

/// UTC day of the newest commit that touched `file`, or `None` when there is none. The committer
/// date, as Starlight uses for the pages git tracks.
fn last_touched(repo: &Path, file: &str) -> Result<Option<String>, String> {
    let log = git(
        repo,
        &[
            "log",
            "--date=format-local:%Y-%m-%d",
            "--format=%cd",
            "--",
            file,
        ],
    )?;
    Ok(log.lines().max().map(str::to_string))
}

/// For a generated page, the files of the repository its text comes from; `None` for a page that
/// git tracks. `page` is relative to the content folder (`project/config.md`). `Err` when a page
/// in a generated folder has no source, or a source file does not exist.
fn generated_from(repo: &Path, page: &str) -> Result<Option<Vec<String>>, String> {
    let sources = if matches!(page, "reference/index.md" | "project/index.md") {
        return Ok(None);
    } else if page.starts_with("reference/") {
        HELP_SOURCES.iter().map(|f| f.to_string()).collect()
    } else if let Some(name) = page.strip_prefix("project/") {
        let file = docs_mirror::project_source(name.trim_end_matches(".md"))
            .ok_or_else(|| format!("{page}: no file of docs/ is mirrored to this page"))?;
        vec![format!("docs/{file}")]
    } else if let Some(name) = page.strip_prefix("release-notes/") {
        let file = docs_mirror::notes_source(&repo.join("docs"), name.trim_end_matches(".md"))
            .ok_or_else(|| format!("{page}: no file of docs/release-notes/ has this name"))?;
        vec![format!("docs/release-notes/{file}")]
    } else {
        return Ok(None);
    };
    for source in &sources {
        if !repo.join(source).is_file() {
            return Err(format!("{page}: its source {source} does not exist"));
        }
    }
    Ok(Some(sources))
}

/// The `.md` and `.mdx` files under `dir`, as `/`-separated paths relative to it, sorted.
fn page_files(dir: &Path) -> Result<Vec<String>, String> {
    let mut pages = Vec::new();
    let mut folders = vec![(dir.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = folders.pop() {
        let fail = |e| format!("cannot read {}: {e}", folder.display());
        for entry in fs::read_dir(&folder).map_err(fail)? {
            let path = entry.map_err(fail)?.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                folders.push((path.clone(), format!("{prefix}{name}/")));
            } else if name.ends_with(".md") || name.ends_with(".mdx") {
                pages.push(format!("{prefix}{name}"));
            }
        }
    }
    pages.sort();
    Ok(pages)
}

/// The dates of every page of `repo`, by page file relative to `docs-site/`, and the pages that
/// have none because their file is not committed yet. Needs full history.
pub fn collect(repo: &Path) -> Result<(BTreeMap<String, PageDates>, Vec<String>), String> {
    let mut map = BTreeMap::new();
    let mut undated = Vec::new();
    // Every reference page has the same sources, so each source is asked for once.
    let mut seen: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    for page in page_files(&repo.join(SITE_DIR).join(CONTENT_DIR))? {
        let key = format!("{CONTENT_DIR}/{page}");
        let Some(sources) = generated_from(repo, &page)? else {
            match first_added(repo, &format!("{SITE_DIR}/{key}"))? {
                Some(created) => {
                    let updated = None;
                    map.insert(key, PageDates { created, updated });
                }
                None => undated.push(key),
            }
            continue;
        };
        for source in &sources {
            if !seen.contains_key(source) {
                let dates = (first_added(repo, source)?, last_touched(repo, source)?);
                seen.insert(source.clone(), dates);
            }
        }
        let created = sources.iter().filter_map(|s| seen[s].0.clone()).min();
        let updated = sources.iter().filter_map(|s| seen[s].1.clone()).max();
        match created {
            Some(created) => {
                map.insert(key, PageDates { created, updated });
            }
            None => undated.push(key),
        }
    }
    Ok((map, undated))
}

/// `text` as a JSON string. Page paths and days hold no control characters.
fn json_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The map file, one page per line.
pub fn render(history: History, pages: &BTreeMap<String, PageDates>) -> String {
    let lines: Vec<String> = pages
        .iter()
        .map(|(page, dates)| {
            let updated = match &dates.updated {
                Some(day) => format!(", \"updated\": {}", json_string(day)),
                None => String::new(),
            };
            format!(
                "    {}: {{ \"created\": {}{updated} }}",
                json_string(page),
                json_string(&dates.created)
            )
        })
        .collect();
    let body = if lines.is_empty() {
        "{}".to_string()
    } else {
        format!("{{\n{}\n  }}", lines.join(",\n"))
    };
    format!(
        "{{\n  \"history\": {},\n  \"pages\": {body}\n}}\n",
        json_string(history.name())
    )
}

/// Writes the map for `repo` to `out` and returns the line to print. Without full history the map
/// has no pages, or, with `require_full_history`, nothing is written and the run fails.
pub fn generate(repo: &Path, out: &Path, require_full_history: bool) -> Result<String, String> {
    let found = history(repo);
    let (pages, message) = if found == History::Full {
        let (pages, undated) = collect(repo)?;
        let mut message = format!("==> wrote the dates of {} pages", pages.len());
        for page in undated {
            message.push_str(&format!("\n    no date, not committed yet: {page}"));
        }
        (pages, message)
    } else {
        let why = match found {
            History::Shallow => {
                "this is a shallow clone, so git does not know when files were added"
            }
            _ => "there is no git repository to read dates from",
        };
        if require_full_history {
            return Err(format!(
                "{why}. The pages would have no dates. In a workflow, set `fetch-depth: 0` on \
                 actions/checkout; in a clone, run `git fetch --unshallow`."
            ));
        }
        let message = format!("==> WARNING: {why}. The pages of this build show no dates.");
        (BTreeMap::new(), message)
    };
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::write(out, render(found, &pages))
        .map_err(|e| format!("cannot write {}: {e}", out.display()))?;
    Ok(message)
}

/// Entry point of `cargo xtask docs-dates [--repo DIR] [--out FILE] [--require-full-history]`.
/// The generated pages must be there already (`docs-cli-reference`, `docs-mirror`): the map covers
/// the page files it finds.
pub fn run(args: &[String]) -> Result<(), String> {
    let mut repo = PathBuf::from(".");
    let mut out = PathBuf::from(DEFAULT_OUT);
    let mut require_full_history = false;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if flag == "--require-full-history" {
            require_full_history = true;
            continue;
        }
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--repo" => repo = PathBuf::from(value),
            "--out" => out = PathBuf::from(value),
            other => return Err(format!("unknown option {other}")),
        }
    }
    println!("{}", generate(&repo, &out, require_full_history)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("xtask-docs-dates-{}-{}", std::process::id(), tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Runs git in `repo` with a fixed identity and both commit dates set to `date`, without the
    /// developer's own git config (it may sign commits).
    fn git_at(repo: &Path, date: &str, args: &[&str]) {
        let out = git_in(repo)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_DATE", date)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn write(repo: &Path, file: &str, text: &str) {
        let path = repo.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn commit(repo: &Path, date: &str) {
        git_at(repo, date, &["add", "-A"]);
        git_at(repo, date, &["commit", "-q", "-m", "change"]);
    }

    /// A repository with one commit per step, each on its own day:
    /// 01-01 (UTC) `old-name.md`, `docs/CONFIG.md`, a notes file and the help sources are added;
    /// 02-02 `old-name.md` is renamed to `install.md`;
    /// 03-03 `docs/CONFIG.md` and `src/update.rs` change;
    /// 04-04 the notes file changes.
    /// The generated pages are on disk and ignored by git, as in the real repository. The guard
    /// keeps these `git` processes apart from the tests of `docs_cli`; hold it for the whole test.
    fn sample_repo(tag: &str) -> (std::sync::MutexGuard<'static, ()>, PathBuf) {
        let guard = crate::process_lock();
        let repo = temp(tag);
        git_at(&repo, "2026-01-01T00:00:00Z", &["init", "-q"]);
        let pages = "docs-site/src/content/docs";
        write(
            &repo,
            ".gitignore",
            "/docs-site/src/content/docs/project/*\n/docs-site/src/content/docs/reference/*\n\
             /docs-site/src/content/docs/release-notes/\n",
        );
        write(&repo, &format!("{pages}/old-name.md"), "one\ntwo\nthree\n");
        write(&repo, "docs/CONFIG.md", "# Settings\n");
        write(&repo, "docs/release-notes/0.2.0-beta.1.md", "# Notes\n");
        for (i, file) in HELP_SOURCES.iter().enumerate() {
            write(&repo, file, &format!("// source {i}\n"));
        }
        // 01:00 on 2 January in India is still 1 January in UTC.
        commit(&repo, "2026-01-02T01:00:00+05:30");
        git_at(
            &repo,
            "2026-02-02T12:00:00Z",
            &[
                "mv",
                &format!("{pages}/old-name.md"),
                &format!("{pages}/install.md"),
            ],
        );
        commit(&repo, "2026-02-02T12:00:00Z");
        write(&repo, "docs/CONFIG.md", "# Settings\n\nMore.\n");
        write(&repo, "src/update.rs", "// changed\n");
        commit(&repo, "2026-03-03T12:00:00Z");
        write(&repo, "docs/release-notes/0.2.0-beta.1.md", "# Notes 2\n");
        commit(&repo, "2026-04-04T12:00:00Z");
        write(&repo, &format!("{pages}/project/config.md"), "generated\n");
        write(
            &repo,
            &format!("{pages}/release-notes/0-2-0-beta-1.md"),
            "generated\n",
        );
        write(
            &repo,
            &format!("{pages}/reference/spawn-at.md"),
            "generated\n",
        );
        (guard, repo)
    }

    fn dates(created: &str, updated: Option<&str>) -> PageDates {
        PageDates {
            created: created.to_string(),
            updated: updated.map(str::to_string),
        }
    }

    /// A page that was renamed keeps the day its first version was added, as a UTC day (the commit
    /// is dated 2 January in +05:30), and gets no `updated`, which is Starlight's to find.
    #[test]
    fn test_tracked_page_follows_renames_and_uses_utc() {
        let (_guard, repo) = sample_repo("tracked");
        let (pages, undated) = collect(&repo).unwrap();
        assert_eq!(
            pages["src/content/docs/install.md"],
            dates("2026-01-01", None)
        );
        assert!(undated.is_empty(), "{undated:?}");
        let _ = fs::remove_dir_all(&repo);
    }

    /// Generated pages are dated by their source: `docs/CONFIG.md` for `project/config.md`, the
    /// file with dots in its name for a release-notes page, and for a reference page the oldest
    /// and newest day over all the help sources (only `src/update.rs` changed on 3 March).
    #[test]
    fn test_generated_pages_take_the_dates_of_their_source() {
        let (_guard, repo) = sample_repo("generated");
        let (pages, _) = collect(&repo).unwrap();
        assert_eq!(
            pages["src/content/docs/project/config.md"],
            dates("2026-01-01", Some("2026-03-03"))
        );
        assert_eq!(
            pages["src/content/docs/release-notes/0-2-0-beta-1.md"],
            dates("2026-01-01", Some("2026-04-04"))
        );
        assert_eq!(
            pages["src/content/docs/reference/spawn-at.md"],
            dates("2026-01-01", Some("2026-03-03"))
        );
        let _ = fs::remove_dir_all(&repo);
    }

    /// A generated page whose source is gone stops the run instead of showing no date: a page with
    /// no entry in the mirror list, and a help source that was moved.
    #[test]
    fn test_generated_page_without_a_source_is_an_error() {
        let (_guard, repo) = sample_repo("no-source");
        assert!(generated_from(&repo, "project/nothing.md").is_err());
        fs::remove_file(repo.join("src/update.rs")).unwrap();
        let err = generated_from(&repo, "reference/spawn-at.md").unwrap_err();
        assert!(err.contains("src/update.rs"), "{err}");
        assert_eq!(generated_from(&repo, "project/index.md"), Ok(None));
        let _ = fs::remove_dir_all(&repo);
    }

    /// A page that is written but not committed has no date. It is named in the message and left
    /// out of the map; the other pages keep theirs.
    #[test]
    fn test_uncommitted_page_has_no_date() {
        let (_guard, repo) = sample_repo("uncommitted");
        write(&repo, "docs-site/src/content/docs/new.md", "new\n");
        let out = repo.join("map.json");
        let message = generate(&repo, &out, true).unwrap();
        assert!(message.contains("wrote the dates of 4 pages"), "{message}");
        assert!(message.contains("src/content/docs/new.md"), "{message}");
        assert!(!fs::read_to_string(&out).unwrap().contains("new.md"));
        let _ = fs::remove_dir_all(&repo);
    }

    /// In a clone made with `--depth 1` git says every file was added by the newest commit. No such
    /// date may reach the map; with `--require-full-history` the run fails and names the setting
    /// that fixes it.
    #[test]
    fn test_shallow_clone_writes_no_dates_or_fails() {
        let (_guard, repo) = sample_repo("shallow");
        let clone = temp("shallow-clone");
        let url = format!("file://{}", repo.display());
        git_at(&clone, "", &["clone", "-q", "--depth", "1", &url, "."]);
        assert_eq!(history(&clone), History::Shallow);
        assert_eq!(
            first_added(&clone, "docs/CONFIG.md").unwrap().as_deref(),
            Some("2026-04-04"),
            "the wrong date this guards against"
        );

        let out = clone.join("gen/map.json");
        let err = generate(&clone, &out, true).unwrap_err();
        assert!(err.contains("fetch-depth: 0"), "{err}");
        assert!(!out.exists());

        let message = generate(&clone, &out, false).unwrap();
        assert!(message.contains("WARNING"), "{message}");
        assert_eq!(
            fs::read_to_string(&out).unwrap(),
            "{\n  \"history\": \"shallow\",\n  \"pages\": {}\n}\n"
        );
        let _ = fs::remove_dir_all(&repo);
        let _ = fs::remove_dir_all(&clone);
    }

    /// A folder that is not a repository (a source archive) behaves like a shallow clone.
    #[test]
    fn test_no_repository_writes_no_dates() {
        let _guard = crate::process_lock();
        let dir = temp("no-repo");
        let out = dir.join("map.json");
        assert_eq!(history(&dir), History::Missing);
        assert!(generate(&dir, &out, true).is_err());
        generate(&dir, &out, false).unwrap();
        assert!(fs::read_to_string(&out)
            .unwrap()
            .contains("\"history\": \"none\""));
        let _ = fs::remove_dir_all(&dir);
    }

    /// The exact file the site reads: pages in order, `updated` only where there is one, and a
    /// quote in a file name escaped.
    #[test]
    fn test_render_is_json() {
        let mut pages = BTreeMap::new();
        pages.insert("b\"c.md".to_string(), dates("2026-01-01", None));
        pages.insert("a.md".to_string(), dates("2026-01-01", Some("2026-02-02")));
        assert_eq!(
            render(History::Full, &pages),
            "{\n  \"history\": \"full\",\n  \"pages\": {\n    \"a.md\": { \"created\": \
             \"2026-01-01\", \"updated\": \"2026-02-02\" },\n    \"b\\\"c.md\": { \"created\": \
             \"2026-01-01\" }\n  }\n}\n"
        );
    }
}
