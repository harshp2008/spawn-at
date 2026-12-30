//! Headless test verifying category schema, loader validation, and library coverage.

use spawn_at_verify::loader::{TestFilter, TestRegistry};
use spawn_at_verify::schema::{is_valid_category, TestDefinition, VALID_CATEGORIES};
use std::path::Path;

/// Scans all active test definitions in `verify/` directory and validates their category against `VALID_CATEGORIES`.
/// Asserts registry is non-empty and every discovered test belongs to a valid suite category.
/// Fails if a new test case TOML introduces an unclassified or misspelled category folder.
#[test]
fn test_every_active_case_has_valid_category() {
    let verify_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("verify");

    if !verify_path.exists() {
        return;
    }

    let registry = TestRegistry::load_from_dir(&verify_path).expect("failed to load verify dir");
    assert!(
        !registry.tests.is_empty(),
        "test registry must not be empty"
    );

    for test in &registry.tests {
        let cat = test.category();
        assert!(
            is_valid_category(cat),
            "Test '{}' has invalid category '{}'. Valid categories are: {:?}",
            test.id,
            cat,
            VALID_CATEGORIES
        );
    }
}

/// Deserializes a TOML spec lacking the mandatory `category` field and asserts serde returns an error naming "category".
/// Fails if `TestDefinition.category` is made optional or given a default value, allowing unclassified test files.
#[test]
fn test_missing_category_in_toml_is_deserialization_error() {
    let toml_missing_category = r#"
id = "placement/test-no-category"
title = "Missing category test"
description = "Should fail deserialization"
kind = "auto"
required = true

[action]
command = "spawn"
args = []

[expect]
exit_code = 0
"#;

    let res: Result<TestDefinition, _> = toml::from_str(toml_missing_category);
    assert!(
        res.is_err(),
        "TOML missing 'category' must fail deserialization"
    );
    let err = res.unwrap_err().to_string();
    assert!(
        err.contains("category"),
        "Error message should mention missing 'category': {}",
        err
    );
}

/// Parses a TOML spec with `category = "nonexistent-category-foo"` and asserts `is_valid_category` returns false.
/// Fails if `VALID_CATEGORIES` validation allows arbitrary string values instead of known suite directories.
#[test]
fn test_unknown_category_is_validation_error() {
    let toml_invalid_cat = r#"
id = "placement/test-invalid-cat"
category = "nonexistent-category-foo"
title = "Invalid category test"
description = "Should fail validation"
kind = "auto"
required = true

[action]
command = "spawn"
args = []

[expect]
exit_code = 0
"#;

    let parsed: TestDefinition = toml::from_str(toml_invalid_cat).expect("TOML parse succeeded");
    assert!(!is_valid_category(&parsed.category));
}

/// Queries `verify/` registry filtered by categories `placement`, `basics`, and `animation-and-cloak`.
/// Asserts each slice is non-empty and every returned test definition reports that category.
/// Fails if category filtering returns wrong category matches or empty results for standard suites.
#[test]
fn test_category_filtering_in_registry() {
    let verify_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("verify");

    if !verify_path.exists() {
        return;
    }

    let registry = TestRegistry::load_from_dir(&verify_path).expect("failed to load registry");

    // Filter by placement
    let placement_tests = registry
        .filter(&TestFilter {
            category_path: Some("placement".into()),
            ..Default::default()
        })
        .unwrap();
    assert!(!placement_tests.is_empty());
    for t in placement_tests {
        assert_eq!(t.category(), "placement");
    }

    // Filter by basics
    let basics_tests = registry
        .filter(&TestFilter {
            category_path: Some("basics".into()),
            ..Default::default()
        })
        .unwrap();
    assert!(!basics_tests.is_empty());
    for t in basics_tests {
        assert_eq!(t.category(), "basics");
    }

    // Filter by animation-and-cloak
    let cloak_tests = registry
        .filter(&TestFilter {
            category_path: Some("animation-and-cloak".into()),
            ..Default::default()
        })
        .unwrap();
    assert!(!cloak_tests.is_empty());
    for t in cloak_tests {
        assert_eq!(t.category(), "animation-and-cloak");
    }
}

/// The catalog has the nine hostile-app cells of `verify/hostile/` (each with a declared resize
/// outcome and exactly one hostile fixture flag), and 68 specs in all: the 36 earlier ones, these
/// nine, and the 23 version 2 specs of `queries/`, `transforms/`, `focus/` and `robustness/` (19
/// files, the anchor matrix expanding to five). The first 45 are pinned separately by
/// `catalog_golden_test`. Fails when a cell is added or removed without this count being updated.
#[test]
fn test_catalog_count_and_hostile_cells() {
    let verify_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("verify");
    let registry = TestRegistry::load_from_dir(&verify_path).expect("failed to load registry");
    assert_eq!(registry.tests.len(), 68, "catalog size");

    let hostile: Vec<_> = registry
        .tests
        .iter()
        .filter(|t| t.category() == "hostile")
        .collect();
    let mut ids: Vec<&str> = hostile.iter().map(|t| t.id.as_str()).collect();
    ids.sort();
    assert_eq!(
        ids,
        [
            "hostile/clamp-to-min",
            "hostile/default-equals-min",
            "hostile/grid-snap",
            "hostile/hung",
            "hostile/non-resizable",
            "hostile/refuse-grow",
            "hostile/restless",
            "hostile/slow-above-cap",
            "hostile/slow-below-cap",
        ]
    );
    let flags = [
        "--resize-delay-ms",
        "--min-size",
        "--max-size",
        "--resize-increment",
        "--fixed-size",
        "--stall-after-map-ms",
        "--flap-ms",
    ];
    for t in hostile {
        let resize = t
            .expect
            .resize
            .as_ref()
            .unwrap_or_else(|| panic!("{} has no [expect.resize]", t.id));
        assert!(
            ["reached", "adjusted", "timed-out", "skipped"].contains(&resize.outcome.as_str()),
            "{}: {}",
            t.id,
            resize.outcome
        );
        let args = &t.subject.as_ref().expect("subject").args;
        let used = args.iter().filter(|a| flags.contains(&a.as_str())).count();
        assert_eq!(used, 1, "{}: one hostile flag per cell", t.id);
        assert!(!t.required, "{}: hostile cells are not required", t.id);
    }
}
