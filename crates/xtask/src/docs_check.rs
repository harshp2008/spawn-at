//! `docs-check-src`: checks the markdown of the site (`docs-site/src/content/docs`) and the
//! Starlight config before the site is built.
//!
//! It fails when: a page has no front matter or no non-empty `title`; a page repeats its title as
//! a `# ` heading (Starlight prints the title as the heading); a page has fewer than 2 lines of
//! body text; a page is not named in the sidebar of `astro.config.mjs` (the generated CLI
//! reference and the mirrored `project/` pages are covered by an `autogenerate` entry instead);
//! one of the four environment pages is
//! missing; a hand-written page has no `## Sources` list; a link ends in `.md` (Starlight serves
//! no such file; links are `/spawn-at/<slug>/`); the config does not set
//! `markdown.smartypants: false`; or any page contains text that must not be published (AI
//! attribution, `TODO`, `TBD`, `lorem`, an absolute home-directory path, the owner's first name).
//! The one string allowed to contain that name is the extension identifier `spawn-at@harsh.local`
//! (`ALLOWED`). It also checks the `<!-- site: ... -->` comments above tables (see
//! `directive_problems`); the mirrored `project/` pages carry the comments of `docs/`, so the
//! sources of `docs/` are checked through them. A table cell of more than `MAX_CELL_CHARS`
//! (1200) characters of text fails too (see `long_cell_problems`), on every page except the
//! `experiments/` pages, which are evidence. An image reference fails when its file is missing
//! from `docs-site/public/img/`, has no alt text or points to another site (see `docs_images`);
//! the run then prints how many images there are, how many are placeholders and how many bytes
//! the folder holds.

use std::fs;
use std::path::{Path, PathBuf};

use crate::docs_cli::sidebar_autogenerates;
use crate::docs_images;
use crate::docs_warn;

/// Pages every build must have, relative to the content folder.
pub const ENVIRONMENT_PAGES: [&str; 4] = [
    "environments/gnome-wayland.md",
    "environments/sway.md",
    "environments/x11-xwayland.md",
    "environments/unsupported-desktops.md",
];

/// Text that must not appear in any page: (needle, whole word only, reason). Matching ignores case.
const FORBIDDEN: [(&str, bool, &str); 14] = [
    ("co-authored-by", false, "AI attribution trailer"),
    ("generated with", false, "AI attribution line"),
    ("claude.ai", false, "AI session link"),
    ("anthropic.com", false, "AI vendor link"),
    ("noreply@anthropic", false, "AI attribution address"),
    ("session_0", false, "AI session id"),
    ("todo", true, "unfinished marker"),
    ("tbd", true, "unfinished marker"),
    ("lorem", true, "placeholder text"),
    ("/home/", false, "absolute path under /home"),
    ("/users/", false, "absolute path under /Users"),
    ("\\users\\", false, "absolute Windows user path"),
    ("harsh", true, "the owner's name"),
    ("🤖", false, "AI attribution marker"),
];

/// Splits a page into its front-matter text and the body after it. `None` if the page does not
/// start with a `---` line or the block is never closed by another `---` line.
pub fn split_front_matter(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix("---\n")?;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    None
}

/// The value of the top-level `title:` key of a front-matter block, without surrounding quotes.
/// Empty when the key is missing or has no value.
pub fn front_matter_title(front: &str) -> String {
    for line in front.lines() {
        if let Some(value) = line.strip_prefix("title:") {
            return value
                .trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .to_string();
        }
    }
    String::new()
}

/// Non-blank lines that are not headings.
fn body_lines(text: &str) -> usize {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .count()
}

/// Lines of `body` outside code fences, with their 1-based numbers (counted from the body).
pub(crate) fn prose_lines(body: &str) -> Vec<(usize, &str)> {
    let mut in_fence = false;
    let mut out = Vec::new();
    for (i, line) in body.lines().enumerate() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            in_fence = !in_fence;
        } else if !in_fence {
            out.push((i + 1, line));
        }
    }
    out
}

/// True if the body has a line `# ...` (a level-1 heading) outside code fences.
pub fn has_h1(body: &str) -> bool {
    prose_lines(body).iter().any(|(_, l)| l.starts_with("# "))
}

/// Link targets in `body` (outside code fences) that end in `.md`, with or without a `#fragment`.
/// The book this site replaces linked pages that way; Starlight does not serve those files.
pub fn md_links(body: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (_, line) in prose_lines(body) {
        let mut rest = line;
        while let Some(i) = rest.find("](") {
            let after = &rest[i + 2..];
            let Some(end) = after.find(')') else { break };
            let target = &after[..end];
            let path = target.split('#').next().unwrap_or("");
            if path.ends_with(".md") && !target.contains("://") {
                found.push(target.to_string());
            }
            rest = &after[end..];
        }
    }
    found
}

/// True if `hay` holds `needle` (ASCII or not) ignoring case; with `whole_word` the characters on
/// both sides must not be letters or digits.
pub fn contains_text(hay: &str, needle: &str, whole_word: bool) -> bool {
    let hay = hay.to_lowercase();
    let needle = needle.to_lowercase();
    let mut from = 0;
    while let Some(i) = hay[from..].find(&needle) {
        let start = from + i;
        let end = start + needle.len();
        if !whole_word {
            return true;
        }
        let before = hay[..start].chars().next_back();
        let after = hay[end..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if edge(before) && edge(after) {
            return true;
        }
        from = start + needle.len().max(1);
    }
    false
}

/// Strings that contain a forbidden word but are published on purpose. Only the exact text is
/// allowed: `spawn-at@harsh.local` is the identifier of the GNOME Shell extension, so the Files
/// and paths page has to name it. Every other `harsh` still fails.
const ALLOWED: [&str; 1] = ["spawn-at@harsh.local"];

/// `text` with each allowed string replaced by a space. An occurrence counts only when it is
/// not part of a longer word (the characters on both sides are not letters or digits), so
/// `xspawn-at@harsh.local` or `spawn-at@harsh.localhost` are left as they are and still fail.
fn without_allowed(text: &str) -> String {
    let mut out = text.to_string();
    for allowed in ALLOWED {
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        let mut before: Option<char> = None;
        while let Some(i) = rest.find(allowed) {
            let end = i + allowed.len();
            let prev = rest[..i].chars().next_back().or(before);
            let next = rest[end..].chars().next();
            let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            if edge(prev) && edge(next) {
                result.push_str(&rest[..i]);
                result.push(' ');
            } else {
                result.push_str(&rest[..end]);
            }
            before = rest[..end].chars().next_back();
            rest = &rest[end..];
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// Reasons the text may not be published; empty when it is clean.
pub fn forbidden_in(text: &str) -> Vec<String> {
    let text = without_allowed(text);
    FORBIDDEN
        .iter()
        .filter(|(needle, word, _)| contains_text(&text, needle, *word))
        .map(|(needle, _, why)| format!("contains `{needle}` ({why})"))
        .collect()
}

/// True if the page has a `## Sources` heading followed by at least one list item before the
/// next heading.
pub fn has_sources_list(text: &str) -> bool {
    let mut in_sources = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with('#') {
            if in_sources {
                return false;
            }
            in_sources = t.trim_start_matches('#').trim() == "Sources" && t.starts_with("## ");
        } else if in_sources && (t.starts_with("- ") || t.starts_with("* ")) {
            return true;
        }
    }
    false
}

/// Cells of one table row as GFM splits them: at every `|` that is not preceded by a backslash
/// (code spans do not protect a pipe), after dropping one leading and one trailing pipe.
fn split_cells(line: &str) -> Vec<&str> {
    let mut t = line.trim();
    t = t.strip_prefix('|').unwrap_or(t);
    if t.ends_with('|') && !t.ends_with("\\|") {
        t = &t[..t.len() - 1];
    }
    let bytes = t.as_bytes();
    let mut cells = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'|' => {
                cells.push(t[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    cells.push(t[start..].trim());
    cells
}

/// The column count if `header` and `delimiter` are the first two lines of a GFM table (a delimiter
/// row of `:?-+:?` cells with as many cells as the header row), else `None`.
fn table_columns(header: &str, delimiter: &str) -> Option<usize> {
    if !header.contains('|') || !delimiter.contains('-') {
        return None;
    }
    let cols = split_cells(header).len();
    let delim = split_cells(delimiter);
    let ok = delim.len() == cols
        && delim.iter().all(|c| {
            let c = c.strip_prefix(':').unwrap_or(c);
            let c = c.strip_suffix(':').unwrap_or(c);
            !c.is_empty() && c.bytes().all(|b| b == b'-')
        });
    ok.then_some(cols)
}

/// A table cell may have at most this many characters of text (link targets, tags and the marks
/// of code and emphasis not counted). A longer cell is a paragraph that wants a list after the
/// table; `experiments/` pages are evidence and are not checked.
pub const MAX_CELL_CHARS: usize = 1200;

/// Characters of text in a table cell: `\|` is one `|`, a link counts its text and not its target,
/// a tag and the marks `` ` `` and `*` count nothing.
fn cell_text_len(cell: &str) -> usize {
    let cell = cell.replace("\\|", "|");
    let mut text = String::with_capacity(cell.len());
    let mut rest = cell.as_str();
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            if let Some(end) = rest.find('>') {
                rest = &rest[end + 1..];
                continue;
            }
        }
        if c == ']' && rest[1..].starts_with('(') {
            if let Some(end) = rest.find(')') {
                rest = &rest[end + 1..];
                continue;
            }
        }
        if c != '`' && c != '*' && c != '[' {
            text.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    text.trim().chars().count()
}

/// Cells over `MAX_CELL_CHARS` characters of text in the tables of one page body, as (1-based line
/// in `body`, message with the table, the row key, the column and the length). Tables in code
/// fences are not tables.
pub fn long_cell_problems(body: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = body.lines().collect();
    let mut problems = Vec::new();
    let mut in_fence = false;
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
        }
        let is_table = !in_fence
            && lines
                .get(i + 1)
                .is_some_and(|d| table_columns(lines[i], d).is_some());
        if !is_table {
            i += 1;
            continue;
        }
        let header: Vec<String> = split_cells(lines[i])
            .iter()
            .map(|h| h.replace('`', ""))
            .collect();
        let mut j = i + 2;
        while j < lines.len() && lines[j].trim_start().starts_with('|') {
            let cells = split_cells(lines[j]);
            for (c, cell) in cells.iter().enumerate() {
                let len = cell_text_len(cell);
                if len > MAX_CELL_CHARS {
                    let key = row_label(cells[0]);
                    problems.push((
                        j + 1,
                        format!(
                            "table `{}`: the cell of row `{key}`, column `{}`, has {len} characters of text (at most {MAX_CELL_CHARS}); keep a short version in the cell and move the full text into a list after the table",
                            header.first().map(String::as_str).unwrap_or(""),
                            header.get(c).map(String::as_str).unwrap_or("?")
                        ),
                    ));
                }
            }
            j += 1;
        }
        i = j;
    }
    problems
}

/// The first cell of a row as a short label for a message: marks removed, at most 40 characters.
fn row_label(cell: &str) -> String {
    let plain: String = cell.chars().filter(|c| *c != '`' && *c != '*').collect();
    plain.chars().take(40).collect()
}

const DIRECTIVE_FORMS: &str =
    "use `site: records`, `site: records key=N`, `site: records style=steps`, `site: records style=cards`, `site: records style=titled` or `site: table`";

/// Problems with the `<!-- site: ... -->` comments of one page body, as (1-based line in `body`,
/// message). The comments choose how the site shows the table on the next line
/// (`docs-site/src/integrations/records.mjs` reads them from the built page): `site: records`,
/// `site: records key=N` (column N, counted from 1, is the key), `site: records style=steps`,
/// `style=cards` or `style=titled` (`key=N` and one style combine, each once) and `site: table`,
/// which takes no option. A
/// comment must be alone on its line, directly above a table; `records` needs at least 2 columns; N
/// must not be larger than the column count. That every key of a `style=steps` table starts with a
/// number is checked by the build, which reads the cells. Comments inside code fences and other
/// comments are ignored.
pub fn directive_problems(body: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = body.lines().collect();
    let mut problems = Vec::new();
    let mut in_fence = false;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let Some(inner) = t
            .trim_end()
            .strip_prefix("<!--")
            .and_then(|r| r.strip_suffix("-->"))
            .map(str::trim)
        else {
            continue;
        };
        if inner.split(|c: char| c == ':' || c.is_whitespace()).next() != Some("site") {
            continue;
        }
        let mut err = |msg: String| problems.push((i + 1, msg));
        let Some(rest) = inner.strip_prefix("site:") else {
            err(format!("`{inner}` needs a colon: {DIRECTIVE_FORMS}"));
            continue;
        };
        let mut words = rest.split_whitespace();
        let mode = words.next().unwrap_or("");
        if mode != "records" && mode != "table" {
            err(format!("unknown directive `{inner}` ({DIRECTIVE_FORMS})"));
            continue;
        }
        let mut key = None;
        let mut style_seen = false;
        let mut bad = false;
        for opt in words {
            if let Some(v) = opt.strip_prefix("key=") {
                if mode == "table" {
                    err("`site: table` takes no key".to_string());
                    bad = true;
                } else if key.is_some() {
                    err(format!("key given twice in `{inner}`"));
                    bad = true;
                } else {
                    match v.parse::<usize>() {
                        Ok(0) => {
                            err("key=0: the columns are numbered from 1".to_string());
                            bad = true;
                        }
                        Ok(n) => key = Some(n),
                        Err(_) => {
                            err(format!("key=`{v}` is not a whole number"));
                            bad = true;
                        }
                    }
                }
            } else if let Some(v) = opt.strip_prefix("style=") {
                if mode == "table" {
                    err("`site: table` takes no style".to_string());
                    bad = true;
                } else if !matches!(v, "steps" | "cards" | "titled") {
                    err(format!(
                        "unknown style `{v}` (style=steps, style=cards or style=titled)"
                    ));
                    bad = true;
                } else if style_seen {
                    err(format!("style given twice in `{inner}`"));
                    bad = true;
                }
                style_seen = true;
            } else {
                err(format!("unknown option `{opt}` in `{inner}`"));
                bad = true;
            }
        }
        if bad {
            continue;
        }
        let table = match (lines.get(i + 1), lines.get(i + 2)) {
            (Some(h), Some(d)) if !h.trim_start().starts_with("```") => table_columns(h, d),
            _ => None,
        };
        let Some(cols) = table else {
            err(format!(
                "`{inner}` must be on the line directly above a table"
            ));
            continue;
        };
        if mode == "records" && cols < 2 {
            err(format!(
                "`{inner}`: records need a table with at least 2 columns, this one has {cols}"
            ));
        } else if let Some(n) = key.filter(|&n| n > cols) {
            err(format!("key={n} but the table has {cols} columns"));
        }
    }
    problems
}

/// The sidebar name of a page file: `install.md` is `install`, `commands/index.md` is `commands`,
/// and the top-level `index.md` is `index`.
pub fn page_slug(rel: &str) -> String {
    let no_ext = rel.strip_suffix(".md").unwrap_or(rel);
    match no_ext.strip_suffix("/index") {
        Some(dir) => dir.to_string(),
        None => no_ext.to_string(),
    }
}

/// True if `config` names the page `slug` as a string, in `'single'` or `"double"` quotes. Text
/// search, not a JavaScript parse: `'install'` and `slug: 'commands'` both match.
pub fn sidebar_names(config: &str, slug: &str) -> bool {
    config.contains(&format!("'{slug}'")) || config.contains(&format!("\"{slug}\""))
}

/// True if the config turns smart punctuation off. Left on, markdown turns `--id` in prose into
/// an en dash.
pub fn disables_smartypants(config: &str) -> bool {
    config
        .lines()
        .any(|l| !l.trim_start().starts_with("//") && l.contains("smartypants: false"))
}

/// Adds every `.md` file under `dir`, subfolders included, to `out`.
pub(crate) fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            markdown_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
    Ok(())
}

/// A page generated from the binary (not hand-written, so it has no `Sources` list and the
/// sidebar reaches it through `autogenerate`).
fn is_generated(rel: &str) -> bool {
    rel.starts_with("reference/") && rel != "reference/index.md"
}

/// A page written by `docs-mirror` from a file of `docs/`. Unlike a generated reference page it
/// has a `## Sources` list (the mirror appends one) and every other rule applies; only the
/// sidebar-name rule is replaced by the `autogenerate` entry for the folder `project`.
fn is_mirrored(rel: &str) -> bool {
    (rel.starts_with("project/") && rel != "project/index.md") || rel.starts_with("release-notes/")
}

/// The folder whose `autogenerate` sidebar entry reaches the mirrored page `rel`: `release-notes`
/// for the release notes (every page of that folder is generated, `index.md` too), else `project`.
fn mirrored_folder(rel: &str) -> &'static str {
    if rel.starts_with("release-notes/") {
        "release-notes"
    } else {
        "project"
    }
}

/// The folder of the images, `public/img/` next to the sidebar config (`docs-site/`).
fn image_dir(config: &Path) -> PathBuf {
    config
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join("public/img")
}

/// All problems found under `docs` (the content folder) with the sidebar config at `config`,
/// one line each. Empty means the site source passes. Only the tests call it; `run` calls
/// `check_with_images`.
#[cfg(test)]
pub fn check(docs: &Path, config: &Path) -> Result<Vec<String>, String> {
    check_with_images(docs, config).map(|(problems, _)| problems)
}

/// `check`, and the report on the images folder (see `docs_images`).
pub fn check_with_images(
    docs: &Path,
    config: &Path,
) -> Result<(Vec<String>, docs_images::ImageReport), String> {
    let config_text = fs::read_to_string(config)
        .map_err(|e| format!("cannot read {}: {}", config.display(), e))?;
    let mut problems = Vec::new();
    let img_dir = image_dir(config);
    let mut used_images = std::collections::BTreeSet::new();

    if !disables_smartypants(&config_text) {
        problems.push(format!(
            "{}: `markdown: {{ smartypants: false }}` is not set, so `--id` in prose would be \
             rendered with an en dash",
            config.display()
        ));
    }
    if !sidebar_autogenerates(&config_text, "reference") {
        problems.push(format!(
            "{}: no `autogenerate: {{ directory: 'reference' }}` sidebar entry for the CLI reference",
            config.display()
        ));
    }
    for rel in ENVIRONMENT_PAGES {
        if !docs.join(rel).is_file() {
            problems.push(format!("{rel}: environment page does not exist"));
        }
    }

    let mut files = Vec::new();
    markdown_files(docs, &mut files)
        .map_err(|e| format!("cannot read {}: {}", docs.display(), e))?;
    files.sort();
    for file in files {
        let rel = file
            .strip_prefix(docs)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let text = fs::read_to_string(&file)
            .map_err(|e| format!("cannot read {}: {}", file.display(), e))?;
        for why in forbidden_in(&text) {
            problems.push(format!("{rel}: {why}"));
        }
        let Some((front, body)) = split_front_matter(&text) else {
            problems.push(format!(
                "{rel}: no front matter (a `---` block with `title:`)"
            ));
            continue;
        };
        if front_matter_title(front).is_empty() {
            problems.push(format!("{rel}: front matter has no `title`"));
        }
        if has_h1(body) {
            problems.push(format!(
                "{rel}: has a `# ` heading; Starlight prints the title as the heading"
            ));
        }
        if body_lines(body) < 2 {
            problems.push(format!(
                "{rel}: empty page (fewer than 2 lines of body text)"
            ));
        }
        // Lines of `body` are counted from the end of the front matter; the report uses page lines.
        let front_lines = text[..text.len() - body.len()].matches('\n').count();
        let origin = crate::docs_mirror::MIRRORED
            .iter()
            .find(|e| rel == format!("project/{}.md", e.slug))
            .map(|e| format!(" (generated from docs/{})", e.file))
            .unwrap_or_default();
        for (line, why) in directive_problems(body) {
            problems.push(format!("{rel}:{}{origin}: {why}", front_lines + line));
        }
        if !rel.starts_with("experiments/") {
            for (line, why) in long_cell_problems(body) {
                problems.push(format!("{rel}:{}{origin}: {why}", front_lines + line));
            }
        }
        for target in md_links(body) {
            problems.push(format!(
                "{rel}: link to `{target}` ends in .md; link to /spawn-at/<slug>/ instead"
            ));
        }
        let refs = docs_images::image_refs(&prose_lines(body));
        for (line, why) in docs_images::image_problems(&refs, &img_dir) {
            problems.push(format!("{rel}:{}{origin}: {why}", front_lines + line));
        }
        used_images.extend(docs_images::used_names(&refs));
        if !is_generated(&rel) {
            if !has_sources_list(body) {
                problems.push(format!("{rel}: no `## Sources` heading with a list"));
            }
            let covered =
                is_mirrored(&rel) && sidebar_autogenerates(&config_text, mirrored_folder(&rel));
            if !covered && !sidebar_names(&config_text, &page_slug(&rel)) {
                problems.push(format!(
                    "{rel}: page `{}` is not named in the sidebar of {}",
                    page_slug(&rel),
                    config.display()
                ));
            }
        }
    }
    let report = docs_images::image_report(&img_dir, &used_images)?;
    Ok((problems, report))
}

/// Entry point of `cargo xtask docs-check-src [DOCS_DIR] [--config FILE]` (defaults
/// `docs-site/src/content/docs` and `docs-site/astro.config.mjs`).
pub fn run(args: &[String]) -> Result<(), String> {
    let mut docs = PathBuf::from("docs-site/src/content/docs");
    let mut config = PathBuf::from("docs-site/astro.config.mjs");
    let mut full = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--config" => {
                config = PathBuf::from(it.next().ok_or("--config needs a value")?);
            }
            "--warnings-full" => full = true,
            other if !other.starts_with("--") => docs = PathBuf::from(other),
            other => return Err(format!("unknown option {other}")),
        }
    }
    let (problems, images) = check_with_images(&docs, &config)?;
    if problems.is_empty() {
        println!("==> site source OK ({})", docs.display());
        for line in docs_images::summary(&images, &image_dir(&config)) {
            println!("{line}");
        }
        // Warnings never change the result: a page that cannot be read is reported and skipped.
        match docs_warn::warnings(&docs) {
            Ok(found) => {
                let lines = docs_warn::summary_lines(&found, full);
                println!(
                    "==> readability warnings (do not fail the check): {} rules with findings",
                    lines
                        .iter()
                        .filter(|l| l.starts_with("    warning"))
                        .count()
                );
                for line in lines {
                    println!("{line}");
                }
            }
            Err(e) => println!("==> readability warnings skipped: {e}"),
        }
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests;
