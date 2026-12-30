//! Tests of the placement arithmetic: anchors, pivots, clamping, margins, areas and monitors.

use super::*;

#[test]
fn test_apply_anchor_center() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let (x, y) = apply_anchor(wa, 800, 600, Anchor::Center, 16);
    assert_eq!(x, (1920 - 800) / 2);
    assert_eq!(y, (1080 - 600) / 2);
}

#[test]
fn test_apply_anchor_corners() {
    let wa = Rect {
        x: 100,
        y: 50,
        width: 1920,
        height: 1080,
    };
    let margin = 20;
    let win_w = 400;
    let win_h = 300;

    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::TopLeft, margin),
        (120, 70)
    );
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::TopRight, margin),
        (100 + 1920 - 400 - 20, 70)
    );
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::BottomLeft, margin),
        (120, 50 + 1080 - 300 - 20)
    );
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::BottomRight, margin),
        (100 + 1920 - 400 - 20, 50 + 1080 - 300 - 20)
    );
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Top, margin),
        (100 + (1920 - 400) / 2, 70)
    );
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Bottom, margin),
        (100 + (1920 - 400) / 2, 50 + 1080 - 300 - 20)
    );
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Left, margin),
        (120, 50 + (1080 - 300) / 2)
    );
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Right, margin),
        (100 + 1920 - 400 - 20, 50 + (1080 - 300) / 2)
    );
}

#[test]
fn test_apply_pivot() {
    let target_x = 500;
    let target_y = 400;
    let win_w = 200;
    let win_h = 100;

    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::TopLeft),
        (500, 400)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::TopRight),
        (300, 400)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::BottomLeft),
        (500, 300)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::BottomRight),
        (300, 300)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::Center),
        (400, 350)
    );
}

#[test]
fn test_clamp_to_bounds_within() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let r = Rect {
        x: 100,
        y: 100,
        width: 500,
        height: 400,
    };
    let clamped = clamp_to_bounds(r, wa, 0, 0, 0, 0, 16);
    assert_eq!(clamped, r);
}

#[test]
fn test_clamp_to_bounds_outside() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let r = Rect {
        x: 2000,
        y: -50,
        width: 500,
        height: 400,
    };
    let clamped = clamp_to_bounds(r, wa, 0, 0, 0, 0, 16);
    assert_eq!(
        clamped,
        Rect {
            x: 1920 - 500 - 16,
            y: 16,
            width: 500,
            height: 400
        }
    );
}

#[test]
fn test_clamp_to_bounds_oversized() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1000,
        height: 800,
    };
    let r = Rect {
        x: 500,
        y: 500,
        width: 1200,
        height: 900,
    };
    let clamped = clamp_to_bounds(r, wa, 0, 0, 0, 0, 16);
    assert_eq!(
        clamped,
        Rect {
            x: 16,
            y: 16,
            width: 1200,
            height: 900
        }
    );
}

#[test]
fn test_resolve_workarea() {
    let wa1 = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let wa2 = Rect {
        x: 1920,
        y: 0,
        width: 2560,
        height: 1440,
    };
    let workareas = vec![wa1, wa2];

    assert_eq!(resolve_workarea(&workareas, (0, 0), "0").unwrap(), wa1);
    assert_eq!(resolve_workarea(&workareas, (0, 0), "1").unwrap(), wa2);
    assert_eq!(resolve_workarea(&workareas, (0, 0), "99").unwrap(), wa1);
    assert_eq!(
        resolve_workarea(&workareas, (0, 0), "primary").unwrap(),
        wa1
    );
    assert_eq!(
        resolve_workarea(&workareas, (500, 300), "cursor").unwrap(),
        wa1
    );
    assert_eq!(
        resolve_workarea(&workareas, (2200, 500), "cursor").unwrap(),
        wa2
    );
    assert_eq!(
        resolve_workarea(&workareas, (9999, 9999), "cursor").unwrap(),
        wa1
    );
}

#[test]
fn test_diagnostics_oversized() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let params = PlacementParams {
        size: Some((3000, 2000)),
        anchor: Some(Anchor::BottomRight),
        pivot: Some(Pivot::BottomRight),
        margin: 20,
        workarea: wa,
        ..Default::default()
    };
    let diags = check_geometry_diagnostics(&params);
    assert_eq!(
        diags,
        vec![GeometryDiagnostic::Oversized { w: 3000, h: 2000 }]
    );
}

#[test]
fn test_diagnostics_sub_minimum() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let params = PlacementParams {
        size: Some((30, 20)),
        anchor: Some(Anchor::BottomRight),
        pivot: Some(Pivot::BottomRight),
        margin: 20,
        workarea: wa,
        ..Default::default()
    };
    let diags = check_geometry_diagnostics(&params);
    assert_eq!(
        diags,
        vec![GeometryDiagnostic::SubMinimumSize { w: 30, h: 20 }]
    );
}

#[test]
fn test_diagnostics_repositioned() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let params = PlacementParams {
        size: Some((800, 600)),
        anchor: Some(Anchor::BottomRight),
        pivot: Some(Pivot::TopLeft),
        margin: 20,
        workarea: wa,
        ..Default::default()
    };
    let diags = check_geometry_diagnostics(&params);
    assert_eq!(
        diags,
        vec![GeometryDiagnostic::Repositioned {
            raw_x: 1900,
            raw_y: 1060,
            clamped_x: 1100,
            clamped_y: 460
        }]
    );
}

// ========================================================================
// Characterization Tests: Comprehensive Pure Geometry Engine Verification
// ========================================================================

#[test]
fn test_apply_anchor_all_variants_exhaustive() {
    let wa = Rect {
        x: 100,
        y: 200,
        width: 1920,
        height: 1080,
    };
    let (win_w, win_h) = (800, 600);
    let margin = 24;

    // Center
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Center, margin),
        (100 + (1920 - 800) / 2, 200 + (1080 - 600) / 2) // (660, 440)
    );

    // TopLeft
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::TopLeft, margin),
        (100 + 24, 200 + 24) // (124, 224)
    );

    // TopRight
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::TopRight, margin),
        (100 + 1920 - 800 - 24, 200 + 24) // (1196, 224)
    );

    // BottomLeft
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::BottomLeft, margin),
        (100 + 24, 200 + 1080 - 600 - 24) // (124, 656)
    );

    // BottomRight
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::BottomRight, margin),
        (100 + 1920 - 800 - 24, 200 + 1080 - 600 - 24) // (1196, 656)
    );

    // Top
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Top, margin),
        (100 + (1920 - 800) / 2, 200 + 24) // (660, 224)
    );

    // Bottom
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Bottom, margin),
        (100 + (1920 - 800) / 2, 200 + 1080 - 600 - 24) // (660, 656)
    );

    // Left
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Left, margin),
        (100 + 24, 200 + (1080 - 600) / 2) // (124, 440)
    );

    // Right
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Right, margin),
        (100 + 1920 - 800 - 24, 200 + (1080 - 600) / 2) // (1196, 440)
    );

    // Cursor fallback returns workarea origin without margin
    assert_eq!(
        apply_anchor(wa, win_w, win_h, Anchor::Cursor, margin),
        (100, 200)
    );
}

#[test]
fn test_apply_pivot_all_variants_exhaustive() {
    let (target_x, target_y) = (500, 400);
    let (win_w, win_h) = (200, 100);

    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::TopLeft),
        (500, 400)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::TopRight),
        (300, 400)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::BottomLeft),
        (500, 300)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::BottomRight),
        (300, 300)
    );
    assert_eq!(
        apply_pivot(target_x, target_y, win_w, win_h, Pivot::Center),
        (400, 350)
    );
}

#[test]
fn test_clamp_to_bounds_negative_and_oversized() {
    let bounds = Rect {
        x: -1920,
        y: 0,
        width: 1920,
        height: 1080,
    }; // Left monitor
    let normal_rect = Rect {
        x: -1000,
        y: 200,
        width: 500,
        height: 400,
    };

    // Inside bounds: untouched
    let clamped = clamp_to_bounds(normal_rect, bounds, 0, 0, 0, 0, 0);
    assert_eq!(clamped, normal_rect);

    // Overflow left: clamped to bounds.x (-1920)
    let overflow_left = Rect {
        x: -2500,
        y: 200,
        width: 500,
        height: 400,
    };
    let clamped_left = clamp_to_bounds(overflow_left, bounds, 0, 0, 0, 0, 10);
    assert_eq!(clamped_left.x, -1920 + 10);

    // Overflow right: clamped to bounds.x + width - win_w
    let overflow_right = Rect {
        x: 500,
        y: 200,
        width: 500,
        height: 400,
    };
    let clamped_right = clamp_to_bounds(overflow_right, bounds, 0, 0, 0, 0, 10);
    assert_eq!(clamped_right.x, -1920 + 1920 - 10 - 500); // -510

    // Window larger than workarea (2500px wide in 1920px monitor)
    let huge_rect = Rect {
        x: 0,
        y: 0,
        width: 2500,
        height: 1500,
    };
    let clamped_huge = clamp_to_bounds(huge_rect, bounds, 0, 0, 0, 0, 16);
    // max_x < min_x -> pins to min_x
    assert_eq!(clamped_huge.x, -1920 + 16);
    assert_eq!(clamped_huge.y, 16);
}

#[test]
fn test_resolve_workarea_multi_monitor_and_errors() {
    let monitors = vec![
        Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }, // Monitor 0: Primary
        Rect {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
        }, // Monitor 1: Right
        Rect {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        }, // Monitor 2: Left
    ];

    // Cursor resolution
    assert_eq!(
        resolve_workarea(&monitors, (100, 100), "cursor").unwrap(),
        monitors[0]
    );
    assert_eq!(
        resolve_workarea(&monitors, (2500, 500), "cursor").unwrap(),
        monitors[1]
    );
    assert_eq!(
        resolve_workarea(&monitors, (-500, 300), "cursor").unwrap(),
        monitors[2]
    );

    // Primary / Index resolution
    assert_eq!(
        resolve_workarea(&monitors, (0, 0), "primary").unwrap(),
        monitors[0]
    );
    assert_eq!(
        resolve_workarea(&monitors, (0, 0), "0").unwrap(),
        monitors[0]
    );
    assert_eq!(
        resolve_workarea(&monitors, (0, 0), "1").unwrap(),
        monitors[1]
    );
    assert_eq!(
        resolve_workarea(&monitors, (0, 0), "2").unwrap(),
        monitors[2]
    );

    // Out-of-bounds index falls back to primary monitor (monitors[0])
    assert_eq!(
        resolve_workarea(&monitors, (0, 0), "99").unwrap(),
        monitors[0]
    );
    // Unrecognized string falls back to primary monitor
    assert_eq!(
        resolve_workarea(&monitors, (0, 0), "invalid_spec").unwrap(),
        monitors[0]
    );
    // Empty monitor list returns Err
    assert!(resolve_workarea(&[], (0, 0), "primary").is_err());
}

#[test]
fn test_50_permutations_anchor_cross_pivot_matrix() {
    let wa = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let anchors = [
        Anchor::Center,
        Anchor::TopLeft,
        Anchor::TopRight,
        Anchor::BottomLeft,
        Anchor::BottomRight,
        Anchor::Top,
        Anchor::Bottom,
        Anchor::Left,
        Anchor::Right,
        Anchor::Cursor,
    ];
    let pivots = [
        Pivot::TopLeft,
        Pivot::TopRight,
        Pivot::BottomLeft,
        Pivot::BottomRight,
        Pivot::Center,
    ];

    let mut count = 0;
    for anchor in &anchors {
        for pivot in &pivots {
            let (ax, ay) = apply_anchor(wa, 800, 600, *anchor, 20);
            let (px, py) = apply_pivot(ax, ay, 800, 600, *pivot);
            assert!((-10000..=10000).contains(&px));
            assert!((-10000..=10000).contains(&py));
            count += 1;
        }
    }
    assert_eq!(count, 50);
}

#[test]
fn test_monitor_layout_compute_insets_and_schema() {
    let screen = LayoutRect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let workarea = LayoutRect {
        x: 0,
        y: 40,
        w: 1920,
        h: 1040,
    };
    let insets = MonitorInfo::compute_insets(Some(screen), Some(workarea)).unwrap();
    assert_eq!(
        insets,
        LayoutInsets {
            top: 40,
            right: 0,
            bottom: 0,
            left: 0,
        }
    );

    let layout = MonitorLayout {
        schema_version: 1,
        monitors: vec![MonitorInfo {
            index: 0,
            name: Some("DP-1".to_string()),
            primary: true,
            scale: Some(1.0),
            screen: Some(screen),
            workarea: Some(workarea),
            insets: Some(insets),
        }],
        note: None,
    };

    let json = serde_json::to_string(&layout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["schema_version"], 1);
    assert_eq!(parsed["monitors"][0]["index"], 0);
    assert_eq!(parsed["monitors"][0]["name"], "DP-1");
    assert_eq!(parsed["monitors"][0]["primary"], true);
    assert_eq!(parsed["monitors"][0]["scale"], 1.0);
    assert_eq!(parsed["monitors"][0]["screen"]["w"], 1920);
    assert_eq!(parsed["monitors"][0]["workarea"]["h"], 1040);
    assert_eq!(parsed["monitors"][0]["insets"]["top"], 40);
    assert!(parsed.get("note").is_none());
}

#[test]
fn test_new_matrix_and_cursor_default_pivot() {
    let wa = Rect {
        x: 0,
        y: 40,
        width: 1920,
        height: 1040,
    };
    let screen = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    // 1. -p without --anchor defaults to TopLeft pivot relative to workarea top-left (wa.x=0, wa.y=40)
    let params_pos = PlacementParams {
        pos: Some((200, 300)),
        size: Some((400, 300)),
        workarea: wa,
        clamp: true,
        ..Default::default()
    };
    let rect = calculate_rect_from_placement(&params_pos, 400, 300);
    assert_eq!(rect.x, 200);
    assert_eq!(rect.y, 340);

    // 2. -p with --pivot relative to workarea top-left
    let params_pos_pivot = PlacementParams {
        pos: Some((200, 300)),
        pivot: Some(Pivot::Center),
        size: Some((400, 300)),
        workarea: wa,
        clamp: false,
        ..Default::default()
    };
    let rect = calculate_rect_from_placement(&params_pos_pivot, 400, 300);
    assert_eq!(rect.x, 200 - 200); // 0
    assert_eq!(rect.y, 340 - 150); // 190

    // 3. --anchor without --pivot defaults to matching anchor
    let params_anchor_center = PlacementParams {
        anchor: Some(Anchor::Center),
        size: Some((400, 300)),
        workarea: wa,
        clamp: true,
        ..Default::default()
    };
    let rect = calculate_rect_from_placement(&params_anchor_center, 400, 300);
    assert_eq!(rect.x, (1920 - 400) / 2);
    assert_eq!(rect.y, 40 + (1040 - 300) / 2);

    // 4. --anchor cursor without --pivot defaults to TopLeft
    let params_cursor = PlacementParams {
        anchor: Some(Anchor::Cursor),
        cursor_pos: Some((500, 400)),
        size: Some((300, 200)),
        workarea: wa,
        clamp: false,
        ..Default::default()
    };
    let rect = calculate_rect_from_placement(&params_cursor, 300, 200);
    assert_eq!(rect.x, 500);
    assert_eq!(rect.y, 400);

    // 5. --anchor with offset
    let params_anchor_offset = PlacementParams {
        anchor: Some(Anchor::TopLeft),
        offset: Some((25, 35)),
        size: Some((300, 200)),
        margin: 10,
        workarea: wa,
        clamp: false,
        ..Default::default()
    };
    let rect = calculate_rect_from_placement(&params_anchor_offset, 300, 200);
    assert_eq!(rect.x, wa.x + 10 + 25);
    assert_eq!(rect.y, wa.y + 10 + 35);

    // 6. Area::Screen vs Area::Workarea vs Area::Unbounded
    let params_screen = PlacementParams {
        anchor: Some(Anchor::TopLeft),
        size: Some((300, 200)),
        margin: 16,
        area: Some(Area::Screen),
        workarea: screen,
        clamp: true,
        ..Default::default()
    };
    let rect_screen = calculate_rect_from_placement(&params_screen, 300, 200);
    assert_eq!(rect_screen.x, 16);
    assert_eq!(rect_screen.y, 16);

    let params_wa = PlacementParams {
        anchor: Some(Anchor::TopLeft),
        size: Some((300, 200)),
        margin: 16,
        area: Some(Area::Workarea),
        workarea: wa,
        clamp: true,
        ..Default::default()
    };
    let rect_wa = calculate_rect_from_placement(&params_wa, 300, 200);
    assert_eq!(rect_wa.x, 16);
    assert_eq!(rect_wa.y, 40 + 16);

    // Unbounded area: global coordinates, no margin, no clamp
    let params_unbounded = PlacementParams {
        pos: Some((700, 300)),
        size: Some((300, 200)),
        margin: 16,
        area: Some(Area::Unbounded),
        workarea: wa,
        clamp: true,
        ..Default::default()
    };
    let rect_unbounded = calculate_rect_from_placement(&params_unbounded, 300, 200);
    assert_eq!(rect_unbounded.x, 700);
    assert_eq!(rect_unbounded.y, 300);

    // 7. Odd sizes (e.g. 501x333) with Center anchor
    let params_odd = PlacementParams {
        anchor: Some(Anchor::Center),
        size: Some((501, 333)),
        workarea: wa,
        clamp: true,
        ..Default::default()
    };
    let rect_odd = calculate_rect_from_placement(&params_odd, 501, 333);
    assert_eq!(rect_odd.x, (1920 - 501) / 2);
    assert_eq!(rect_odd.y, 40 + (1040 - 333) / 2);
}

#[test]
fn test_resolve_monitor_from_layout_two_monitors_primary_not_index_zero() {
    let layout = MonitorLayout {
        schema_version: 1,
        monitors: vec![
            MonitorInfo {
                index: 0,
                name: Some("DP-1".into()),
                primary: false,
                scale: Some(1.0),
                screen: Some(LayoutRect {
                    x: 0,
                    y: 0,
                    w: 1920,
                    h: 1080,
                }),
                workarea: Some(LayoutRect {
                    x: 0,
                    y: 40,
                    w: 1920,
                    h: 1040,
                }),
                insets: None,
            },
            MonitorInfo {
                index: 1,
                name: Some("HDMI-1".into()),
                primary: true,
                scale: Some(1.0),
                screen: Some(LayoutRect {
                    x: 1920,
                    y: 0,
                    w: 1920,
                    h: 1080,
                }),
                workarea: Some(LayoutRect {
                    x: 1920,
                    y: 0,
                    w: 1920,
                    h: 1080,
                }),
                insets: None,
            },
        ],
        note: None,
    };

    // When --monitor is omitted (None), must pick monitor 1 (HDMI-1) because it is primary
    let (chosen, fallback) = resolve_monitor_from_layout(&layout, (0, 0), None);
    assert_eq!(chosen.unwrap().index, 1);
    assert!(!fallback);

    // When --monitor is explicitly "0", picks index 0
    let (chosen_0, _) = resolve_monitor_from_layout(&layout, (0, 0), Some("0"));
    assert_eq!(chosen_0.unwrap().index, 0);

    // When --monitor is explicitly "primary", picks index 1
    let (chosen_prim, _) = resolve_monitor_from_layout(&layout, (0, 0), Some("primary"));
    assert_eq!(chosen_prim.unwrap().index, 1);
}

#[test]
fn test_resolve_monitor_from_layout_nothing_flagged_primary_falls_back() {
    let layout = MonitorLayout {
        schema_version: 1,
        monitors: vec![
            MonitorInfo {
                index: 0,
                name: Some("VGA-1".into()),
                primary: false,
                scale: Some(1.0),
                screen: Some(LayoutRect {
                    x: 0,
                    y: 0,
                    w: 1024,
                    h: 768,
                }),
                workarea: Some(LayoutRect {
                    x: 0,
                    y: 0,
                    w: 1024,
                    h: 768,
                }),
                insets: None,
            },
            MonitorInfo {
                index: 1,
                name: Some("VGA-2".into()),
                primary: false,
                scale: Some(1.0),
                screen: Some(LayoutRect {
                    x: 1024,
                    y: 0,
                    w: 1024,
                    h: 768,
                }),
                workarea: Some(LayoutRect {
                    x: 1024,
                    y: 0,
                    w: 1024,
                    h: 768,
                }),
                insets: None,
            },
        ],
        note: None,
    };

    // Neither monitor is flagged primary; falls back to index 0 with fallback flag true
    let (chosen, fallback) = resolve_monitor_from_layout(&layout, (0, 0), None);
    assert_eq!(chosen.unwrap().index, 0);
    assert!(fallback);
}

#[test]
fn test_find_monitor_with_largest_overlap() {
    let layout = MonitorLayout {
        schema_version: 1,
        monitors: vec![
            MonitorInfo {
                index: 0,
                name: Some("DP-1".into()),
                primary: true,
                scale: Some(1.0),
                screen: Some(LayoutRect {
                    x: 0,
                    y: 0,
                    w: 1920,
                    h: 1080,
                }),
                workarea: Some(LayoutRect {
                    x: 0,
                    y: 40,
                    w: 1920,
                    h: 1040,
                }),
                insets: None,
            },
            MonitorInfo {
                index: 1,
                name: Some("HDMI-1".into()),
                primary: false,
                scale: Some(1.0),
                screen: Some(LayoutRect {
                    x: 1920,
                    y: 0,
                    w: 1920,
                    h: 1080,
                }),
                workarea: Some(LayoutRect {
                    x: 1920,
                    y: 0,
                    w: 1920,
                    h: 1080,
                }),
                insets: None,
            },
        ],
        note: None,
    };

    // Window mostly on monitor 1 (x: 1800, width: 400 -> 120px on mon 0, 280px on mon 1)
    let win = Rect {
        x: 1800,
        y: 100,
        width: 400,
        height: 300,
    };
    let best = find_monitor_with_largest_overlap(&layout, win).unwrap();
    assert_eq!(best.index, 1);
}

#[test]
fn test_window_straddles_monitors_helper() {
    let monitors = [
        Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        Rect {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        },
    ];

    let straddling = Rect {
        x: 1800,
        y: 100,
        width: 400,
        height: 300,
    };
    assert!(window_straddles_monitors(straddling, &monitors));

    let single = Rect {
        x: 100,
        y: 100,
        width: 400,
        height: 300,
    };
    assert!(!window_straddles_monitors(single, &monitors));
}
