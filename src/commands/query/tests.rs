//! Tests of `spawn-at query`: the tables, the JSON shape and the stale-extension warning.

use super::*;
use crate::platform::DriverError;
use crate::target::WindowMetadata;
use spawn_at_core::geometry::{LayoutInsets, LayoutRect, MonitorInfo, MonitorLayout, Rect};

struct MockQueryBackend {
    workareas: Vec<Rect>,
    layout: Option<MonitorLayout>,
    windows: Vec<WindowMetadata>,
    cursor: (i32, i32),
    protocol: Option<u32>,
}

#[async_trait::async_trait]
impl crate::platform::Driver for MockQueryBackend {
    async fn arm(
        &self,
        _batch: crate::platform::Batch,
    ) -> Result<crate::platform::Armed, DriverError> {
        Ok(crate::platform::Armed::default())
    }
}

#[async_trait::async_trait]
impl CompositorBackend for MockQueryBackend {
    fn name(&self) -> &'static str {
        "Mock"
    }
    fn resolve_id(&self, _command: &[String], _explicit_class: Option<&str>) -> String {
        "mock".to_string()
    }
    async fn get_cursor_position(&self) -> Result<(i32, i32), DriverError> {
        Ok(self.cursor)
    }
    async fn get_workareas(&self) -> Result<Vec<Rect>, DriverError> {
        Ok(self.workareas.clone())
    }
    async fn get_layout(&self) -> Result<MonitorLayout, DriverError> {
        if let Some(ref l) = self.layout {
            Ok(l.clone())
        } else {
            let workareas = self.get_workareas().await?;
            let monitors = workareas
                .into_iter()
                .enumerate()
                .map(|(i, wa)| MonitorInfo {
                    index: i,
                    name: None,
                    primary: i == 0,
                    scale: None,
                    screen: None,
                    workarea: Some(wa.into()),
                    insets: None,
                })
                .collect();
            Ok(MonitorLayout {
                schema_version: 1,
                monitors,
                note: None,
            })
        }
    }
    async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
        Ok(self.windows.clone())
    }
    async fn protocol_version(&self) -> Option<u32> {
        self.protocol
    }
}

#[tokio::test]
async fn test_run_query_pointer() {
    let backend = MockQueryBackend {
        workareas: vec![],
        layout: None,
        windows: vec![],
        cursor: (100, 200),
        protocol: None,
    };
    assert!(run_query(&backend, QueryCommands::Pointer).await.is_ok());
}

#[tokio::test]
async fn test_run_query_windows_table_and_json() {
    let backend = MockQueryBackend {
        workareas: vec![],
        layout: None,
        windows: vec![
            WindowMetadata {
                id: Some(706192865),
                pid: Some(75448),
                title: "spawn-at - Antigravity IDE - cli.rs".to_string(),
                class: "antigravity-ide".to_string(),
                app_id: None,
                x: 0,
                y: 40,
                w: 1920,
                h: 1040,
                rel: None,
                area: None,
                focused: true,
                maximized: false,
                minimized: false,
                monitor: Some(0),
                state: Some("normal".to_string()),
                workspace: Some(1),
            },
            WindowMetadata {
                id: Some(706192866),
                pid: Some(76342),
                title: "Calculator".to_string(),
                class: "org.gnome.Calculator".to_string(),
                app_id: None,
                x: 16,
                y: 514,
                w: 450,
                h: 550,
                rel: None,
                area: None,
                focused: false,
                maximized: false,
                minimized: false,
                monitor: Some(0),
                state: Some("normal".to_string()),
                workspace: Some(1),
            },
        ],
        cursor: (0, 0),
        protocol: Some(5),
    };

    // Human readable table output (default workarea)
    assert!(run_query(
        &backend,
        QueryCommands::Windows {
            json: false,
            area: Area::Workarea,
        }
    )
    .await
    .is_ok());

    // JSON output
    assert!(run_query(
        &backend,
        QueryCommands::Windows {
            json: true,
            area: Area::Workarea,
        }
    )
    .await
    .is_ok());

    // Screen area
    assert!(run_query(
        &backend,
        QueryCommands::Windows {
            json: true,
            area: Area::Screen,
        }
    )
    .await
    .is_ok());

    // Unbounded area
    assert!(run_query(
        &backend,
        QueryCommands::Windows {
            json: true,
            area: Area::Unbounded,
        }
    )
    .await
    .is_ok());
}

#[tokio::test]
async fn test_run_query_windows_stale_extension_protocol_4_warning() {
    crate::diagnostics::start_capturing_diagnostics();
    let backend = MockQueryBackend {
        workareas: vec![],
        layout: None,
        windows: vec![WindowMetadata {
            id: Some(101),
            pid: Some(202),
            title: "Editor".to_string(),
            class: "editor".to_string(),
            app_id: None,
            x: 0,
            y: 0,
            w: 800,
            h: 600,
            focused: true,
            maximized: false,
            minimized: false,
            monitor: Some(0),
            state: Some("normal".to_string()),
            workspace: Some(1),
            ..Default::default()
        }],
        cursor: (0, 0),
        protocol: Some(4),
    };

    assert!(run_query(
        &backend,
        QueryCommands::Windows {
            json: false,
            area: Area::Workarea,
        }
    )
    .await
    .is_ok());

    let diags = crate::diagnostics::take_captured_diagnostics().unwrap_or_default();
    assert!(diags.iter().any(|(level, msg)| {
            *level == crate::diagnostics::DiagnosticLevel::Info
                && msg.contains("extension is older than the CLI expects (protocol 4, need 5): MON and STATE are unavailable; run `spawn-at install` and log out and back in")
        }));
}

#[tokio::test]
async fn test_run_query_layout_table_and_json() {
    let backend = MockQueryBackend {
        workareas: vec![Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }],
        layout: Some(MonitorLayout {
            schema_version: 1,
            monitors: vec![MonitorInfo {
                index: 0,
                name: Some("DP-1".to_string()),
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
                insets: Some(LayoutInsets {
                    top: 40,
                    right: 0,
                    bottom: 0,
                    left: 0,
                }),
            }],
            note: Some("Testing note".to_string()),
        }),
        windows: vec![],
        cursor: (0, 0),
        protocol: None,
    };

    assert!(run_query(&backend, QueryCommands::Layout { json: false })
        .await
        .is_ok());

    assert!(run_query(&backend, QueryCommands::Layout { json: true })
        .await
        .is_ok());
}

#[test]
fn test_characterization_query_layout_json_schema() {
    let layout = MonitorLayout {
        schema_version: 1,
        monitors: vec![
            MonitorInfo {
                index: 0,
                name: Some("DP-1".to_string()),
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
                    y: 32,
                    w: 1920,
                    h: 1048,
                }),
                insets: Some(LayoutInsets {
                    top: 32,
                    right: 0,
                    bottom: 0,
                    left: 0,
                }),
            },
            MonitorInfo {
                index: 1,
                name: Some("HDMI-1".to_string()),
                primary: false,
                scale: Some(1.25),
                screen: Some(LayoutRect {
                    x: 1920,
                    y: 0,
                    w: 2560,
                    h: 1440,
                }),
                workarea: Some(LayoutRect {
                    x: 1920,
                    y: 0,
                    w: 2560,
                    h: 1440,
                }),
                insets: Some(LayoutInsets {
                    top: 0,
                    right: 0,
                    bottom: 0,
                    left: 0,
                }),
            },
        ],
        note: None,
    };
    let json_str = serde_json::to_string(&layout).unwrap();
    let val: serde_json::Value = serde_json::from_str(&json_str).unwrap();

    assert_eq!(val["schema_version"], 1);
    let monitors = val["monitors"].as_array().unwrap();
    assert_eq!(monitors.len(), 2);

    // Check exact schema keys and values
    assert_eq!(monitors[0]["index"], 0);
    assert_eq!(monitors[0]["name"], "DP-1");
    assert_eq!(monitors[0]["primary"], true);
    assert_eq!(monitors[0]["scale"], 1.0);
    assert_eq!(monitors[0]["screen"]["x"], 0);
    assert_eq!(monitors[0]["screen"]["y"], 0);
    assert_eq!(monitors[0]["screen"]["w"], 1920);
    assert_eq!(monitors[0]["screen"]["h"], 1080);
    assert_eq!(monitors[0]["workarea"]["x"], 0);
    assert_eq!(monitors[0]["workarea"]["y"], 32);
    assert_eq!(monitors[0]["workarea"]["w"], 1920);
    assert_eq!(monitors[0]["workarea"]["h"], 1048);
    assert_eq!(monitors[0]["insets"]["top"], 32);
    assert_eq!(monitors[0]["insets"]["right"], 0);
    assert_eq!(monitors[0]["insets"]["bottom"], 0);
    assert_eq!(monitors[0]["insets"]["left"], 0);
    assert!(val.get("note").is_none());
}

#[test]
fn test_characterization_query_windows_json_schema() {
    let windows = vec![
        WindowMetadata {
            id: Some(101),
            pid: Some(202),
            title: "Terminal".to_string(),
            class: "org.gnome.Terminal".to_string(),
            app_id: None,
            x: 10,
            y: 20,
            w: 800,
            h: 600,
            rel: Some(crate::target::RelPosition { x: 10, y: 0 }),
            area: Some("workarea".to_string()),
            focused: true,
            maximized: false,
            minimized: false,
            monitor: Some(0),
            state: Some("normal".to_string()),
            workspace: Some(1),
        },
        WindowMetadata {
            id: None,
            pid: None,
            title: "Overlay".to_string(),
            class: "overlay".to_string(),
            app_id: None,
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
            rel: None,
            area: None,
            focused: false,
            maximized: true,
            minimized: false,
            monitor: None,
            state: Some("maximized".to_string()),
            workspace: None,
        },
    ];
    let json_str = serde_json::to_string(&windows).unwrap();
    let val: serde_json::Value = serde_json::from_str(&json_str).unwrap();

    assert!(val.is_array());
    let arr = val.as_array().unwrap();
    assert_eq!(arr.len(), 2);

    // Check exact schema keys and nullable fields
    assert_eq!(arr[0]["id"], 101);
    assert_eq!(arr[0]["pid"], 202);
    assert_eq!(arr[0]["title"], "Terminal");
    assert_eq!(arr[0]["class"], "org.gnome.Terminal");
    assert_eq!(arr[0]["x"], 10);
    assert_eq!(arr[0]["y"], 20);
    assert_eq!(arr[0]["w"], 800);
    assert_eq!(arr[0]["h"], 600);
    assert_eq!(arr[0]["rel"]["x"], 10);
    assert_eq!(arr[0]["rel"]["y"], 0);
    assert_eq!(arr[0]["area"], "workarea");
    assert_eq!(arr[0]["focused"], true);
    assert_eq!(arr[0]["maximized"], false);
    assert_eq!(arr[0]["minimized"], false);
    assert_eq!(arr[0]["monitor"], 0);
    assert_eq!(arr[0]["state"], "normal");
    assert_eq!(arr[0]["workspace"], 1);

    assert!(arr[1]["id"].is_null());
    assert!(arr[1]["pid"].is_null());
    assert!(arr[1]["rel"].is_null());
    assert!(arr[1]["area"].is_null());
    assert_eq!(arr[1]["maximized"], true);
    assert!(arr[1]["monitor"].is_null());
    assert_eq!(arr[1]["state"], "maximized");
    assert!(arr[1]["workspace"].is_null());
}

#[test]
fn test_query_windows_round_trip_all_area_modes() {
    use spawn_at_core::geometry::{calculate_rect_from_placement, PlacementParams, Rect};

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

    let layout = MonitorLayout {
        schema_version: 1,
        monitors: vec![spawn_at_core::geometry::MonitorInfo {
            index: 0,
            name: None,
            primary: true,
            scale: None,
            screen: Some(screen.into()),
            workarea: Some(wa.into()),
            insets: None,
        }],
        note: None,
    };

    let base_windows = vec![WindowMetadata {
        id: Some(4067358578),
        pid: Some(408727),
        title: "Calculator".to_string(),
        class: "org.gnome.Calculator".to_string(),
        app_id: None,
        x: 700,
        y: 300,
        w: 367,
        h: 514,
        rel: None,
        area: None,
        focused: false,
        maximized: false,
        minimized: false,
        monitor: Some(0),
        state: Some("normal".to_string()),
        workspace: Some(1),
    }];

    // 1. Workarea mode round-trip
    let mut wins = base_windows.clone();
    compute_relative_window_coordinates(&mut wins, Some(&layout), None, None, Area::Workarea);
    let rel = wins[0].rel.as_ref().unwrap();
    assert_eq!(rel.x, 700);
    assert_eq!(rel.y, 260);
    let params_wa = PlacementParams {
        pos: Some((rel.x, rel.y)),
        area: Some(Area::Workarea),
        workarea: wa,
        clamp: false,
        ..Default::default()
    };
    let target_wa = calculate_rect_from_placement(&params_wa, wins[0].w as u32, wins[0].h as u32);
    assert_eq!(target_wa.x, 700);
    assert_eq!(target_wa.y, 300);

    // 2. Screen mode round-trip
    let mut wins = base_windows.clone();
    compute_relative_window_coordinates(&mut wins, Some(&layout), None, None, Area::Screen);
    let rel = wins[0].rel.as_ref().unwrap();
    assert_eq!(rel.x, 700);
    assert_eq!(rel.y, 300);
    let params_screen = PlacementParams {
        pos: Some((rel.x, rel.y)),
        area: Some(Area::Screen),
        workarea: screen,
        clamp: false,
        ..Default::default()
    };
    let target_screen =
        calculate_rect_from_placement(&params_screen, wins[0].w as u32, wins[0].h as u32);
    assert_eq!(target_screen.x, 700);
    assert_eq!(target_screen.y, 300);

    // 3. Unbounded mode round-trip (using GEOMETRY or REL)
    let mut wins = base_windows.clone();
    compute_relative_window_coordinates(&mut wins, Some(&layout), None, None, Area::Unbounded);
    let rel = wins[0].rel.as_ref().unwrap();
    assert_eq!(rel.x, wins[0].x);
    assert_eq!(rel.y, wins[0].y);
    let params_unbounded = PlacementParams {
        pos: Some((wins[0].x, wins[0].y)),
        area: Some(Area::Unbounded),
        clamp: false,
        ..Default::default()
    };
    let target_unbounded =
        calculate_rect_from_placement(&params_unbounded, wins[0].w as u32, wins[0].h as u32);
    assert_eq!(target_unbounded.x, 700);
    assert_eq!(target_unbounded.y, 300);
}
