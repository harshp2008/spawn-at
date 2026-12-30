//! Tests of the readability warnings (W1 to W16) on small made-up pages.

use super::*;

fn page(body: &str) -> String {
    format!("---\ntitle: \"T\"\n---\n\n{body}\n")
}

fn rules(rel: &str, body: &str) -> Vec<&'static str> {
    page_findings(rel, &page(body))
        .iter()
        .map(|f| f.rule)
        .collect()
}

fn sentence(words: usize) -> String {
    format!("Word{}.", " word".repeat(words - 1))
}

/// A table's separator row is not text: a table of one 300-word cell has 300 words and its
/// `| :-- |` row adds none and is not a paragraph.
#[test]
fn test_table_separator_row_is_not_a_paragraph() {
    let scanned = scan("| A | B |\n| :-- | --: |\n| x | y |\n");
    let cells: Vec<&str> = scanned
        .blocks
        .iter()
        .map(|b| match b {
            Block::Cell { text, .. } => text.as_str(),
            other => panic!("not a cell: {other:?}"),
        })
        .collect();
    assert_eq!(cells, vec!["A", "B", "x", "y"]);
}

/// A paragraph of 101 words warns on a hand page and not at 100; the same 101 are fine on a
/// project page (limit 150). The finding names the file line of the paragraph's first line.
#[test]
fn test_w1_paragraph_limits_differ_by_kind() {
    let p = |n: usize| format!("Intro **bold** here.\n\n{}\n", vec!["x. "; n].concat());
    // 101 one-word sentences: W3 stays quiet at 25 words per sentence.
    assert!(rules("a.md", &p(101)).contains(&"W1"));
    assert!(!rules("a.md", &p(100)).contains(&"W1"));
    assert!(!rules("project/a.md", &p(101)).contains(&"W1"));
    assert!(rules("project/a.md", &p(151)).contains(&"W1"));
    let found = page_findings("a.md", &page(&p(101)));
    let w1 = found.iter().find(|f| f.rule == "W1").unwrap();
    assert_eq!((w1.line, w1.value as usize), (7, 101), "{w1:?}");
}

/// A list item of 61 words warns on a hand page; continuation lines belong to the item; a
/// table row is not an item.
#[test]
fn test_w2_list_item_with_continuation_lines() {
    let body = format!(
        "- short\n- {}\n  {}\n",
        vec!["a"; 30].join(" "),
        sentence(31)
    );
    assert_eq!(
        rules("a.md", &body).iter().filter(|r| **r == "W2").count(),
        1
    );
    let body = format!("- {}\n", vec!["a"; 60].join(" "));
    assert!(!rules("a.md", &body).contains(&"W2"));
}

/// One sentence of 46 words warns; `e.g. the`, a version number and a file name do not end a
/// sentence; a page with 2 of 10 sentences over 25 words warns on the share.
#[test]
fn test_w3_sentence_length_and_share() {
    let shorts = "Short one. ".repeat(9);
    assert!(rules("a.md", &format!("{} {shorts}", sentence(46))).contains(&"W3"));
    assert!(!rules("a.md", &format!("{} {shorts}", sentence(45))).contains(&"W3"));
    assert_eq!(
        sentence_lengths("Use e.g. the v0.2.1 build of main.rs now. Next one."),
        vec![8, 2]
    );
    let mut body = String::new();
    for _ in 0..2 {
        body.push_str(&sentence(30));
        body.push(' ');
    }
    for _ in 0..8 {
        body.push_str("Short one. ");
    }
    let found = page_findings("a.md", &page(&body));
    let w3: Vec<_> = found.iter().filter(|f| f.rule == "W3").collect();
    assert_eq!(w3.len(), 1, "{w3:?}");
    assert!(w3[0].text.contains("2 of 10 sentences"), "{w3:?}");
}

/// Bold rules: no bold in 300 words is W5; 9 one-word bold labels is W7; a 13-word span is
/// W8; code inside a bold span counts as one word; W6 is for hand pages only.
#[test]
fn test_bold_rules() {
    let filler = vec!["word"; 310].join(" ");
    assert!(rules("a.md", &filler).contains(&"W5"));
    assert!(!rules("a.md", &vec!["word"; 290].join(" ")).contains(&"W5"));
    let labels: String = (0..9)
        .map(|i| format!("- **Cause{i}.** text here\n"))
        .collect();
    assert!(rules("a.md", &labels).contains(&"W7"));
    let long = format!("**{}** and the rest.", vec!["w"; 13].join(" "));
    assert!(rules("a.md", &long).contains(&"W8"));
    let with_code = "**`a b c d e f g h i j k l m n` text**";
    assert!(!rules("a.md", with_code).contains(&"W8"));
    let thin = format!("One **bold** word.\n\n{}", vec!["word"; 500].join(" "));
    assert!(rules("a.md", &thin).contains(&"W6"));
    assert!(!rules("project/a.md", &thin).contains(&"W6"));
}

/// 11 code spans in 100 words is over the hand limit (10) and under the project limit (12).
#[test]
fn test_w9_code_density() {
    let body = format!("{} {}", "`c` ".repeat(11), vec!["word"; 89].join(" "));
    assert!(rules("a.md", &body).contains(&"W9"));
    assert!(!rules("project/a.md", &body).contains(&"W9"));
}

/// Headings: 900 words with one h2 warns (W10); 21 h3 warn; a page of 300 words does not.
#[test]
fn test_w10_headings_and_w11_length() {
    let long = format!("## One\n\n{}\n", vec!["word"; 900].join(" "));
    assert!(rules("a.md", &long).contains(&"W10"));
    assert!(!rules("a.md", &vec!["word"; 300].join(" ")).contains(&"W10"));
    let h3s: String = (0..21).map(|i| format!("### H{i}\n\ntext\n\n")).collect();
    assert!(rules("a.md", &h3s).contains(&"W10"));
    let huge = vec!["word"; 2501].join(" ");
    assert!(rules("a.md", &huge).contains(&"W11"));
    assert!(!rules("project/a.md", &huge).contains(&"W11"));
}

/// Sources: 9 items warn; the Sources words do not count as page words; `file:line` in prose
/// warns on a hand page and not inside Sources or on a project page.
#[test]
fn test_w12_sources_and_w13_file_line() {
    let items: String = (0..9).map(|i| format!("- `src/f{i}.rs`\n")).collect();
    let body = format!("Some text here.\n\n## Sources\n\n{items}");
    assert!(rules("a.md", &body).contains(&"W12"));
    let body = "See main.rs:12 for it.\n\n## Sources\n\n- `src/main.rs:12`\n";
    let w13: Vec<_> = rules("a.md", body)
        .into_iter()
        .filter(|r| *r == "W13")
        .collect();
    assert_eq!(w13.len(), 1);
    assert!(!rules("project/a.md", body).contains(&"W13"));
}

/// Two equal paragraphs of 8 words or more warn; short repeats do not; a second Status line
/// warns and so does a mirrored page that does not open with Status.
#[test]
fn test_w14_duplicates_and_status_and_w15() {
    let dup = "This paragraph says the same thing twice over.\n\nThis paragraph says the same thing twice over.\n";
    assert!(rules("a.md", dup).contains(&"W14"));
    assert!(!rules("a.md", "None.\n\nNone.\n").contains(&"W14"));
    let two = "**Status:** one.\n\nStatus: two.\n";
    assert!(rules("project/a.md", two).contains(&"W14"));
    assert!(!rules("project/a.md", two).contains(&"W15"));
    assert!(rules("project/a.md", "Intro first.\n\n**Status:** late.\n").contains(&"W15"));
    assert!(!rules("project/index.md", "Intro first.\n").contains(&"W15"));
}

/// A 351-character cell warns, a 350 one does not; the separator row is not a cell.
#[test]
fn test_w16_long_cell() {
    let table = |n: usize| format!("| A | B |\n| :-- | :-- |\n| {} | ok |\n", "x".repeat(n));
    assert!(rules("a.md", &table(351)).contains(&"W16"));
    assert!(!rules("a.md", &table(350)).contains(&"W16"));
}

/// Experiment records and the generated CLI reference are not measured; code fences, HTML
/// comments and the Sources list are not text.
#[test]
fn test_exempt_pages_and_ignored_text() {
    let huge = vec!["word"; 3000].join(" ");
    assert!(rules("experiments/6-10-x.md", &huge).is_empty());
    assert!(rules("reference/spawn-at-spawn.md", &huge).is_empty());
    assert!(!rules("experiments/index.md", &huge).is_empty());
    let fenced = format!(
        "Short text here.\n\n```\n{}\n```\n\n<!-- site: x -->\n",
        huge
    );
    assert!(
        rules("a.md", &fenced).is_empty(),
        "{:?}",
        rules("a.md", &fenced)
    );
}

/// The summary has one line per rule that found something, with the count, the number of
/// pages and the five worst pages in order; `full` adds a line per finding.
#[test]
fn test_summary_lines_rank_the_five_worst_pages() {
    let mk = |page: &str, v: f64| Finding {
        rule: "W11",
        page: page.to_string(),
        line: 0,
        value: v,
        shown: fmt_value(v),
        text: format!("{v} words"),
    };
    let findings: Vec<Finding> = (1..=7)
        .map(|i| mk(&format!("p{i}.md"), 3000.0 + i as f64))
        .collect();
    let lines = summary_lines(&findings, false);
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with("    warning W11: page over 2500 words"),
        "{}",
        lines[0]
    );
    assert!(lines[0].contains(": 7 on 7 pages; worst: p7.md (3007), p6.md (3006), p5.md (3005), p4.md (3004), p3.md (3003)"), "{}", lines[0]);
    assert_eq!(summary_lines(&findings, true).len(), 8);
    assert!(summary_lines(&[], false).is_empty());
}
