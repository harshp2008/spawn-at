//! Tests of the diagnostic messages: their exact text, their level and when each one is raised.

use super::*;
use spawn_at_core::geometry::{calculate_rect_from_placement, Anchor, Area, PlacementParams, Rect};

fn sample_workarea() -> Rect {
    Rect {
        x: 0,
        y: 40,
        width: 1920,
        height: 1040,
    }
}

#[test]
fn test_diagnostic_size_below_minimum() {
    let params = PlacementParams {
        anchor: Some(Anchor::BottomRight),
        size: Some((30, 20)),
        margin: 16,
        workarea: sample_workarea(),
        clamp: true,
        ..Default::default()
    };

    // Window placed at bottom right (1542, 934) expanded to minimum 362x130
    let actual = Rect {
        x: 1542,
        y: 934,
        width: 362,
        height: 130,
    };

    let diags = evaluate_placement_diagnostics(&params, actual, Some((362, 130)), true);
    assert_eq!(diags.len(), 1);
    match &diags[0] {
        Diagnostic::SizeRaisedToMinimum {
            requested,
            minimum,
            actual,
            placed_pos,
        } => {
            assert_eq!(*requested, (30, 20));
            assert_eq!(*minimum, Some((362, 130)));
            assert_eq!(*actual, (362, 130));
            assert_eq!(*placed_pos, (1542, 934));
        }
        other => panic!("Expected SizeRaisedToMinimum, got {:?}", other),
    }

    let msg = diags[0].format_message();
    assert!(msg.contains(
        "Requested size (30x20); window minimum is 362x130, placed at (1542, 934) [362x130]."
    ));
}

#[test]
fn test_diagnostic_size_raised_height_only() {
    let params = PlacementParams {
        size: Some((500, 400)),
        pos: Some((50, 50)),
        workarea: sample_workarea(),
        clamp: true,
        ..Default::default()
    };
    let actual = Rect {
        x: 50,
        y: 90,
        width: 500,
        height: 514,
    };
    let diags = evaluate_placement_diagnostics(&params, actual, None, false);
    assert_eq!(diags.len(), 1);
    let msg = diags[0].message_body();
    assert_eq!(
        msg,
        "Requested size (500x400); window minimum height is 514, placed at (50, 90) [500x514]."
    );
}

#[test]
fn test_diagnostic_size_raised_width_only() {
    let params = PlacementParams {
        size: Some((400, 500)),
        pos: Some((50, 50)),
        workarea: sample_workarea(),
        clamp: true,
        ..Default::default()
    };
    let actual = Rect {
        x: 50,
        y: 90,
        width: 514,
        height: 500,
    };
    let diags = evaluate_placement_diagnostics(&params, actual, None, false);
    assert_eq!(diags.len(), 1);
    let msg = diags[0].message_body();
    assert_eq!(
        msg,
        "Requested size (400x500); window minimum width is 514, placed at (50, 90) [514x500]."
    );
}

#[test]
fn test_diagnostic_size_raised_both() {
    let params = PlacementParams {
        size: Some((400, 400)),
        pos: Some((50, 50)),
        workarea: sample_workarea(),
        clamp: true,
        ..Default::default()
    };
    let actual = Rect {
        x: 50,
        y: 90,
        width: 500,
        height: 514,
    };
    let diags = evaluate_placement_diagnostics(&params, actual, None, false);
    assert_eq!(diags.len(), 1);
    let msg = diags[0].message_body();
    assert_eq!(
        msg,
        "Requested size (400x400); window minimum is 500x514, placed at (50, 90) [500x514]."
    );
}

#[test]
fn test_diagnostic_position_mismatch_clamped() {
    let params = PlacementParams {
        pos: Some((100, 1000)),
        size: Some((30, 30)),
        workarea: sample_workarea(),
        clamp: true,
        ..Default::default()
    };

    // Window clamped to (0, 40) at 1920x1040 (maximized)
    let actual = Rect {
        x: 0,
        y: 40,
        width: 1920,
        height: 1040,
    };

    let diags = evaluate_placement_diagnostics(&params, actual, None, false);
    assert_eq!(diags.len(), 1);
    match &diags[0] {
        Diagnostic::PositionNotReached {
            actual_pos,
            actual_size,
            expected_pos,
            requested_size,
            clamped_to_workarea,
            ..
        } => {
            assert_eq!(*actual_pos, (0, 40));
            assert_eq!(*actual_size, (1920, 1040));
            assert_eq!(*expected_pos, (0, 40));
            assert_eq!(*requested_size, Some((30, 30)));
            assert!(!*clamped_to_workarea);
        }
        other => panic!("Expected PositionNotReached, got {:?}", other),
    }

    assert_eq!(diags[0].level(), DiagnosticLevel::Warning);
    let msg = diags[0].format_message_with_capability(ColorCapability::Disabled);
    assert_eq!(
            msg,
            "[spawn-at] WARNING: Window mapped at (0, 40) [1920x1040] but expected position was (0, 40). Final size differs from the requested size (30x30); window was not positioned at target."
        );
}

#[test]
fn test_raised_size_clamped_pos_info_exact_text() {
    let params = PlacementParams {
        pos: Some((0, 0)),
        size: Some((20, 30)),
        area: Some(Area::Screen),
        workarea: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual = Rect {
        x: 16,
        y: 16,
        width: 338,
        height: 93,
    };
    let diags = evaluate_placement_diagnostics_for_action(&params, actual, None, true, false);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags[0].message_body(),
        "Requested (0, 0) on the screen; clamped to (16, 16)."
    );
    assert_eq!(
        diags[0].format_message_with_capability(ColorCapability::Disabled),
        "[spawn-at] INFO: Requested (0, 0) on the screen; clamped to (16, 16)."
    );
}

#[test]
fn test_workarea_clamped_pos_info_exact_text() {
    let params = PlacementParams {
        pos: Some((0, 0)),
        size: Some((20, 30)),
        area: Some(Area::Workarea),
        workarea: Rect {
            x: 0,
            y: 40,
            width: 1920,
            height: 1040,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual = Rect {
        x: 16,
        y: 56,
        width: 338,
        height: 93,
    };
    let diags = evaluate_placement_diagnostics_for_action(&params, actual, None, true, false);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags[0].message_body(),
        "Requested (0, 0) in the work area; clamped to (16, 16) [screen (16, 56)]."
    );
    assert_eq!(
            diags[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] INFO: Requested (0, 0) in the work area; clamped to (16, 16) [screen (16, 56)]."
        );
}

#[test]
fn test_raised_size_real_mismatch_warning_exact_text() {
    let params = PlacementParams {
        pos: Some((100, 1000)),
        size: Some((30, 30)),
        workarea: sample_workarea(),
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    // Maximized text editor mapped at (0, 40) [1920x1040] instead of clamped target
    let actual = Rect {
        x: 0,
        y: 40,
        width: 1920,
        height: 1040,
    };
    let diags = evaluate_placement_diagnostics_for_action(&params, actual, None, true, false);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].level(), DiagnosticLevel::Warning);
    assert_eq!(
            diags[0].message_body(),
            "Window mapped at (0, 40) [1920x1040] but expected position was (16, 56). Final size differs from the requested size (30x30); window was not positioned at target."
        );
    assert_eq!(
            diags[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] WARNING: Window mapped at (0, 40) [1920x1040] but expected position was (16, 56). Final size differs from the requested size (30x30); window was not positioned at target."
        );
}

#[test]
fn test_diagnostic_screen_area_clamped() {
    let diag = Diagnostic::PositionNotReached {
        actual_pos: (16, 16),
        actual_size: (367, 514),
        expected_pos: (100, 0),
        requested_size: Some((367, 514)),
        clamped_to_workarea: true,
        area: Some(Area::Screen),
        is_transform: false,
        workarea: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
    };
    let msg = diag.format_message();
    assert!(msg.contains("Requested (100, 0) on the screen; clamped to (16, 16)."));
}

#[test]
fn test_diagnostic_transform_position_not_reached_uses_window_at() {
    let diag = Diagnostic::PositionNotReached {
        actual_pos: (125, 175),
        actual_size: (600, 600),
        expected_pos: (836, 464),
        requested_size: None,
        clamped_to_workarea: false,
        area: Some(Area::Workarea),
        is_transform: true,
        workarea: sample_workarea(),
    };
    let msg = diag.message_body();
    assert_eq!(
            msg,
            "Window at (125, 175) [600x600] but expected position was (836, 464). Window was not positioned at target."
        );
    assert!(!msg.contains("mapped"));
}

#[test]
fn test_diagnostic_unbounded_compositor_adjustment() {
    let diag = Diagnostic::PositionNotReached {
        actual_pos: (-292, 100),
        actual_size: (367, 514),
        expected_pos: (-320, 100),
        requested_size: None,
        clamped_to_workarea: false,
        area: Some(Area::Unbounded),
        is_transform: true,
        workarea: Rect::default(),
    };
    assert_eq!(diag.level(), DiagnosticLevel::Info);
    let msg = diag.message_body();
    assert_eq!(
            msg,
            "Window at (-292, 100) [367x514]; compositor adjusted position from requested (-320, 100) to maintain visibility."
        );
}

#[test]
fn test_diagnostic_true_timeout() {
    let diag = Diagnostic::WindowNeverMapped {
        app_hint: "org.gnome.Terminal".into(),
        pid: 1234,
        timeout_ms: 2000,
    };
    let msg = diag.format_message();
    assert!(msg.contains("Timed out waiting for window to map"));
    assert!(msg.contains("org.gnome.Terminal"));
    assert!(msg.contains("PID: 1234"));
}

#[test]
fn test_diagnostic_reused_existing_window() {
    let diag = Diagnostic::ReusedExistingWindow {
        class: "gnome-text-editor".into(),
        title: "Text Editor".into(),
        pid: Some(5555),
    };
    let msg = diag.format_message();
    assert!(msg.contains("Application reused an existing window (PID: 5555)"));
}

#[test]
fn test_diagnostic_offscreen_unclamped() {
    let params = PlacementParams {
        pos: Some((-500, -200)),
        size: Some((800, 600)),
        workarea: sample_workarea(),
        clamp: false,
        ..Default::default()
    };

    let actual = Rect {
        x: -500,
        y: -160,
        width: 800,
        height: 600,
    };

    // When clamp is false and expected is (-500, -160)
    let expected = calculate_rect_from_placement(&params, actual.width, actual.height);
    assert_eq!(expected.x, -500);
    assert_eq!(expected.y, -160);

    // Position was reached at requested offscreen coordinates
    let diags = evaluate_placement_diagnostics(&params, actual, None, false);
    assert_eq!(diags.len(), 1);
    assert!(matches!(diags[0], Diagnostic::PlacedSuccess { .. }));
}

#[test]
fn test_spawn_and_transform_diagnostics_wording() {
    // Test exact wording for spawn (mapped) vs transform (transformed)
    let params = PlacementParams {
        anchor: Some(Anchor::Center),
        size: Some((800, 600)),
        workarea: sample_workarea(),
        clamp: true,
        ..Default::default()
    };

    let actual = Rect {
        x: 560,
        y: 260,
        width: 800,
        height: 600,
    };

    let diags_spawn =
        evaluate_placement_diagnostics_for_action(&params, actual, None, false, false);
    let diags_transform =
        evaluate_placement_diagnostics_for_action(&params, actual, None, false, true);

    assert_eq!(diags_spawn.len(), 1);
    assert_eq!(diags_transform.len(), 1);
    assert_eq!(diags_spawn[0].level(), DiagnosticLevel::Info);
    assert_eq!(diags_transform[0].level(), DiagnosticLevel::Info);

    // Spawn keeps original wording: "Window mapped..."
    assert_eq!(
            diags_spawn[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] INFO: Window mapped at final size (800x600), anchor center in workarea (origin 0, 40) -> screen position (560, 260)."
        );
    // Transform uses transform-fitting wording: "Window transformed..."
    assert_eq!(
            diags_transform[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] INFO: Window transformed at final size (800x600), anchor center in workarea (origin 0, 40) -> screen position (560, 260)."
        );
}

/// The success line for `params` with the window at `(x, y)` and size `(w, h)`.
fn success_line(params: &PlacementParams, x: i32, y: i32, w: u32, h: u32) -> String {
    let actual = Rect {
        x,
        y,
        width: w,
        height: h,
    };
    let diags = evaluate_placement_diagnostics(params, actual, None, false);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert!(
        matches!(diags[0], Diagnostic::PlacedSuccess { .. }),
        "{diags:?}"
    );
    diags[0].message_body()
}

/// `-o 100 100` on the default area: the line shows the offset, the area and its origin, and
/// the absolute result. The reported case was a "positioned at (100, 140)" line for `-o 100
/// 100`, which read like an off-by-40 bug; the 40 is the work area's top edge. The origin
/// printed is the work area's own y, so a different top bar changes the text, not the code.
#[test]
fn test_success_line_shows_offset_area_and_screen_position() {
    let params = PlacementParams {
        pos: Some((100, 100)),
        size: Some((814, 601)),
        area: Some(Area::Workarea),
        workarea: sample_workarea(),
        ..Default::default()
    };
    assert_eq!(
            success_line(&params, 100, 140, 814, 601),
            "Window mapped at final size (814x601), offset (100, 100) in workarea (origin 0, 40) -> screen position (100, 140)."
        );

    let params_top_bar_60 = PlacementParams {
        workarea: Rect {
            y: 60,
            height: 1020,
            ..sample_workarea()
        },
        ..params
    };
    assert_eq!(
            success_line(&params_top_bar_60, 100, 160, 814, 601),
            "Window mapped at final size (814x601), offset (100, 100) in workarea (origin 0, 60) -> screen position (100, 160)."
        );
}

/// `--area screen` on a second monitor at x=1920: the origin printed is that monitor's, and
/// the screen position is global (2020), not the offset. Catches printing the offset as the
/// result or the origin of the first monitor.
#[test]
fn test_success_line_for_screen_area_on_another_monitor() {
    let params = PlacementParams {
        pos: Some((100, 100)),
        area: Some(Area::Screen),
        workarea: Rect {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        },
        ..Default::default()
    };
    assert_eq!(
            success_line(&params, 2020, 100, 400, 300),
            "Window mapped at final size (400x300), offset (100, 100) in screen (origin 1920, 0) -> screen position (2020, 100)."
        );
}

/// With `--area unbounded` the offset is measured from the global (0, 0), so no origin is
/// printed (it would say "origin 0, 40" for a rectangle that is not used).
#[test]
fn test_success_line_for_unbounded_area_has_no_origin() {
    let params = PlacementParams {
        pos: Some((-300, 50)),
        area: Some(Area::Unbounded),
        workarea: sample_workarea(),
        clamp: false,
        ..Default::default()
    };
    assert_eq!(
            success_line(&params, -300, 50, 400, 300),
            "Window mapped at final size (400x300), offset (-300, 50) in unbounded -> screen position (-300, 50)."
        );
}

/// An anchor with an offset names both; a cursor anchor names no area, since it is measured
/// from the pointer; a request with only a size has no position to show. Margin is 0 so the
/// top-left anchor lands at the work area's corner plus the offset: (0 + 8, 40 + 8).
#[test]
fn test_success_line_for_anchor_cursor_and_size_only() {
    let anchored = PlacementParams {
        anchor: Some(Anchor::TopLeft),
        offset: Some((8, 8)),
        size: Some((400, 300)),
        workarea: sample_workarea(),
        ..Default::default()
    };
    assert_eq!(
            success_line(&anchored, 8, 48, 400, 300),
            "Window mapped at final size (400x300), anchor top-left, offset (8, 8) in workarea (origin 0, 40) -> screen position (8, 48)."
        );

    let cursor = PlacementParams {
        anchor: Some(Anchor::Cursor),
        cursor_pos: Some((500, 400)),
        size: Some((400, 300)),
        workarea: sample_workarea(),
        ..Default::default()
    };
    assert_eq!(
        success_line(&cursor, 500, 400, 400, 300),
        "Window mapped at final size (400x300), anchor cursor -> screen position (500, 400)."
    );

    let size_only = PlacementParams {
        size: Some((400, 300)),
        workarea: sample_workarea(),
        ..Default::default()
    };
    assert_eq!(
        success_line(&size_only, 700, 300, 400, 300),
        "Window mapped at final size (400x300), screen position (700, 300)."
    );
}

#[test]
fn test_clamped_explicit_pos_diagnostic_exact_text() {
    // Live-confirmed cases on host machine:
    // Window 367x514 on 1920x1040 at (0, 40) with margin 16.
    // 1. `transform --pos 0 0` lands at (16, 56)
    let params_0_0 = PlacementParams {
        pos: Some((0, 0)),
        size: Some((367, 514)),
        workarea: Rect {
            x: 0,
            y: 40,
            width: 1920,
            height: 1040,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual_0_0 = Rect {
        x: 16,
        y: 56,
        width: 367,
        height: 514,
    };
    let diags_0_0 =
        evaluate_placement_diagnostics_for_action(&params_0_0, actual_0_0, None, false, true);
    assert_eq!(diags_0_0.len(), 1);
    assert_eq!(diags_0_0[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags_0_0[0].message_body(),
        "Requested (0, 0) in the work area; clamped to (16, 16) [screen (16, 56)]."
    );
    assert_eq!(
            diags_0_0[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] INFO: Requested (0, 0) in the work area; clamped to (16, 16) [screen (16, 56)]."
        );

    // 2. `transform --pos 5000 5000` lands at (1537, 550)
    let params_5000 = PlacementParams {
        pos: Some((5000, 5000)),
        size: Some((367, 514)),
        workarea: Rect {
            x: 0,
            y: 40,
            width: 1920,
            height: 1040,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual_5000 = Rect {
        x: 1537,
        y: 550,
        width: 367,
        height: 514,
    };
    let diags_5000 =
        evaluate_placement_diagnostics_for_action(&params_5000, actual_5000, None, false, true);
    assert_eq!(diags_5000.len(), 1);
    assert_eq!(diags_5000[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags_5000[0].message_body(),
        "Requested (5000, 5000) in the work area; clamped to (1537, 510) [screen (1537, 550)]."
    );
    assert_eq!(
            diags_5000[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] INFO: Requested (5000, 5000) in the work area; clamped to (1537, 510) [screen (1537, 550)]."
        );
}

#[test]
fn test_anchor_placement_clamped_bounds_exact_text() {
    use spawn_at_core::geometry::Anchor;

    // 1. Cursor anchor with offset on work area (transform & spawn)
    let params_cursor_work = PlacementParams {
        anchor: Some(Anchor::Cursor),
        offset: Some((50, 50)),
        cursor_pos: Some((1568, 747)),
        size: Some((367, 514)),
        workarea: Rect {
            x: 0,
            y: 40,
            width: 1920,
            height: 1040,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual_cursor_work = Rect {
        x: 1537,
        y: 550,
        width: 367,
        height: 514,
    };
    // Transform
    let diags_cursor_transform = evaluate_placement_diagnostics_for_action(
        &params_cursor_work,
        actual_cursor_work,
        None,
        false,
        true,
    );
    assert_eq!(diags_cursor_transform.len(), 1);
    assert_eq!(diags_cursor_transform[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags_cursor_transform[0].message_body(),
        "Requested (1618, 757) in the work area; clamped to (1537, 510) [screen (1537, 550)]."
    );
    assert_eq!(
            diags_cursor_transform[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] INFO: Requested (1618, 757) in the work area; clamped to (1537, 510) [screen (1537, 550)]."
        );
    // Spawn
    let diags_cursor_spawn = evaluate_placement_diagnostics_for_action(
        &params_cursor_work,
        actual_cursor_work,
        None,
        false,
        false,
    );
    assert_eq!(diags_cursor_spawn.len(), 1);
    assert_eq!(diags_cursor_spawn[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags_cursor_spawn[0].message_body(),
        "Requested (1618, 757) in the work area; clamped to (1537, 510) [screen (1537, 550)]."
    );

    // 2. Cursor anchor with offset on screen area
    let params_cursor_screen = PlacementParams {
        anchor: Some(Anchor::Cursor),
        offset: Some((50, 50)),
        cursor_pos: Some((1568, 747)),
        size: Some((367, 514)),
        area: Some(Area::Screen),
        workarea: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual_cursor_screen = Rect {
        x: 1537,
        y: 550,
        width: 367,
        height: 514,
    };
    let diags_cursor_screen = evaluate_placement_diagnostics_for_action(
        &params_cursor_screen,
        actual_cursor_screen,
        None,
        false,
        true,
    );
    assert_eq!(diags_cursor_screen.len(), 1);
    assert_eq!(diags_cursor_screen[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags_cursor_screen[0].message_body(),
        "Requested (1618, 797) on the screen; clamped to (1537, 550)."
    );
    assert_eq!(
        diags_cursor_screen[0].format_message_with_capability(ColorCapability::Disabled),
        "[spawn-at] INFO: Requested (1618, 797) on the screen; clamped to (1537, 550)."
    );

    // 3. Screen anchor (TopRight) with offset on work area
    let params_topright = PlacementParams {
        anchor: Some(Anchor::TopRight),
        offset: Some((100, 0)),
        size: Some((367, 514)),
        workarea: Rect {
            x: 0,
            y: 40,
            width: 1920,
            height: 1040,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual_topright = Rect {
        x: 1537,
        y: 56,
        width: 367,
        height: 514,
    };
    let diags_topright = evaluate_placement_diagnostics_for_action(
        &params_topright,
        actual_topright,
        None,
        false,
        true,
    );
    assert_eq!(diags_topright.len(), 1);
    assert_eq!(diags_topright[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags_topright[0].message_body(),
        "Requested (1637, 16) in the work area; clamped to (1537, 16) [screen (1537, 56)]."
    );
    assert_eq!(
            diags_topright[0].format_message_with_capability(ColorCapability::Disabled),
            "[spawn-at] INFO: Requested (1637, 16) in the work area; clamped to (1537, 16) [screen (1537, 56)]."
        );

    // 4. Screen anchor (TopLeft) with negative offset on screen area
    let params_topleft = PlacementParams {
        anchor: Some(Anchor::TopLeft),
        offset: Some((-50, -50)),
        size: Some((367, 514)),
        area: Some(Area::Screen),
        workarea: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        margin: 16,
        clamp: true,
        ..Default::default()
    };
    let actual_topleft = Rect {
        x: 16,
        y: 16,
        width: 367,
        height: 514,
    };
    let diags_topleft = evaluate_placement_diagnostics_for_action(
        &params_topleft,
        actual_topleft,
        None,
        false,
        true,
    );
    assert_eq!(diags_topleft.len(), 1);
    assert_eq!(diags_topleft[0].level(), DiagnosticLevel::Info);
    assert_eq!(
        diags_topleft[0].message_body(),
        "Requested (-34, -34) on the screen; clamped to (16, 16)."
    );
    assert_eq!(
        diags_topleft[0].format_message_with_capability(ColorCapability::Disabled),
        "[spawn-at] INFO: Requested (-34, -34) on the screen; clamped to (16, 16)."
    );
}

#[test]
fn test_renderer_snapshot_color_on_exact_escapes() {
    // INFO: bold blue \x1b[1;34m
    let info_msg = format_message_with_capability(
        DiagnosticLevel::Info,
        "Requested size (30x20) is below toolkit minimums; window will expand.",
        ColorCapability::TrueColor,
    );
    assert_eq!(
            info_msg,
            "\x1b[1;34m[spawn-at] INFO:\x1b[0m Requested size (30x20) is below toolkit minimums; window will expand."
        );

    // WARNING (TrueColor): 24-bit orange \x1b[1;38;2;255;140;0m
    let warn_truecolor = format_message_with_capability(
        DiagnosticLevel::Warning,
        "Window is oversized (2000x1200); bottom and right margins ignored.",
        ColorCapability::TrueColor,
    );
    assert_eq!(
            warn_truecolor,
            "\x1b[1;38;2;255;140;0m[spawn-at] WARNING:\x1b[0m Window is oversized (2000x1200); bottom and right margins ignored."
        );

    // WARNING (256-color): 208 orange \x1b[1;38;5;208m
    let warn_256 = format_message_with_capability(
        DiagnosticLevel::Warning,
        "Window is oversized (2000x1200); bottom and right margins ignored.",
        ColorCapability::Color256,
    );
    assert_eq!(
            warn_256,
            "\x1b[1;38;5;208m[spawn-at] WARNING:\x1b[0m Window is oversized (2000x1200); bottom and right margins ignored."
        );

    // WARNING (Basic 16-color fallback): ANSI yellow \x1b[1;33m
    let warn_basic = format_message_with_capability(
        DiagnosticLevel::Warning,
        "Window is oversized (2000x1200); bottom and right margins ignored.",
        ColorCapability::Basic,
    );
    assert_eq!(
            warn_basic,
            "\x1b[1;33m[spawn-at] WARNING:\x1b[0m Window is oversized (2000x1200); bottom and right margins ignored."
        );

    // ERROR: bold red \x1b[1;31m
    let error_msg = format_message_with_capability(
        DiagnosticLevel::Error,
        "No active window matched criteria.",
        ColorCapability::TrueColor,
    );
    assert_eq!(
        error_msg,
        "\x1b[1;31m[spawn-at] ERROR:\x1b[0m No active window matched criteria."
    );
}

#[test]
fn test_renderer_snapshot_color_off() {
    let info_msg = format_message_with_capability(
        DiagnosticLevel::Info,
        "Requested size (30x20) is below toolkit minimums; window will expand.",
        ColorCapability::Disabled,
    );
    assert_eq!(
        info_msg,
        "[spawn-at] INFO: Requested size (30x20) is below toolkit minimums; window will expand."
    );

    let warn_msg = format_message_with_capability(
        DiagnosticLevel::Warning,
        "Window is oversized (2000x1200); bottom and right margins ignored.",
        ColorCapability::Disabled,
    );
    assert_eq!(
        warn_msg,
        "[spawn-at] WARNING: Window is oversized (2000x1200); bottom and right margins ignored."
    );

    let error_msg = format_message_with_capability(
        DiagnosticLevel::Error,
        "No active window matched criteria.",
        ColorCapability::Disabled,
    );
    assert_eq!(
        error_msg,
        "[spawn-at] ERROR: No active window matched criteria."
    );
}

#[test]
fn test_not_a_tty_disables_color() {
    assert_eq!(
        detect_color_capability_for_stream(false),
        ColorCapability::Disabled
    );
}

#[test]
fn test_no_color_environment_variable() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Test helper using custom stream capability logic
    let orig_no_color = std::env::var("NO_COLOR").ok();
    let orig_term = std::env::var("TERM").ok();

    std::env::set_var("NO_COLOR", "1");
    assert_eq!(
        detect_color_capability_for_stream(true),
        ColorCapability::Disabled
    );

    std::env::remove_var("NO_COLOR");
    std::env::set_var("TERM", "dumb");
    assert_eq!(
        detect_color_capability_for_stream(true),
        ColorCapability::Disabled
    );

    // Restore environment
    match orig_no_color {
        Some(v) => std::env::set_var("NO_COLOR", v),
        None => std::env::remove_var("NO_COLOR"),
    }
    match orig_term {
        Some(v) => std::env::set_var("TERM", v),
        None => std::env::remove_var("TERM"),
    }
}

#[test]
fn test_no_raw_spawn_at_prints_outside_renderer() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest_dir.join("src");
    let mut violations = Vec::new();

    fn check_dir(dir: &std::path::Path, violations: &mut Vec<String>) {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                check_dir(&path, violations);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                if path
                    .file_name()
                    .is_some_and(|name| name == "diagnostics.rs")
                {
                    continue;
                }
                let content = std::fs::read_to_string(&path).unwrap_or_default();
                for (line_idx, line) in content.lines().enumerate() {
                    let trimmed = line.trim();
                    // Ignore SPAWN_AT_DEBUG macro calls and definitions
                    if trimmed.starts_with("//")
                        || trimmed.contains("x11_debug!")
                        || trimmed.contains("SPAWN_AT_DEBUG")
                    {
                        continue;
                    }
                    if (trimmed.contains("eprintln!")
                        || trimmed.contains("println!")
                        || trimmed.contains("eprint!")
                        || trimmed.contains("print!"))
                        && trimmed.contains("[spawn-at]")
                    {
                        violations.push(format!(
                            "{}:{}: {}",
                            path.strip_prefix(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
                                .unwrap_or(&path)
                                .display(),
                            line_idx + 1,
                            trimmed
                        ));
                    }
                }
            }
        }
    }

    check_dir(&src_dir, &mut violations);
    assert!(
        violations.is_empty(),
        "Found raw '[spawn-at]' print calls outside src/diagnostics.rs:\n{}",
        violations.join("\n")
    );
}
