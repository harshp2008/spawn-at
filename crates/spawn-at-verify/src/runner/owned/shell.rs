//! Which GNOME Shell process is running, so a restart during a test is noticed.

/// The identity of the GNOME Shell process: its pid and the start time in `/proc/<pid>/stat`
/// (clock ticks after boot), so a new process that got the same pid is a different Shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellId {
    /// Process id.
    pub pid: u32,
    /// Field 22 of `/proc/<pid>/stat`.
    pub start: u64,
}

/// Field 22 (start time) of a `/proc/<pid>/stat` line. The command name is field 2, in
/// parentheses, and may hold spaces and `)`, so counting starts after the last `)`: the next field
/// is the state (field 3), so the start time is the 20th word after it.
pub fn parse_stat_start(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(19)?.parse().ok()
}

/// The GNOME Shell of this user: the one process named `gnome-shell` owned by the current user.
/// `None` when there is none, or several (it does not guess), or `/proc` can not be read.
pub fn read_shell_id() -> Option<ShellId> {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid(2) has no preconditions and cannot fail.
    let me = unsafe { libc::geteuid() };
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let dir = entry.path();
        let Ok(comm) = std::fs::read_to_string(dir.join("comm")) else {
            continue;
        };
        if comm.trim() != "gnome-shell" {
            continue;
        }
        if std::fs::metadata(&dir).map(|m| m.uid()).ok() != Some(me) {
            continue;
        }
        let start = std::fs::read_to_string(dir.join("stat"))
            .ok()
            .and_then(|s| parse_stat_start(&s));
        if let Some(start) = start {
            found.push(ShellId { pid, start });
        }
    }
    match found.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}
