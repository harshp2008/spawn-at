//! Reading the window list `spawn-at query windows --json` prints.

use super::*;

/// One window as `spawn-at query windows --json` lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowInfo {
    /// Compositor window id.
    pub id: u64,
    /// Process id the backend reports for the window, when it reports one.
    pub pid: Option<u64>,
    /// Window title.
    pub title: String,
    /// Wayland application id, if any.
    pub app_id: Option<String>,
    /// Window class, if any.
    pub class: Option<String>,
    /// Frame rectangle, when all four numbers are listed.
    pub rect: Option<Rect>,
    /// The window has keyboard focus.
    pub focused: bool,
    /// The window is maximized.
    pub maximized: bool,
    /// The window is minimized.
    pub minimized: bool,
}

/// Parses the JSON array printed by `spawn-at query windows --json`.
pub fn parse_windows(json: &[u8]) -> Result<Vec<WindowInfo>, String> {
    let parsed: serde_json::Value =
        serde_json::from_slice(json).map_err(|e| format!("cannot parse the window list: {e}"))?;
    let list = parsed
        .as_array()
        .ok_or_else(|| "the window list is not a JSON array".to_string())?;
    let mut out = Vec::new();
    for w in list {
        let Some(id) = w.get("id").and_then(|v| v.as_u64()) else {
            continue;
        };
        let num = |k: &str| w.get(k).and_then(|v| v.as_i64());
        let rect = match (num("x"), num("y"), num("w"), num("h")) {
            (Some(x), Some(y), Some(ww), Some(hh)) => Some(Rect::new(
                i32::try_from(x).unwrap_or(0),
                i32::try_from(y).unwrap_or(0),
                u32::try_from(ww).unwrap_or(0),
                u32::try_from(hh).unwrap_or(0),
            )),
            _ => None,
        };
        let text = |k: &str| w.get(k).and_then(|v| v.as_str()).map(str::to_string);
        let flag = |k: &str| w.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        out.push(WindowInfo {
            id,
            pid: w.get("pid").and_then(|v| v.as_u64()),
            title: text("title").unwrap_or_default(),
            app_id: text("app_id"),
            class: text("class"),
            rect,
            focused: flag("focused"),
            maximized: flag("maximized"),
            minimized: flag("minimized"),
        });
    }
    Ok(out)
}
