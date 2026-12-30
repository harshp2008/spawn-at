//! Tests of the command layer with a fake backend: matching windows, waiting for them and the
//! commands that act on an existing window.

use super::*;
use crate::cli::{MaximizeArgs, TransformArgs, WindowTargetArgs};
use crate::platform::linux::x11::X11Driver;

#[tokio::test]
async fn test_transform_supported_on_x11() {
    let driver = X11Driver;
    let args = TransformArgs {
        class: Some("alacritty".into()),
        ..Default::default()
    };
    let err = run_transform(&driver, args, false).await.unwrap_err();
    let msg = err.to_string();
    assert!(!msg.contains("The active compositor does not support this feature"));
}

#[tokio::test]
async fn test_focus_supported_on_x11() {
    let driver = X11Driver;
    let args = WindowTargetArgs {
        class: Some("alacritty".into()),
        ..Default::default()
    };
    let err = run_focus(&driver, args, false).await.unwrap_err();
    let msg = err.to_string();
    assert!(!msg.contains("The active compositor does not support this feature"));
}

#[tokio::test]
async fn test_lifecycle_supported_on_x11() {
    let driver = X11Driver;
    let args = MaximizeArgs {
        target: WindowTargetArgs {
            class: Some("alacritty".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    let err = run_maximize(&driver, args, false).await.unwrap_err();
    let msg = err.to_string();
    assert!(!msg.contains("The active compositor does not support this feature"));
}

#[tokio::test]
async fn test_close_supported_on_x11() {
    use crate::cli::CloseArgs;

    let driver = X11Driver;
    assert!(driver.supports_close());
    let linux_backend = crate::platform::linux::LinuxBackend::new(Box::new(driver));
    assert!(linux_backend.supports_close());
    let args = CloseArgs {
        target: WindowTargetArgs {
            class: Some("alacritty".into()),
            ..Default::default()
        },
    };
    let err = run_close_with_timeout(&linux_backend, args, false, Duration::from_millis(50))
        .await
        .unwrap_err();
    let msg = err.to_string();
    assert!(!msg.contains("this backend cannot close windows"));
}

#[test]
fn test_matches_target_criteria() {
    let win = WindowMetadata {
        id: Some(101),
        pid: Some(5001),
        title: "Terminal - Alacritty".into(),
        class: "Alacritty".into(),
        app_id: None,
        x: 10,
        y: 20,
        w: 800,
        h: 600,
        focused: true,
        maximized: false,
        minimized: false,
        ..Default::default()
    };

    // Match by numeric window ID
    assert!(matches_target(&win, "101"));
    // Match by numeric PID
    assert!(matches_target(&win, "5001"));
    // Match by exact class
    assert!(matches_target(&win, "alacritty"));
    // Match by composite PID:class
    assert!(matches_target(&win, "5001:alacritty"));
    assert!(matches_target(&win, "9999:alacritty"));
    // Match by title substring
    assert!(matches_target(&win, "Terminal"));

    // Non-matching queries
    assert!(!matches_target(&win, "gedit"));
    assert!(!matches_target(&win, "102"));
}

struct MockPollBackend {
    polls: std::sync::atomic::AtomicUsize,
}

#[async_trait::async_trait]
impl crate::platform::Driver for MockPollBackend {
    async fn arm(
        &self,
        _batch: crate::platform::Batch,
    ) -> Result<crate::platform::Armed, DriverError> {
        Ok(crate::platform::Armed::default())
    }
}

#[async_trait::async_trait]
impl CompositorBackend for MockPollBackend {
    fn name(&self) -> &'static str {
        "MockPoll"
    }
    fn resolve_id(&self, _cmd: &[String], _cls: Option<&str>) -> String {
        "mock".into()
    }
    async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
        let count = self.polls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Simulate window state updating on the 2nd poll
        let is_max = count >= 1;
        Ok(vec![WindowMetadata {
            id: Some(200),
            pid: Some(6000),
            title: "Mock Window".into(),
            class: "mock-app".into(),
            app_id: None,
            x: if is_max { 0 } else { 100 },
            y: if is_max { 0 } else { 100 },
            w: if is_max { 1920 } else { 800 },
            h: if is_max { 1080 } else { 600 },
            focused: true,
            maximized: is_max,
            minimized: false,
            ..Default::default()
        }])
    }
}

#[tokio::test]
async fn test_wait_for_state_change_success() {
    let backend = MockPollBackend {
        polls: std::sync::atomic::AtomicUsize::new(0),
    };

    let res = wait_for_state_change(
        &backend,
        "mock-app",
        ExpectedState::Maximized(true),
        Duration::from_millis(500),
    )
    .await;

    assert!(res.is_ok());
    let win = res.unwrap();
    assert!(win.maximized);
    assert_eq!(win.w, 1920);
}

struct MockSpawnBackend {
    polls: std::sync::atomic::AtomicUsize,
}

#[async_trait::async_trait]
impl crate::platform::Driver for MockSpawnBackend {
    async fn arm(
        &self,
        _batch: crate::platform::Batch,
    ) -> Result<crate::platform::Armed, DriverError> {
        Ok(crate::platform::Armed::default())
    }
}

#[async_trait::async_trait]
impl CompositorBackend for MockSpawnBackend {
    fn name(&self) -> &'static str {
        "MockSpawn"
    }
    fn resolve_id(&self, _cmd: &[String], _cls: Option<&str>) -> String {
        "org.gnome.Calculator".into()
    }
    async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
        let count = self.polls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut wins = vec![
            // Pre-existing window
            WindowMetadata {
                id: Some(10),
                pid: Some(1000),
                title: "Pre-existing App".into(),
                class: "org.gnome.Calculator".into(),
                app_id: None,
                x: 0,
                y: 0,
                w: 300,
                h: 400,
                focused: false,
                maximized: false,
                minimized: false,
                ..Default::default()
            },
        ];

        // Window appears on poll 2
        if count >= 2 {
            wins.push(WindowMetadata {
                id: Some(20),
                pid: Some(9999), // Different PID (D-Bus activated)
                title: "Calculator".into(),
                class: "org.gnome.Calculator".into(),
                app_id: None,
                x: 100,
                y: 100,
                w: 367,
                h: 514,
                focused: true,
                maximized: false,
                minimized: false,
                ..Default::default()
            });
        }

        Ok(wins)
    }
}

#[tokio::test]
async fn test_wait_for_spawn_ignores_preexisting_and_matches_dbus_app() {
    let backend = MockSpawnBackend {
        polls: std::sync::atomic::AtomicUsize::new(0),
    };

    let mut pre_existing = std::collections::HashSet::new();
    pre_existing.insert(10);

    let res = wait_for_spawn(
        &backend,
        5555, // child launcher PID
        "org.gnome.Calculator",
        "spawn-at-token_TIME123",
        &pre_existing,
        Duration::from_millis(500),
    )
    .await;

    assert!(res.is_ok());
    let win = res.unwrap();
    assert_eq!(win.id, Some(20));
    assert_eq!(win.w, 367);
    assert_eq!(win.h, 514);
}

/// One window whose title carries the key of the launch and which no other rule links to the
/// launcher: not the pid, not a descendant, not the class, not the app hint.
struct KeyedWindowBackend {
    title: String,
}

#[async_trait::async_trait]
impl crate::platform::Driver for KeyedWindowBackend {
    async fn arm(
        &self,
        _batch: crate::platform::Batch,
    ) -> Result<crate::platform::Armed, DriverError> {
        Ok(crate::platform::Armed::default())
    }
}

#[async_trait::async_trait]
impl CompositorBackend for KeyedWindowBackend {
    fn name(&self) -> &'static str {
        "KeyedWindow"
    }
    fn resolve_id(&self, _cmd: &[String], _cls: Option<&str>) -> String {
        "no-such-app".into()
    }
    async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
        Ok(vec![WindowMetadata {
            id: Some(77),
            pid: Some(1),
            title: self.title.clone(),
            class: "unrelated".into(),
            w: 300,
            h: 200,
            ..Default::default()
        }])
    }
}

/// The key `spawn` builds (`launch_key`, ending in `_TIME0`) is what `wait_for_spawn` looks
/// for in a title: a window carrying it is found, a window carrying another process's key is
/// not.
#[tokio::test]
async fn test_wait_for_spawn_finds_a_window_by_the_launch_key() {
    let key = crate::commands::spawn::launch_key();
    let own = KeyedWindowBackend {
        title: format!("Editor [{key}]"),
    };
    let found = wait_for_spawn(
        &own,
        4242,
        "no-such-app-hint",
        &key,
        &std::collections::HashSet::new(),
        Duration::from_millis(300),
    )
    .await
    .expect("the window with the key in its title");
    assert_eq!(found.id, Some(77));

    let other = KeyedWindowBackend {
        title: "Editor [spawn-at-1-1793000000000_TIME0]".into(),
    };
    let missed = wait_for_spawn(
        &other,
        4242,
        "no-such-app-hint",
        &key,
        &std::collections::HashSet::new(),
        Duration::from_millis(150),
    )
    .await;
    assert!(missed.is_err(), "another launch's key must not match");
}

/// An old window of another program whose title only contains the command (the terminal that
/// ran `spawn-at spawn gnome-calculator`) is not reported as a reused window: the result is
/// "not found", not the "reused an existing window" error (#92).
#[tokio::test]
async fn test_a_terminal_showing_the_command_is_not_a_reused_window() {
    let backend = KeyedWindowBackend {
        title: "spawn-at spawn gnome-calculator".into(),
    };
    let res = wait_for_spawn(
        &backend,
        4242,
        "gnome-calculator",
        "spawn-at-token_TIME0",
        &std::collections::HashSet::from([77]),
        Duration::from_millis(100),
    )
    .await;
    assert!(
        matches!(res, Err(DriverError::TargetNotFound(_))),
        "{res:?}"
    );
}

/// `find_reused_window` takes an old window by class, by app id or by a title that is exactly
/// the hint, and never a new window, a title that only contains the hint, or an empty hint.
#[test]
fn test_find_reused_window_rules() {
    let window = |id: u64, class: &str, app_id: Option<&str>, title: &str| WindowMetadata {
        id: Some(id),
        class: class.into(),
        app_id: app_id.map(str::to_string),
        title: title.into(),
        ..Default::default()
    };
    let old = std::collections::HashSet::from([1]);
    let found = |w: WindowMetadata, hint: &str| {
        find_reused_window(std::slice::from_ref(&w), &old, hint).is_some()
    };

    assert!(found(
        window(1, "org.gnome.Calculator", None, "x"),
        "gnome-calculator"
    ));
    assert!(found(
        window(1, "x", Some("org.gnome.Calculator"), "y"),
        "gnome-calculator"
    ));
    assert!(found(window(1, "x", None, "Win11Clip"), "win11clip"));

    assert!(!found(
        window(1, "org.gnome.Ptyxis", None, "harsh: win11clip --toggle"),
        "win11clip"
    ));
    assert!(!found(
        window(2, "win11clip", None, "Win11Clip"),
        "win11clip"
    ));
    assert!(!found(window(1, "x", None, ""), ""));
}

#[tokio::test]
async fn test_wait_for_spawn_timeout() {
    let backend = MockSpawnBackend {
        polls: std::sync::atomic::AtomicUsize::new(0),
    };

    let mut pre_existing = std::collections::HashSet::new();
    pre_existing.insert(10);

    let res = wait_for_spawn(
        &backend,
        5555,
        "nonexistent-app",
        "spawn-at-token",
        &pre_existing,
        Duration::from_millis(150),
    )
    .await;

    assert!(res.is_err());
}

#[test]
fn test_match_window_app_hint_launcher_style_apps() {
    // gnome-terminal-server override vs Gnome-terminal class
    assert!(match_window_app_hint(
        "gnome-terminal-server",
        "Gnome-terminal",
        ""
    ));
    // org.gnome.Terminal vs Gnome-terminal class
    assert!(match_window_app_hint(
        "org.gnome.Terminal",
        "Gnome-terminal",
        ""
    ));
    // gnome-terminal vs org.gnome.Terminal
    assert!(match_window_app_hint(
        "gnome-terminal",
        "org.gnome.Terminal",
        ""
    ));
    // Calculator reverse-DNS vs hyphenated
    assert!(match_window_app_hint(
        "org.gnome.Calculator",
        "gnome-calculator",
        ""
    ));
    assert!(match_window_app_hint(
        "calculator",
        "org.gnome.Calculator",
        ""
    ));
    // Exact matches
    assert!(match_window_app_hint("Alacritty", "alacritty", ""));
    // Wildcards
    assert!(match_window_app_hint("*", "Alacritty", ""));
    assert!(match_window_app_hint("", "Alacritty", ""));
    // Negative matches: must not falsely match
    assert!(!match_window_app_hint(
        "gnome-terminal-server",
        "Alacritty",
        ""
    ));
    assert!(!match_window_app_hint("alacritty", "Google-chrome", ""));
    assert!(!match_window_app_hint("term", "Gnome-terminal", ""));
}

#[tokio::test]
async fn test_wait_for_spawn_launcher_daemon_handoff() {
    struct LauncherMockBackend;

    #[async_trait::async_trait]
    impl crate::platform::Driver for LauncherMockBackend {
        async fn arm(
            &self,
            _batch: crate::platform::Batch,
        ) -> Result<crate::platform::Armed, DriverError> {
            Ok(crate::platform::Armed::default())
        }
    }

    #[async_trait::async_trait]
    impl CompositorBackend for LauncherMockBackend {
        fn name(&self) -> &'static str {
            "LauncherMock"
        }
        fn resolve_id(&self, _cmd: &[String], _cls: Option<&str>) -> String {
            "org.gnome.Terminal".into()
        }
        async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
            Ok(vec![WindowMetadata {
                id: Some(55),
                pid: Some(1250560), // Server daemon PID, NOT the launcher PID (1250555)
                title: "harsh@harsh: ~".into(),
                class: "Gnome-terminal".into(),
                app_id: Some("org.gnome.Terminal".into()),
                x: 200,
                y: 200,
                w: 800,
                h: 500,
                focused: true,
                maximized: false,
                minimized: false,
                ..Default::default()
            }])
        }
    }

    let backend = LauncherMockBackend;
    let mut pre_existing = std::collections::HashSet::new();
    pre_existing.insert(10); // Window 55 is new

    // Test with app_hint = "org.gnome.Terminal" (launcher PID 1250555 != server PID 1250560)
    let res = wait_for_spawn(
        &backend,
        1250555,
        "org.gnome.Terminal",
        "",
        &pre_existing,
        Duration::from_millis(500),
    )
    .await;

    assert!(res.is_ok());
    let win = res.unwrap();
    assert_eq!(win.id, Some(55));
    assert_eq!(win.class, "Gnome-terminal");
}

struct MockCloseBackend {
    windows: std::sync::Mutex<Vec<WindowMetadata>>,
    close_supported: bool,
    stale_extension: bool,
    closed_target: std::sync::Mutex<Option<String>>,
    remove_on_close: bool,
}

#[async_trait::async_trait]
impl crate::platform::Driver for MockCloseBackend {
    async fn arm(
        &self,
        _batch: crate::platform::Batch,
    ) -> Result<crate::platform::Armed, DriverError> {
        Ok(crate::platform::Armed::default())
    }
}

#[async_trait::async_trait]
impl CompositorBackend for MockCloseBackend {
    fn name(&self) -> &'static str {
        "MockClose"
    }
    fn supports_close(&self) -> bool {
        self.close_supported
    }
    fn resolve_id(&self, _command: &[String], _explicit_class: Option<&str>) -> String {
        "mock".into()
    }
    async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
        Ok(self.windows.lock().unwrap().clone())
    }
    async fn close_window(&self, target_id: &str) -> Result<(), DriverError> {
        if self.stale_extension {
            return Err(DriverError::Execution(
                    "extension is older than the CLI expects (protocol 2, need 3): run `spawn-at install` and log out and back in".into(),
                ));
        }
        if !self.close_supported {
            return Err(DriverError::Execution(
                "this backend cannot close windows".into(),
            ));
        }
        *self.closed_target.lock().unwrap() = Some(target_id.to_string());
        if self.remove_on_close {
            let mut wins = self.windows.lock().unwrap();
            wins.retain(|w| {
                if let Some(id) = w.id {
                    id.to_string() != target_id
                } else {
                    w.class != target_id
                }
            });
        }
        Ok(())
    }
}

#[tokio::test]
async fn test_close_by_id() {
    use crate::cli::CloseArgs;

    let backend = MockCloseBackend {
        windows: std::sync::Mutex::new(vec![WindowMetadata {
            id: Some(42),
            pid: Some(1234),
            title: "Editor".into(),
            class: "org.gnome.TextEditor".into(),
            app_id: None,
            x: 100,
            y: 100,
            w: 800,
            h: 600,
            focused: false,
            maximized: false,
            minimized: false,
            ..Default::default()
        }]),
        close_supported: true,
        stale_extension: false,
        closed_target: std::sync::Mutex::new(None),
        remove_on_close: true,
    };

    let args = CloseArgs {
        target: WindowTargetArgs {
            id: Some(42),
            ..Default::default()
        },
    };

    let res = run_close_with_timeout(&backend, args, false, Duration::from_millis(200)).await;
    assert!(res.is_ok());
    assert_eq!(backend.closed_target.lock().unwrap().as_deref(), Some("42"));
    assert!(backend.windows.lock().unwrap().is_empty());
}

#[tokio::test]
async fn test_close_unknown_id_errors() {
    use crate::cli::CloseArgs;

    let backend = MockCloseBackend {
        windows: std::sync::Mutex::new(vec![WindowMetadata {
            id: Some(42),
            pid: Some(1234),
            title: "Editor".into(),
            class: "org.gnome.TextEditor".into(),
            app_id: None,
            x: 100,
            y: 100,
            w: 800,
            h: 600,
            focused: false,
            maximized: false,
            minimized: false,
            ..Default::default()
        }]),
        close_supported: true,
        stale_extension: false,
        closed_target: std::sync::Mutex::new(None),
        remove_on_close: true,
    };

    let args = CloseArgs {
        target: WindowTargetArgs {
            id: Some(999),
            ..Default::default()
        },
    };

    let res = run_close_with_timeout(&backend, args, false, Duration::from_millis(200)).await;
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().to_string(), "No window with id 999");
    assert!(backend.closed_target.lock().unwrap().is_none());
}

#[tokio::test]
async fn test_close_stale_extension_error() {
    use crate::cli::CloseArgs;

    let backend = MockCloseBackend {
        windows: std::sync::Mutex::new(vec![WindowMetadata {
            id: Some(42),
            pid: Some(1234),
            title: "Editor".into(),
            class: "org.gnome.TextEditor".into(),
            app_id: None,
            x: 100,
            y: 100,
            w: 800,
            h: 600,
            focused: false,
            maximized: false,
            minimized: false,
            ..Default::default()
        }]),
        close_supported: true,
        stale_extension: true,
        closed_target: std::sync::Mutex::new(None),
        remove_on_close: true,
    };

    let args = CloseArgs {
        target: WindowTargetArgs {
            id: Some(42),
            ..Default::default()
        },
    };

    let res = run_close_with_timeout(&backend, args, false, Duration::from_millis(200)).await;
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert_eq!(
            err_msg,
            "extension is older than the CLI expects (protocol 2, need 3): run `spawn-at install` and log out and back in"
        );
    // Confirm no fallback occurred
    assert!(backend.closed_target.lock().unwrap().is_none());
}

#[tokio::test]
async fn test_close_unsupported_backend_error() {
    use crate::cli::CloseArgs;

    let backend = MockCloseBackend {
        windows: std::sync::Mutex::new(vec![WindowMetadata {
            id: Some(42),
            pid: Some(1234),
            title: "Editor".into(),
            class: "org.gnome.TextEditor".into(),
            app_id: None,
            x: 100,
            y: 100,
            w: 800,
            h: 600,
            focused: false,
            maximized: false,
            minimized: false,
            ..Default::default()
        }]),
        close_supported: false,
        stale_extension: false,
        closed_target: std::sync::Mutex::new(None),
        remove_on_close: true,
    };

    let args = CloseArgs {
        target: WindowTargetArgs {
            id: Some(42),
            ..Default::default()
        },
    };

    let res = run_close_with_timeout(&backend, args, false, Duration::from_millis(200)).await;
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert_eq!(err_msg, "this backend cannot close windows");
    assert!(backend.closed_target.lock().unwrap().is_none());
}

#[tokio::test]
async fn test_close_window_refuses_to_close_reports_honestly() {
    use crate::cli::CloseArgs;

    let backend = MockCloseBackend {
        windows: std::sync::Mutex::new(vec![WindowMetadata {
            id: Some(42),
            pid: Some(1234),
            title: "Unsaved Document".into(),
            class: "org.gnome.TextEditor".into(),
            app_id: None,
            x: 100,
            y: 100,
            w: 800,
            h: 600,
            focused: false,
            maximized: false,
            minimized: false,
            ..Default::default()
        }]),
        close_supported: true,
        stale_extension: false,
        closed_target: std::sync::Mutex::new(None),
        // Window stays in window list (e.g. prompt to save changes keeps it open)
        remove_on_close: false,
    };

    let args = CloseArgs {
        target: WindowTargetArgs {
            id: Some(42),
            ..Default::default()
        },
    };

    let res = run_close_with_timeout(&backend, args, false, Duration::from_millis(150)).await;
    assert!(
        res.is_err(),
        "Must report failure truthfully if window remains open"
    );
    let err_msg = res.unwrap_err().to_string();
    assert_eq!(
        err_msg,
        "Window 'Unsaved Document' (id: 42) did not close within 150ms; window remains present."
    );
}

#[tokio::test]
async fn test_close_window_refuses_without_id_reports_honestly() {
    use crate::cli::CloseArgs;

    let backend = MockCloseBackend {
        windows: std::sync::Mutex::new(vec![WindowMetadata {
            id: None,
            pid: Some(1234),
            title: "Unsaved Document".into(),
            class: "org.gnome.TextEditor".into(),
            app_id: None,
            x: 100,
            y: 100,
            w: 800,
            h: 600,
            focused: false,
            maximized: false,
            minimized: false,
            ..Default::default()
        }]),
        close_supported: true,
        stale_extension: false,
        closed_target: std::sync::Mutex::new(None),
        remove_on_close: false,
    };

    let args = CloseArgs {
        target: WindowTargetArgs {
            class: Some("org.gnome.TextEditor".into()),
            ..Default::default()
        },
    };

    let res = run_close_with_timeout(&backend, args, false, Duration::from_millis(150)).await;
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert_eq!(
        err_msg,
        "Window 'Unsaved Document' did not close within 150ms; window remains present."
    );
}

struct SimulatedDriver {
    initial_rect: spawn_at_core::geometry::Rect,
    target_rect: spawn_at_core::geometry::Rect,
    stale_duration: Option<Duration>,
    start_time: std::sync::Mutex<Option<Instant>>,
    windows: std::sync::Mutex<Vec<WindowMetadata>>,
    is_spawn: bool,
}

impl SimulatedDriver {
    fn new_for_transform(
        initial_rect: spawn_at_core::geometry::Rect,
        target_rect: spawn_at_core::geometry::Rect,
        stale_duration: Option<Duration>,
    ) -> Self {
        let win = WindowMetadata {
            id: Some(42),
            pid: Some(std::process::id()),
            title: "Simulated App".into(),
            class: "true".into(),
            app_id: Some("true".into()),
            x: initial_rect.x,
            y: initial_rect.y,
            w: initial_rect.width as i32,
            h: initial_rect.height as i32,
            focused: true,
            maximized: false,
            minimized: false,
            ..Default::default()
        };
        Self {
            initial_rect,
            target_rect,
            stale_duration,
            start_time: std::sync::Mutex::new(None),
            windows: std::sync::Mutex::new(vec![win]),
            is_spawn: false,
        }
    }

    fn new_for_spawn(
        initial_rect: spawn_at_core::geometry::Rect,
        target_rect: spawn_at_core::geometry::Rect,
        stale_duration: Option<Duration>,
    ) -> Self {
        let win = WindowMetadata {
            id: Some(42),
            pid: Some(999999),
            title: "Simulated App".into(),
            class: "true".into(),
            app_id: Some("true".into()),
            x: initial_rect.x,
            y: initial_rect.y,
            w: initial_rect.width as i32,
            h: initial_rect.height as i32,
            focused: true,
            maximized: false,
            minimized: false,
            ..Default::default()
        };
        Self {
            initial_rect,
            target_rect,
            stale_duration,
            start_time: std::sync::Mutex::new(None),
            windows: std::sync::Mutex::new(vec![win]),
            is_spawn: true,
        }
    }

    fn current_rect(&self) -> spawn_at_core::geometry::Rect {
        if let Some(dur) = self.stale_duration {
            let lock = self.start_time.lock().unwrap();
            if let Some(st) = *lock {
                if st.elapsed() >= dur {
                    return self.target_rect;
                }
            }
        }
        self.initial_rect
    }
}

#[async_trait::async_trait]
impl crate::platform::Driver for SimulatedDriver {
    async fn arm(
        &self,
        _batch: crate::platform::Batch,
    ) -> Result<crate::platform::Armed, DriverError> {
        let mut lock = self.start_time.lock().unwrap();
        *lock = Some(Instant::now());
        Ok(crate::platform::Armed::default())
    }
}

#[async_trait::async_trait]
impl CompositorBackend for SimulatedDriver {
    fn name(&self) -> &'static str {
        "SimulatedDriver"
    }

    fn resolve_id(&self, _command: &[String], _explicit_class: Option<&str>) -> String {
        "true".into()
    }

    fn supports_runtime_transform(&self) -> bool {
        true
    }

    async fn protocol_version(&self) -> Option<u32> {
        Some(4)
    }

    async fn get_workareas(&self) -> Result<Vec<spawn_at_core::geometry::Rect>, DriverError> {
        Ok(vec![spawn_at_core::geometry::Rect {
            x: 0,
            y: 40,
            width: 1920,
            height: 1040,
        }])
    }

    async fn get_monitors(&self) -> Result<Vec<spawn_at_core::geometry::Rect>, DriverError> {
        Ok(vec![spawn_at_core::geometry::Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }])
    }

    async fn get_cursor_position(&self) -> Result<(i32, i32), DriverError> {
        Ok((786, 414))
    }

    async fn focus_window(&self, _id: &str) -> Result<(), DriverError> {
        Ok(())
    }

    async fn get_windows(&self) -> Result<Vec<WindowMetadata>, DriverError> {
        if self.is_spawn && self.start_time.lock().unwrap().is_none() {
            return Ok(Vec::new());
        }
        let r = self.current_rect();
        let mut wins = self.windows.lock().unwrap().clone();
        if let Some(w) = wins.first_mut() {
            w.x = r.x;
            w.y = r.y;
            w.w = r.width as i32;
            w.h = r.height as i32;
        }
        Ok(wins)
    }

    async fn get_window_rect(&self, id: u64) -> Result<spawn_at_core::geometry::Rect, DriverError> {
        if id == 42 {
            Ok(self.current_rect())
        } else {
            Err(DriverError::TargetNotFound(format!(
                "Window {} not found",
                id
            )))
        }
    }

    async fn transform_window(
        &self,
        _target_id: &str,
        _params: spawn_at_core::geometry::PlacementParams,
        _current_w: u32,
        _current_h: u32,
    ) -> Result<(), DriverError> {
        let mut lock = self.start_time.lock().unwrap();
        *lock = Some(Instant::now());
        Ok(())
    }
}

#[tokio::test]
async fn test_simulated_driver_stale_geometry_settles_without_warning_transform() {
    let driver = SimulatedDriver::new_for_transform(
        spawn_at_core::geometry::Rect {
            x: 125,
            y: 175,
            width: 600,
            height: 600,
        },
        spawn_at_core::geometry::Rect {
            x: 836,
            y: 464,
            width: 600,
            height: 600,
        },
        Some(Duration::from_millis(50)),
    );
    let args = TransformArgs {
        id: Some(42),
        geometry: crate::cli::args::GeometryArgs {
            anchor: Some(spawn_at_core::geometry::Anchor::Cursor),
            offset: Some(vec![50, 50]),
            ..Default::default()
        },
        ..Default::default()
    };

    crate::diagnostics::start_capturing_diagnostics();
    let res = run_transform(&driver, args, false).await;
    assert!(res.is_ok());

    let diags = crate::diagnostics::take_captured_diagnostics().unwrap_or_default();
    let warnings: Vec<_> = diags
        .iter()
        .filter(|(lvl, _)| *lvl == crate::diagnostics::DiagnosticLevel::Warning)
        .collect();
    assert!(
        warnings.is_empty(),
        "Expected no warnings when stale geometry settles, got: {:?}",
        warnings
    );
}

#[tokio::test]
async fn test_simulated_driver_stationary_window_warns_after_timeout_transform() {
    let driver = SimulatedDriver::new_for_transform(
        spawn_at_core::geometry::Rect {
            x: 125,
            y: 175,
            width: 600,
            height: 600,
        },
        spawn_at_core::geometry::Rect {
            x: 836,
            y: 464,
            width: 600,
            height: 600,
        },
        None, // Window never moves
    );
    let args = TransformArgs {
        id: Some(42),
        geometry: crate::cli::args::GeometryArgs {
            anchor: Some(spawn_at_core::geometry::Anchor::Cursor),
            offset: Some(vec![50, 50]),
            ..Default::default()
        },
        ..Default::default()
    };

    crate::diagnostics::start_capturing_diagnostics();
    let res = run_transform(&driver, args, false).await;
    assert!(res.is_ok());

    let diags = crate::diagnostics::take_captured_diagnostics().unwrap_or_default();
    let warnings: Vec<_> = diags
        .iter()
        .filter(|(lvl, _)| *lvl == crate::diagnostics::DiagnosticLevel::Warning)
        .collect();
    assert_eq!(
        warnings.len(),
        1,
        "Expected 1 warning when window never moves, got: {:?}",
        warnings
    );
    assert!(
            warnings[0].1.contains("Window at (125, 175) [600x600] but expected position was (836, 464). Window was not positioned at target.")
        );
    assert!(
        !warnings[0].1.contains("mapped"),
        "Transform diagnostic must never say 'mapped'"
    );
}

#[tokio::test]
async fn test_simulated_driver_stale_geometry_settles_without_warning_spawn() {
    let driver = SimulatedDriver::new_for_spawn(
        spawn_at_core::geometry::Rect {
            x: 100,
            y: 100,
            width: 400,
            height: 300,
        },
        spawn_at_core::geometry::Rect {
            x: 200,
            y: 240,
            width: 400,
            height: 300,
        },
        Some(Duration::from_millis(50)),
    );
    let args = crate::cli::SpawnArgs {
        geometry: crate::cli::args::GeometryArgs {
            pos: Some(vec![200, 200]),
            size: Some(vec!["400".into(), "300".into()]),
            ..Default::default()
        },
        command: vec!["true".into()],
        ..Default::default()
    };

    crate::diagnostics::start_capturing_diagnostics();
    let res = run_spawn_with(&driver, args, false, Default::default()).await;
    assert!(res.is_ok());

    let diags = crate::diagnostics::take_captured_diagnostics().unwrap_or_default();
    let warnings: Vec<_> = diags
        .iter()
        .filter(|(lvl, _)| *lvl == crate::diagnostics::DiagnosticLevel::Warning)
        .collect();
    assert!(
        warnings.is_empty(),
        "Expected no warnings when stale geometry settles on spawn, got: {:?}",
        warnings
    );
}

#[tokio::test]
async fn test_simulated_driver_stationary_window_warns_after_timeout_spawn() {
    let driver = SimulatedDriver::new_for_spawn(
        spawn_at_core::geometry::Rect {
            x: 100,
            y: 100,
            width: 400,
            height: 300,
        },
        spawn_at_core::geometry::Rect {
            x: 200,
            y: 200,
            width: 400,
            height: 300,
        },
        None, // Window never moves
    );
    let args = crate::cli::SpawnArgs {
        geometry: crate::cli::args::GeometryArgs {
            pos: Some(vec![200, 200]),
            size: Some(vec!["400".into(), "300".into()]),
            ..Default::default()
        },
        command: vec!["true".into()],
        ..Default::default()
    };

    crate::diagnostics::start_capturing_diagnostics();
    let res = run_spawn_with(&driver, args, false, Default::default()).await;
    assert!(res.is_ok());

    let diags = crate::diagnostics::take_captured_diagnostics().unwrap_or_default();
    let warnings: Vec<_> = diags
        .iter()
        .filter(|(lvl, _)| *lvl == crate::diagnostics::DiagnosticLevel::Warning)
        .collect();
    assert_eq!(
        warnings.len(),
        1,
        "Expected 1 warning when window never moves on spawn, got: {:?}",
        warnings
    );
    assert!(warnings[0]
        .1
        .contains("Window mapped at (100, 100) [400x300] but expected position was (200, 240)"));
}
