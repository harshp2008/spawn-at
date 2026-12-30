//! Tests of the docs source checks: forbidden words, front matter, table directives and links.

use super::*;

/// `todo` as a word is forbidden but `autodocs`/`mastodon` are not; `harsh` as a word is
/// forbidden but the repository owner's account name `harshp2008` is not.
#[test]
fn test_whole_word_matching() {
    assert!(contains_text("a TODO here", "todo", true));
    assert!(!contains_text("mastodon todos", "todo", true));
    assert!(contains_text("by Harsh.", "harsh", true));
    assert!(!contains_text(
        "github.com/harshp2008/spawn-at",
        "harsh",
        true
    ));
}

/// Each forbidden class is caught: attribution trailer, session link, TODO, lorem, an
/// absolute home path.
#[test]
fn test_forbidden_in_catches_each_class() {
    for bad in [
        "Co-Authored-By: Someone",
        "Generated with a tool",
        "see https://claude.ai/code/session_01",
        "TODO: write this",
        "Lorem ipsum",
        "/home/someone/project",
        "TBD",
    ] {
        assert!(!forbidden_in(bad).is_empty(), "not caught: {bad}");
    }
    assert!(forbidden_in("spawn-at spawn --anchor center gnome-calculator").is_empty());
}

/// The extension identifier `spawn-at@harsh.local` passes, alone, in prose, in code spans, in
/// a path and twice in a line; the name `harsh` anywhere else still fails, also next to the
/// identifier, and so do the identifier extended by letters or digits, other casing and a
/// look-alike. A failure of the first group means the Files and paths page cannot name the
/// extension; a failure of the second means the allowance leaks.
#[test]
fn test_extension_id_is_allowed_and_nothing_else_with_harsh() {
    for ok in [
            "spawn-at@harsh.local",
            "The id is `spawn-at@harsh.local`.",
            "~/.local/share/gnome-shell/extensions/spawn-at@harsh.local/",
            "gnome-extensions enable spawn-at@harsh.local, gnome-extensions disable spawn-at@harsh.local",
            "(spawn-at@harsh.local)",
        ] {
            assert!(forbidden_in(ok).is_empty(), "wrongly rejected: {ok}");
        }
    for bad in [
        "harsh",
        "by Harsh.",
        "spawn-at@harsh.local and harsh",
        "harsh and spawn-at@harsh.local",
        "xspawn-at@harsh.local",
        "spawn-at@harsh.localhost",
        "SPAWN-AT@HARSH.LOCAL",
        "spawn-at@harsh.example",
        "other@harsh.local",
        "/home/someone/spawn-at@harsh.local",
    ] {
        assert!(!forbidden_in(bad).is_empty(), "wrongly accepted: {bad}");
    }
}

/// A Sources list needs the `##` heading and at least one item; an empty heading, a deeper
/// heading, or items under another heading do not count.
#[test]
fn test_has_sources_list() {
    assert!(has_sources_list("# T\ntext\n## Sources\n\n- `README.md`\n"));
    assert!(!has_sources_list("# T\n## Sources\n\n## Next\n- item\n"));
    assert!(!has_sources_list("# T\n### Sources\n- item\n"));
    assert!(!has_sources_list("# T\n- item\n"));
}

/// Front matter is the block between the first two `---` lines; a page without the opening
/// line, or with a block that never closes, has none. The body starts after the closing line.
#[test]
fn test_split_front_matter() {
    let (front, body) = split_front_matter("---\ntitle: \"A\"\n---\n\nText\n").unwrap();
    assert_eq!(front, "title: \"A\"\n");
    assert_eq!(body, "\nText\n");
    assert!(split_front_matter("# A\n\nText\n").is_none());
    assert!(split_front_matter("---\ntitle: A\n\nText\n").is_none());
}

/// Quoted, single-quoted and bare titles read the same; a missing or empty `title` gives "".
#[test]
fn test_front_matter_title() {
    assert_eq!(front_matter_title("title: \"Install\"\n"), "Install");
    assert_eq!(front_matter_title("title: 'Install'\n"), "Install");
    assert_eq!(
        front_matter_title("sidebar:\n  label: X\ntitle: Install\n"),
        "Install"
    );
    assert_eq!(front_matter_title("title:\n"), "");
    assert_eq!(front_matter_title("description: x\n"), "");
}

/// A `# ` line is a duplicate title, but `## ` is not, and a `# comment` inside a code fence
/// (a shell comment) is not a heading.
#[test]
fn test_has_h1_ignores_fences_and_h2() {
    assert!(has_h1("Text\n# Title\n"));
    assert!(!has_h1("## Section\n```bash\n# comment\n```\n"));
}

/// Links ending in `.md` are found with and without a fragment; site links, external links
/// and `.md` text inside a code fence are not reported.
#[test]
fn test_md_links() {
    let body = "[a](findings.md) [b](../x/y.md#frag) [c](/spawn-at/findings/) \
                    [d](https://example.org/readme.md)\n```\n[e](hidden.md)\n```\n";
    assert_eq!(md_links(body), vec!["findings.md", "../x/y.md#frag"]);
}

const TABLE3: &str = "| a | b | c |\n| :-- | --: | :-: |\n| 1 | 2 | 3 |\n";

/// The three forms in the docs, with and without a blank line above, with spaces inside the
/// comment varied, on a 1-column table for `table`, and key = the last column, are accepted;
/// ordinary comments and a directive inside a code fence are not looked at.
#[test]
fn test_directives_valid_forms_pass() {
    for text in [
        "<!-- site: records -->",
        "<!--site:records-->",
        "<!-- site: records key=3 -->",
        "<!-- site:   records   key=1 -->",
        "<!-- site: table -->",
        "<!-- site: records style=steps -->",
        "<!-- site: records style=cards -->",
        "<!-- site: records style=titled -->",
        "<!-- site: records key=2 style=cards -->",
        "<!-- site: records key=2 style=titled -->",
        "<!-- site: records style=steps key=3 -->",
    ] {
        let body = format!("Text\n\n{text}\n{TABLE3}");
        assert!(directive_problems(&body).is_empty(), "{text}");
    }
    assert!(directive_problems("<!-- site: table -->\n| a |\n| - |\n| 1 |\n").is_empty());
    assert!(directive_problems("<!-- a note -->\n<!-- sitemap -->\ntext\n").is_empty());
    let fenced = "```\n<!-- site: bogus -->\n```\n";
    assert!(directive_problems(fenced).is_empty());
}

/// Each kind of mistake is reported once, with the 1-based line of the comment.
#[test]
fn test_directives_each_error() {
    let cases: [(&str, &str); 20] = [
        ("<!-- site: record -->", "unknown directive `site: record`"),
        ("<!-- site: -->", "unknown directive `site:`"),
        ("<!-- site records -->", "needs a colon"),
        (
            "<!-- site: records key=x -->",
            "key=`x` is not a whole number",
        ),
        (
            "<!-- site: records key=-1 -->",
            "key=`-1` is not a whole number",
        ),
        ("<!-- site: records key=0 -->", "numbered from 1"),
        (
            "<!-- site: records key=4 -->",
            "key=4 but the table has 3 columns",
        ),
        ("<!-- site: table key=2 -->", "`site: table` takes no key"),
        ("<!-- site: records wide -->", "unknown option `wide`"),
        (
            "<!-- site: records style=rail -->",
            "unknown style `rail` (style=steps, style=cards or style=titled)",
        ),
        (
            "<!-- site: records style= -->",
            "unknown style `` (style=steps, style=cards or style=titled)",
        ),
        (
            "<!-- site: records style=Titled -->",
            "unknown style `Titled` (style=steps, style=cards or style=titled)",
        ),
        (
            "<!-- site: table style=steps -->",
            "`site: table` takes no style",
        ),
        (
            "<!-- site: table style=titled -->",
            "`site: table` takes no style",
        ),
        (
            "<!-- site: records style=steps style=cards -->",
            "style given twice",
        ),
        (
            "<!-- site: records style=cards style=titled -->",
            "style given twice",
        ),
        (
            "<!-- site: records style=titled style=titled -->",
            "style given twice",
        ),
        (
            "<!-- site: records style=titled key=2 key=3 -->",
            "key given twice",
        ),
        ("<!-- site: records key=1 key=2 -->", "key given twice"),
        (
            "<!-- site: records style=steps key=2 key=3 -->",
            "key given twice",
        ),
    ];
    for (comment, expected) in cases {
        let body = format!("intro\n{comment}\n{TABLE3}");
        let found = directive_problems(&body);
        assert_eq!(found.len(), 1, "{comment}: {found:?}");
        assert_eq!(found[0].0, 2, "{comment}");
        assert!(found[0].1.contains(expected), "{comment}: {}", found[0].1);
    }
}

/// `style=` is a records option: both values pass in either order with `key=N`, a bad value is
/// reported once (and not also as a key problem), and on `site: table` it is an error whatever
/// its value, with or without a key beside it.
#[test]
fn test_directive_style_option() {
    for text in [
        "<!-- site: records style=steps key=2 -->",
        "<!-- site: records key=2 style=steps -->",
        "<!-- site: records key=3 style=cards -->",
        "<!-- site: records style=titled key=2 -->",
        "<!-- site: records key=3 style=titled -->",
    ] {
        let body = format!("{text}\n{TABLE3}");
        assert!(directive_problems(&body).is_empty(), "{text}");
    }
    for (text, expected) in [
        (
            "<!-- site: records key=2 style=Steps -->",
            "unknown style `Steps`",
        ),
        (
            "<!-- site: table style=cards -->",
            "`site: table` takes no style",
        ),
        (
            "<!-- site: table style=bogus -->",
            "`site: table` takes no style",
        ),
    ] {
        let found = directive_problems(&format!("{text}\n{TABLE3}"));
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert!(found[0].1.contains(expected), "{text}: {}", found[0].1);
    }
    let found = directive_problems(&format!("<!-- site: table key=2 style=cards -->\n{TABLE3}"));
    assert_eq!(found.len(), 2, "{found:?}");
}

/// The comment must be on the line right above the table header: a blank line, text, a
/// non-table line pair, a code fence or the end of the page after it is an error, and so is a
/// table whose delimiter row has another cell count than the header.
#[test]
fn test_directives_must_sit_above_a_table() {
    for body in [
        format!("<!-- site: records -->\n\n{TABLE3}"),
        "<!-- site: records -->\nplain text\nmore text\n".to_string(),
        "<!-- site: table -->\n```\n| a | b |\n| - | - |\n```\n".to_string(),
        "<!-- site: table -->".to_string(),
        "<!-- site: records -->\n| a | b |\n| - | - | - |\n".to_string(),
    ] {
        let found = directive_problems(&body);
        assert_eq!(found.len(), 1, "{body:?}: {found:?}");
        assert!(found[0].1.contains("directly above a table"), "{found:?}");
    }
}

/// `records` and `key` on a table with one column are errors, `table` is not; a pipe inside
/// code or escaped with a backslash does not add a column.
#[test]
fn test_directives_need_two_columns_for_records() {
    let one = "| a |\n| - |\n| 1 |\n";
    for text in ["<!-- site: records -->", "<!-- site: records key=1 -->"] {
        let found = directive_problems(&format!("{text}\n{one}"));
        assert_eq!(found.len(), 1, "{text}");
        assert!(found[0].1.contains("at least 2 columns"), "{found:?}");
    }
    let escaped = "<!-- site: records key=2 -->\n| `a\\|b` | c |\n| - | - |\n| 1 | 2 |\n";
    assert!(directive_problems(escaped).is_empty());
    let unescaped = "<!-- site: records key=3 -->\n| a | b |\n| - | - |\n";
    assert_eq!(directive_problems(unescaped).len(), 1);
}

/// GFM cell splitting: leading and trailing pipes are optional, `\|` stays in the cell, and
/// a pipe inside a code span still splits.
#[test]
fn test_split_cells() {
    assert_eq!(split_cells("| a | b |"), vec!["a", "b"]);
    assert_eq!(split_cells("a | b"), vec!["a", "b"]);
    assert_eq!(split_cells("| `x\\|y` | z |"), vec!["`x\\|y`", "z"]);
    assert_eq!(split_cells("| `x|y` | z |"), vec!["`x", "y`", "z"]);
    assert_eq!(split_cells("| a | |"), vec!["a", ""]);
}

/// `check` reports a directive error with the page line (the front matter counts) and, for a
/// mirrored page, the `docs/` file the page comes from.
#[test]
fn test_check_reports_directive_errors_with_origin() {
    let body = format!("---\ntitle: \"P\"\n---\n\nText\n<!-- site: records key=9 -->\n{TABLE3}\n## Sources\n\n- [s](https://example.org/x)\n");
    let mut files: Vec<(&str, &str)> = vec![
        ("index.md", GOOD_PAGE),
        ("project/design-platforms.md", body.as_str()),
    ];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("directive-origin", &files);
    let mut names: Vec<String> = vec!["index".to_string()];
    names.extend(env_slugs());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let with_project = format!(
        "{}\n{{ autogenerate: {{ directory: 'project' }} }}",
        config_for(&refs)
    );
    fs::write(&config, with_project).unwrap();
    let problems = check(&docs, &config).unwrap().join("\n");
    assert!(
        problems.contains(
            "project/design-platforms.md:6 (generated from docs/DESIGN_PLATFORMS.md): \
                 key=9 but the table has 3 columns"
        ),
        "{problems}"
    );
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

fn table_with_cell(n: usize) -> String {
    format!(
        "| Key | Text |\n| :-- | :-- |\n| `row one` | {} |\n",
        "x".repeat(n)
    )
}

/// A cell counts its text: a link counts its words and not its target, a tag and the marks of
/// code and emphasis count nothing, and `\|` is one character.
#[test]
fn test_cell_text_len_counts_text_only() {
    assert_eq!(cell_text_len("abc"), 3);
    assert_eq!(
        cell_text_len("[abc](https://example.org/a/very/long/target)"),
        3
    );
    assert_eq!(cell_text_len("`ab` **cd** <wbr>e"), 7); // "ab cd e"
    assert_eq!(cell_text_len("a\\|b"), 3);
    assert_eq!(cell_text_len("  padded  "), 6);
    assert_eq!(cell_text_len("é€漢"), 3);
}

/// A cell of 1200 characters passes and one of 1201 fails, naming the table, the row key, the
/// column header and the length; a cell in a second column and a second table are found too.
#[test]
fn test_long_cell_limit_is_1200_characters() {
    assert_eq!(MAX_CELL_CHARS, 1200);
    assert!(long_cell_problems(&table_with_cell(1200)).is_empty());
    let found = long_cell_problems(&format!("intro\n\n{}", table_with_cell(1201)));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 5, "the line of the row, counted from 1");
    for part in [
        "table `Key`",
        "row `row one`",
        "column `Text`",
        "has 1201 characters of text (at most 1200)",
        "list after the table",
    ] {
        assert!(found[0].1.contains(part), "{part}: {}", found[0].1);
    }
    let two = format!(
        "{}\n| Key | A | B |\n| - | - | - |\n| k | {} | short |\n| k2 | x | {} |\n",
        table_with_cell(10),
        "y".repeat(1300),
        "z".repeat(1500)
    );
    let found = long_cell_problems(&two);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].1.contains("column `A`") && found[1].1.contains("column `B`"));
}

/// A table inside a code fence, and lines with pipes that are not a table (no delimiter
/// row), are not looked at.
#[test]
fn test_long_cells_ignore_fences_and_non_tables() {
    let long = "x".repeat(1500);
    let fenced = format!("```\n| a | b |\n| - | - |\n| 1 | {long} |\n```\n");
    assert!(long_cell_problems(&fenced).is_empty());
    let not_table = format!("| a | b |\n| 1 | {long} |\n");
    assert!(long_cell_problems(&not_table).is_empty());
    let tilde = format!("~~~\n{}~~~\n", table_with_cell(1500));
    assert!(long_cell_problems(&tilde).is_empty());
}

/// `check` reports a long cell with the page line and, for a mirrored page, the `docs/` file; the
/// same cell on an `experiments/` page (evidence) is not reported.
#[test]
fn test_check_reports_long_cells_but_not_on_experiments() {
    let page = |table: &str| {
        format!("---\ntitle: \"P\"\n---\n\nText\n\n{table}\n## Sources\n\n- [s](https://example.org/x)\n")
    };
    let long = page(&table_with_cell(1300));
    let mut files: Vec<(&str, &str)> = vec![
        ("index.md", GOOD_PAGE),
        ("project/test-plan.md", long.as_str()),
        ("experiments/6-99-x.md", long.as_str()),
    ];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("long-cells", &files);
    let mut names: Vec<String> = vec!["index".to_string()];
    names.extend(env_slugs());
    names.push("experiments/6-99-x".to_string());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let with_project = format!(
        "{}\n{{ autogenerate: {{ directory: 'project' }} }}",
        config_for(&refs)
    );
    fs::write(&config, with_project).unwrap();
    let problems = check(&docs, &config).unwrap().join("\n");
    assert!(
        problems.contains("project/test-plan.md:9 (generated from docs/TEST_PLAN.md): table `Key`"),
        "{problems}"
    );
    assert!(
        problems.contains("has 1300 characters of text"),
        "{problems}"
    );
    assert!(!problems.contains("experiments/6-99-x.md"), "{problems}");
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

/// The real mirrored documents have no cell over the limit (the same check as `check` on the
/// generated pages, so a long cell fails `cargo test` and not only the site build).
#[test]
fn test_real_docs_have_no_cell_over_the_limit() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    for entry in &crate::docs_mirror::MIRRORED {
        let text = fs::read_to_string(docs.join(entry.file)).unwrap();
        let found = long_cell_problems(&text);
        assert!(found.is_empty(), "docs/{}: {found:?}", entry.file);
    }
}

/// Every directive in the real `docs/` files, as written into the mirrored pages, is valid.
/// A typo in a comment would otherwise only show as a table that is not converted.
#[test]
fn test_real_docs_directives_are_valid() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    for entry in &crate::docs_mirror::MIRRORED {
        let text = fs::read_to_string(docs.join(entry.file)).unwrap();
        let page = crate::docs_mirror::render(entry, &text).unwrap();
        let (_, body) = split_front_matter(&page).unwrap();
        let found = directive_problems(body);
        assert!(found.is_empty(), "docs/{}: {found:?}", entry.file);
    }
}

/// File names map to the name the sidebar uses: folder index pages take the folder name.
#[test]
fn test_page_slug() {
    assert_eq!(page_slug("install.md"), "install");
    assert_eq!(page_slug("commands/index.md"), "commands");
    assert_eq!(page_slug("environments/sway.md"), "environments/sway");
    assert_eq!(page_slug("index.md"), "index");
}

/// A slug counts as named only as a whole quoted string: `'commands'` does not satisfy
/// `commands/spawn`, and an unquoted mention in a comment does not count.
#[test]
fn test_sidebar_names() {
    let config = "items: ['install', { slug: \"commands\", label: 'Overview' }, 'commands/spawn']";
    assert!(sidebar_names(config, "install"));
    assert!(sidebar_names(config, "commands"));
    assert!(sidebar_names(config, "commands/spawn"));
    assert!(!sidebar_names(config, "commands/query"));
    assert!(!sidebar_names("// install\n", "install"));
}

/// `smartypants: false` passes; leaving it out, `true`, or only a comment that mentions it
/// fails. This is the setting that stops `--id` in prose from becoming an en dash.
#[test]
fn test_disables_smartypants() {
    assert!(disables_smartypants("markdown: { smartypants: false },"));
    assert!(!disables_smartypants("markdown: { smartypants: true },"));
    assert!(!disables_smartypants("export default {};"));
    assert!(!disables_smartypants("  // smartypants: false\n"));
}

const GOOD_PAGE: &str =
    "---\ntitle: \"P\"\n---\n\nSome real text.\nMore text.\n\n## Sources\n\n- `README.md`\n";

fn site(tag: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("xtask-docs-check-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&dir);
    for (rel, text) in files {
        let path = dir.join("docs").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    (dir.join("docs"), dir.join("astro.config.mjs"))
}

fn config_for(pages: &[&str]) -> String {
    let names: Vec<String> = pages.iter().map(|p| format!("'{p}'")).collect();
    format!(
            "markdown: {{ smartypants: false }},\nitems: [{}, {{ autogenerate: {{ directory: 'reference' }} }}]",
            names.join(", ")
        )
}

fn env_slugs() -> Vec<String> {
    ENVIRONMENT_PAGES.iter().map(|p| page_slug(p)).collect()
}

/// A complete small site passes with no problems.
#[test]
fn test_check_passes_a_complete_site() {
    let mut files: Vec<(&str, &str)> = vec![("index.md", GOOD_PAGE)];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("complete", &files);
    let mut names: Vec<String> = vec!["index".to_string()];
    names.extend(env_slugs());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    fs::write(&config, config_for(&refs)).unwrap();
    assert_eq!(check(&docs, &config).unwrap(), Vec::<String>::new());
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

/// A missing environment page, a page without front matter, a page with an H1, an empty
/// page, a `.md` link, a page without Sources, a page missing from the sidebar and a page
/// with a forbidden word each produce their own problem line.
#[test]
fn test_check_reports_each_kind_of_problem() {
    let mut files: Vec<(&str, &str)> = vec![
        ("index.md", "---\ntitle: \"I\"\n---\n"),
        ("nofront.md", "# Plain\n\nText\nMore\n"),
        ("h1.md", "---\ntitle: \"H\"\n---\n\n# H\n\nText\nMore\n"),
        (
            "link.md",
            "---\ntitle: \"L\"\n---\n\nsee [x](findings.md)\nMore\n",
        ),
        ("stray.md", "---\ntitle: \"S\"\n---\n\nTODO later\nMore\n"),
        ("untitled.md", "---\ndescription: d\n---\n\nText\nMore\n"),
    ];
    for p in &ENVIRONMENT_PAGES[..3] {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("problems", &files);
    fs::write(&config, config_for(&["index", "h1", "link", "stray"])).unwrap();
    let problems = check(&docs, &config).unwrap().join("\n");
    for expected in [
        "unsupported-desktops.md: environment page does not exist",
        "index.md: empty page",
        "index.md: no `## Sources`",
        "nofront.md: no front matter",
        "h1.md: has a `# ` heading",
        "link.md: link to `findings.md` ends in .md",
        "stray.md: contains `todo`",
        "untitled.md: front matter has no `title`",
        "untitled.md: page `untitled` is not named in the sidebar",
    ] {
        assert!(
            problems.contains(expected),
            "missing `{expected}` in:\n{problems}"
        );
    }
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

/// A config without `smartypants: false` or without the reference `autogenerate` entry fails
/// even when every page is fine.
#[test]
fn test_check_reports_config_problems() {
    let mut files: Vec<(&str, &str)> = vec![("index.md", GOOD_PAGE)];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("config", &files);
    fs::write(&config, "items: ['index']").unwrap();
    let problems = check(&docs, &config).unwrap().join("\n");
    assert!(problems.contains("smartypants: false"), "{problems}");
    assert!(problems.contains("autogenerate"), "{problems}");
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

/// Generated reference pages are exempt from the Sources rule and the sidebar-name rule
/// (the sidebar autogenerates them) but not from the word rules.
#[test]
fn test_generated_pages_are_exempt_from_sources_only() {
    assert!(is_generated("reference/spawn-at-spawn.md"));
    assert!(!is_generated("reference/index.md"));
    assert!(!is_generated("environments/sway.md"));
}

/// Only `project/<page>.md` counts as mirrored; the hand-written `project/index.md` and the
/// generated reference pages do not.
#[test]
fn test_is_mirrored() {
    assert!(is_mirrored("project/test-plan.md"));
    assert!(!is_mirrored("project/index.md"));
    assert!(!is_mirrored("reference/spawn-at-spawn.md"));
    assert!(!is_mirrored("install.md"));
}

/// A mirrored page needs no sidebar entry of its own when the config autogenerates the
/// `project` folder, and fails the sidebar rule when it does not.
#[test]
fn test_mirrored_page_is_covered_by_the_project_autogenerate_entry() {
    let mut files: Vec<(&str, &str)> =
        vec![("index.md", GOOD_PAGE), ("project/test-plan.md", GOOD_PAGE)];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("mirrored-sidebar", &files);
    let mut names: Vec<String> = vec!["index".to_string()];
    names.extend(env_slugs());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();

    fs::write(&config, config_for(&refs)).unwrap();
    let problems = check(&docs, &config).unwrap().join("\n");
    assert!(
        problems.contains("project/test-plan.md: page `project/test-plan` is not named"),
        "{problems}"
    );

    let with_project = format!(
        "{}\n{{ autogenerate: {{ directory: 'project' }} }}",
        config_for(&refs)
    );
    fs::write(&config, with_project).unwrap();
    assert_eq!(check(&docs, &config).unwrap(), Vec::<String>::new());
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

/// The `autogenerate` exemption covers the sidebar rule only: a mirrored page with a `# `
/// heading, a `.md` link, no Sources list or forbidden text still fails.
#[test]
fn test_mirrored_page_still_obeys_every_other_rule() {
    let bad = "---\ntitle: \"P\"\n---\n\n# P\n\nSee [x](CONFIG.md)\nTODO\n";
    let mut files: Vec<(&str, &str)> = vec![("index.md", GOOD_PAGE), ("project/bad.md", bad)];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("mirrored-rules", &files);
    let mut names: Vec<String> = vec!["index".to_string()];
    names.extend(env_slugs());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let with_project = format!(
        "{}\n{{ autogenerate: {{ directory: 'project' }} }}",
        config_for(&refs)
    );
    fs::write(&config, with_project).unwrap();
    let problems = check(&docs, &config).unwrap().join("\n");
    for expected in [
        "project/bad.md: has a `# ` heading",
        "project/bad.md: link to `CONFIG.md` ends in .md",
        "project/bad.md: no `## Sources`",
        "project/bad.md: contains `todo`",
    ] {
        assert!(
            problems.contains(expected),
            "missing `{expected}` in:\n{problems}"
        );
    }
    assert!(!problems.contains("not named in the sidebar"), "{problems}");
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

/// A generated page with front matter and body passes without a Sources list or a sidebar
/// entry of its own.
#[test]
fn test_check_accepts_generated_page_without_sources_or_sidebar_entry() {
    let mut files: Vec<(&str, &str)> = vec![
        ("index.md", GOOD_PAGE),
        (
            "reference/spawn-at-spawn.md",
            "---\ntitle: \"spawn-at spawn\"\n---\n\nGenerated text.\nMore.\n",
        ),
    ];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("generated", &files);
    let mut names: Vec<String> = vec!["index".to_string()];
    names.extend(env_slugs());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    fs::write(&config, config_for(&refs)).unwrap();
    assert_eq!(check(&docs, &config).unwrap(), Vec::<String>::new());
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}

/// An image in `public/img/` next to the config passes and is counted (one placeholder, one
/// real, one used); a missing file, an empty alt text and an address on another site each give
/// a problem with the page and line.
#[test]
fn test_check_reads_image_references_and_reports_the_folder() {
    let page = "---\ntitle: \"P\"\n---\n\nSome real text.\n\n\
                    ![A terminal in the corner](/spawn-at/img/ok.svg)\n\n\
                    ![](/spawn-at/img/ok.svg)\n\n\
                    ![Gone](/spawn-at/img/gone.webp)\n\n\
                    ![Far](https://example.org/a.png)\n\n\
                    The syntax `![alt](/spawn-at/img/not-an-image.svg)` in a code span is text.\n\n\
                    ## Sources\n\n- `README.md`\n";
    let mut files: Vec<(&str, &str)> = vec![("index.md", page)];
    for p in ENVIRONMENT_PAGES {
        files.push((p, GOOD_PAGE));
    }
    let (docs, config) = site("images", &files);
    let mut names: Vec<String> = vec!["index".to_string()];
    names.extend(env_slugs());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    fs::write(&config, config_for(&refs)).unwrap();
    let img = config.parent().unwrap().join("public/img");
    fs::create_dir_all(&img).unwrap();
    fs::write(img.join("ok.svg"), "<svg>Placeholder: a thing</svg>").unwrap();
    fs::write(img.join("real.webp"), "RIFF").unwrap();
    let (problems, report) = check_with_images(&docs, &config).unwrap();
    let problems = problems.join("\n");
    assert!(
        problems.contains("index.md:9: image `/spawn-at/img/ok.svg` has no alt text"),
        "{problems}"
    );
    assert!(
        problems.contains("index.md:11: image `gone.webp` does not exist"),
        "{problems}"
    );
    assert!(
        problems.contains("index.md:13: image `https://example.org/a.png` is on another site"),
        "{problems}"
    );
    assert!(!problems.contains("not-an-image"), "{problems}");
    assert_eq!(problems.lines().count(), 3, "{problems}");
    assert_eq!((report.files, report.placeholders, report.used), (2, 1, 1));
    assert_eq!(report.used_placeholders, 1);
    let _ = fs::remove_dir_all(docs.parent().unwrap());
}
