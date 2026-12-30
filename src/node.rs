//! Everything the TUI learns about the node outside of RPC: the service manager, logs, disk use.
//!
//! Service control and the journal come from systemd, so they exist on Linux only. On every
//! platform the logs can instead be read from a file (`--log-file`).

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Command;

/// Where node log lines come from.
#[derive(Clone)]
pub enum LogSource {
    Journal(String),
    File(PathBuf),
    None,
}

impl LogSource {
    pub fn describe(&self) -> String {
        match self {
            LogSource::Journal(unit) => format!("journal of {unit}"),
            LogSource::File(p) => p.display().to_string(),
            LogSource::None => "none (pass --log-file)".into(),
        }
    }
}

/// `systemctl show` properties of the unit; empty where systemd is not available.
pub fn service_props(service: &str) -> HashMap<String, String> {
    #[cfg(target_os = "linux")]
    {
        const PROPS: &str = "LoadState,ActiveState,SubState,MainPID,ExecMainStartTimestamp,NRestarts,ExecStart,\
                             Environment,FragmentPath,DropInPaths,Restart";
        let mut props = HashMap::new();
        if let Ok(out) = Command::new("systemctl").args(["show", service, "-p", PROPS]).output() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if let Some((k, v)) = line.split_once('=') {
                    props.insert(k.to_string(), v.to_string());
                }
            }
        }
        props
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = service;
        HashMap::new()
    }
}

/// True when a service manager knows this unit, so start/stop/status apply.
pub fn is_managed(props: &HashMap<String, String>) -> bool {
    props.get("LoadState").is_some_and(|s| s == "loaded")
}

/// argv of the effective ExecStart (drop-ins included), from `systemctl show`.
pub fn exec_argv(props: &HashMap<String, String>) -> Vec<String> {
    let exec = props.get("ExecStart").map(String::as_str).unwrap_or("");
    let Some(start) = exec.find("argv[]=") else { return Vec::new() };
    let rest = &exec[start + 7..];
    let end = rest.find(" ;").unwrap_or(rest.len());
    rest[..end].split_whitespace().map(String::from).collect()
}

pub fn config_path_from_argv(argv: &[String]) -> Option<String> {
    argv.iter()
        .position(|a| a == "-c" || a == "--config")
        .and_then(|i| argv.get(i + 1).cloned())
}

/// Where zebrad looks for its config when started without `-c` (its `preference_dir`).
pub fn default_config_path() -> PathBuf {
    let home = || PathBuf::from(std::env::var("HOME").unwrap_or_default());
    if cfg!(target_os = "windows") {
        PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("zebrad.toml")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Preferences/zebrad.toml")
    } else {
        home().join(".config/zebrad.toml")
    }
}

pub fn default_editor() -> String {
    std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| if cfg!(target_os = "windows") { "notepad".into() } else { "nano".into() })
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// The last `max_bytes` of a file, split into lines (the first, possibly partial, line dropped).
pub fn file_tail(path: &Path, max_bytes: u64) -> Vec<String> {
    let Ok(mut f) = std::fs::File::open(path) else { return vec![format!("cannot open {}", path.display())] };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(max_bytes);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    let mut lines: Vec<String> = String::from_utf8_lossy(&buf).lines().map(strip_ansi).collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    lines
}

pub fn log_lines(src: &LogSource, lines: usize) -> Vec<String> {
    match src {
        LogSource::File(p) => {
            let all = file_tail(p, 4 << 20);
            all[all.len().saturating_sub(lines)..].to_vec()
        }
        #[cfg(target_os = "linux")]
        LogSource::Journal(unit) => {
            match Command::new("journalctl")
                .args(["-u", unit, "--no-pager", "-o", "short-iso", "-n", &lines.to_string()])
                .output()
            {
                Ok(out) => String::from_utf8_lossy(&out.stdout).lines().map(strip_ansi).collect(),
                Err(e) => vec![format!("journalctl failed: {e}")],
            }
        }
        _ => vec!["No log source. Start the TUI with --log-file <path to the zebrad log>.".into()],
    }
}

/// Newest log line containing `needle`. zebrad prints some facts, like its finalizer address,
/// only at startup.
pub fn last_line_with(src: &LogSource, needle: &str) -> Option<String> {
    last_line_with_any(src, &[needle])
}

/// The newest line holding any of `needles`. Used where zebrad changed a line's wording between
/// releases (v22 logs logfmt events), so a journal that spans both still yields the current one.
pub fn last_line_with_any(src: &LogSource, needles: &[&str]) -> Option<String> {
    let pick = |lines: Vec<String>| lines.into_iter().rev().find(|l| needles.iter().any(|n| l.contains(n)));
    match src {
        LogSource::File(p) => pick(file_tail(p, 64 << 20)),
        #[cfg(target_os = "linux")]
        LogSource::Journal(unit) => {
            let run = |args: &[&str]| -> Vec<String> {
                Command::new("journalctl")
                    .args(["-u", unit, "-b", "--no-pager", "-o", "cat"])
                    .args(args)
                    .output()
                    .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(strip_ansi).collect())
                    .unwrap_or_default()
            };
            // journalctl may be built without pattern support; then scan recent lines instead.
            let pattern = needles.iter().map(|n| regex_escape(n)).collect::<Vec<_>>().join("|");
            pick(run(&["-g", &pattern, "-n", "1"])).or_else(|| pick(run(&["-n", "50000"])))
        }
        _ => None,
    }
}

/// What zebrad logs once at startup: its finalizer address, solver count and build commit.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct StartupFacts {
    pub finalizer_address: Option<String>,
    pub solvers: Option<String>,
    pub git_commit: Option<String>,
}

impl StartupFacts {
    fn take(&mut self, l: &str) {
        self.finalizer_address = self.finalizer_address.take().or_else(|| parse_finalizer(l));
        self.solvers = self.solvers.take().or_else(|| parse_solvers(l));
        self.git_commit = self.git_commit.take().or_else(|| parse_commit(l));
    }

    fn complete(&self) -> bool {
        self.finalizer_address.is_some() && self.solvers.is_some() && self.git_commit.is_some()
    }
}

/// The startup facts of the running node. `started` is the unit's `ExecMainStartTimestamp`: the
/// journal is then read forward from that moment, where the facts sit within the first few hundred
/// lines. That takes milliseconds, where a pattern search of a busy node's journal can take
/// minutes. Whatever is not found that way falls back to the search.
pub fn startup_facts(src: &LogSource, started: Option<&str>) -> StartupFacts {
    let mut facts = StartupFacts::default();
    #[cfg(target_os = "linux")]
    if let (LogSource::Journal(unit), Some(since)) = (src, started.filter(|s| !s.is_empty())) {
        use std::io::BufRead;
        const MAX_LINES: usize = 20_000;
        if let Ok(mut child) = Command::new("journalctl")
            .args(["-u", unit, "--since", since, "--no-pager", "-o", "cat"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            if let Some(out) = child.stdout.take() {
                for l in std::io::BufReader::new(out).lines().map_while(Result::ok).take(MAX_LINES) {
                    facts.take(&strip_ansi(&l));
                    if facts.complete() {
                        break;
                    }
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = started;
    if facts.finalizer_address.is_none() {
        facts.finalizer_address =
            last_line_with_any(src, &["finalizer address: ", FINALIZER_EVENT]).and_then(|l| parse_finalizer(&l));
    }
    if facts.solvers.is_none() {
        facts.solvers = last_line_with(src, "solver_count=").and_then(|l| parse_solvers(&l));
    }
    if facts.git_commit.is_none() {
        facts.git_commit = last_line_with_any(src, &["git commit: ", STARTED_EVENT]).and_then(|l| parse_commit(&l));
    }
    facts
}

/// One peer on the v18 network as the node's status line reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct NetPeer {
    /// The peer's short identity, as the node prints it.
    pub id: String,
    pub finalized: Option<u64>,
    pub tip: Option<u64>,
}

/// The node's view of the v18 network. v18 has no RPC for its peers; zebrad logs this line every
/// few seconds instead:
/// `tip height: Some(169382), finalized height: Some(169376), peers: ["hTDw1w@169376/169382", ..]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetView {
    pub tip: Option<u64>,
    pub finalized: Option<u64>,
    pub peers: Vec<NetPeer>,
}

const NET_LINE: &str = "new_network: tip height: ";

/// The latest v18 network status line from the last minute of the log, or `None` when there is
/// none (a node before v18, a stopped node, or no readable log).
pub fn net_view(src: &LogSource) -> Option<NetView> {
    let lines = match src {
        LogSource::File(p) => file_tail(p, 2 << 20),
        #[cfg(target_os = "linux")]
        LogSource::Journal(unit) => Command::new("journalctl")
            .args(["-u", unit, "--since", "-60s", "--no-pager", "-o", "cat"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(strip_ansi).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    lines.iter().rev().find_map(|l| parse_net_view(l))
}

fn parse_net_view(l: &str) -> Option<NetView> {
    let rest = &l[l.find(NET_LINE)? + NET_LINE.len() - "tip height: ".len()..];
    // `Some(123)` or `None`.
    let field = |name: &str| -> Option<u64> {
        let v = &rest[rest.find(name)? + name.len()..];
        v.strip_prefix("Some(")?.split(')').next()?.parse().ok()
    };
    let peers = match rest.find("peers: [") {
        Some(i) => {
            let list = &rest[i + 8..];
            let list = &list[..list.find(']').unwrap_or(list.len())];
            list.split(',')
                .filter_map(|e| {
                    let e = e.trim().trim_matches('"');
                    let (id, heights) = e.rsplit_once('@')?;
                    let (fin, tip) = heights.split_once('/')?;
                    Some(NetPeer { id: id.to_string(), finalized: fin.parse().ok(), tip: tip.parse().ok() })
                })
                .collect()
        }
        None => Vec::new(),
    };
    Some(NetView { tip: field("tip height: "), finalized: field("finalized height: "), peers })
}

/// v22 logs logfmt events: `event=finalizer.address ... address=zfinv1...` and
/// `event=node.started ... commit=0293681`. Earlier releases log `finalizer address: zfinv1...` and
/// `git commit: 68a076c`.
const FINALIZER_EVENT: &str = "event=finalizer.address";
const STARTED_EVENT: &str = "event=node.started";

/// Escapes `needle` for journalctl's PCRE `--grep`.
fn regex_escape(needle: &str) -> String {
    needle.chars().fold(String::new(), |mut s, c| {
        if "\\.^$|?*+()[]{}".contains(c) {
            s.push('\\');
        }
        s.push(c);
        s
    })
}

/// The value of logfmt field `key` (unquoted values only, which is how zebrad writes these).
fn logfmt_value<'a>(l: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!(" {key}=");
    let i = l.find(&pat)? + pat.len();
    l[i..].split_whitespace().next()
}

fn parse_finalizer(l: &str) -> Option<String> {
    let rest = if l.contains(FINALIZER_EVENT) {
        logfmt_value(l, "address")?
    } else {
        let i = l.find("finalizer address: ")?;
        &l[i + 19..]
    };
    let addr: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    addr.starts_with("zfin").then_some(addr)
}

/// The git commit zebrad was built from, from the `git commit: 68a076c` line it logs at startup.
fn parse_commit(l: &str) -> Option<String> {
    let rest = if l.contains(STARTED_EVENT) {
        logfmt_value(l, "commit")?
    } else {
        let i = l.find("git commit: ")?;
        &l[i + 12..]
    };
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    (hex.len() >= 7).then_some(hex.to_ascii_lowercase())
}

fn parse_solvers(l: &str) -> Option<String> {
    let i = l.find("solver_count=")?;
    Some(l[i + 13..].split_whitespace().next()?.to_string())
}

pub fn disk_usage_bytes(path: &str) -> Option<u64> {
    fn walk(p: &Path) -> u64 {
        let Ok(meta) = std::fs::symlink_metadata(p) else { return 0 };
        if !meta.is_dir() {
            return meta.len();
        }
        std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| walk(&e.path())).sum()).unwrap_or(0)
    }
    let p = Path::new(path);
    p.exists().then(|| walk(p))
}

pub fn cpu_count() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

/// SIGTERM the main process. With `Restart=always` systemd brings it back after `RestartSec`,
/// which makes this a restart that needs no root.
pub fn quick_restart(pid: &str) -> Result<(), String> {
    if pid.is_empty() || pid == "0" {
        return Err("the node is not running".into());
    }
    #[cfg(target_os = "linux")]
    {
        let status = Command::new("kill").args(["-TERM", pid]).status().map_err(|e| e.to_string())?;
        if status.success() { Ok(()) } else { Err(format!("kill -TERM {pid} failed")) }
    }
    #[cfg(not(target_os = "linux"))]
    Err("quick restart needs systemd (Linux)".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_v18_network_status_line() {
        let l = "2026-11-18T01:24:32.405398Z  INFO zebra_state::new_network: tip height: Some(169382), finalized height: Some(169376), peers: [\"hTDw1w@169376/169382\", \"-MlOCo@168816/168915\", \"a@b@?/7\"]";
        let v = parse_net_view(l).unwrap();
        assert_eq!((v.tip, v.finalized), (Some(169382), Some(169376)));
        assert_eq!(v.peers.len(), 3);
        assert_eq!(v.peers[1], NetPeer { id: "-MlOCo".into(), finalized: Some(168816), tip: Some(168915) });
        assert_eq!(v.peers[2], NetPeer { id: "a@b".into(), finalized: None, tip: Some(7) });
        let v = parse_net_view("new_network: tip height: None, finalized height: None, peers: []").unwrap();
        assert_eq!(v, NetView::default());
        assert!(parse_net_view("tip height: Some(1)").is_none());
    }

    #[test]
    fn reads_startup_facts_from_log_lines() {
        let mut f = StartupFacts::default();
        for l in [
            "git commit: 97e7f10",
            "2026-11-05T13:13:15Z  INFO zebrad::commands::start: finalizer address: zfinv1Abc_d-9 more",
            "INFO zebrad::components::miner: launching mining tasks with parallel solvers solver_count=6 low_priority=true",
            "git commit: 0000000",
        ] {
            f.take(l);
        }
        assert_eq!(f.git_commit.as_deref(), Some("97e7f10"));
        assert_eq!(f.finalizer_address.as_deref(), Some("zfinv1Abc_d-9"));
        assert_eq!(f.solvers.as_deref(), Some("6"));
        assert!(f.complete());
    }

    #[test]
    fn reads_startup_facts_from_v22_logfmt_lines() {
        let mut f = StartupFacts::default();
        for l in [
            r#"ts=2026-12-20T23:28:21.135Z level=INFO event=node.started target=zebrad::application message="Starting zebrad" version=6.2.3 network=UnknownTestnet commit=0293681 state_version=32.1.0"#,
            r#"ts=2026-12-20T23:28:21.869Z level=INFO event=tracing.message target=zebrad::components::miner message="launching mining tasks with parallel solvers" solver_count=1 low_priority=true skip_pow=false"#,
            "ts=2026-12-20T23:28:21.869Z level=INFO event=finalizer.address target=zebrad::commands::start address=zfinv1Abc_d-9",
        ] {
            f.take(l);
        }
        assert_eq!(f.git_commit.as_deref(), Some("0293681"));
        assert_eq!(f.finalizer_address.as_deref(), Some("zfinv1Abc_d-9"));
        assert_eq!(f.solvers.as_deref(), Some("1"));
        // a message that merely mentions a commit or an address is not the startup event
        assert_eq!(parse_commit(r#"ts=x level=INFO event=other message="m" commit=abcdef1"#), None);
        assert_eq!(regex_escape("event=finalizer.address"), "event=finalizer\\.address");
    }
}
