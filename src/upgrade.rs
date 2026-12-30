//! Node software version, the scheduled network upgrades, and the node's end of support.
//!
//! v15 brought FeaturenetUpgrade1 at PoW height 55,296: new bonds must be a power of 10 zats, and
//! `staking_command` became `wallet_staking_action`. v17 brings FeaturenetUpgrade2 at 165,000: BFT
//! decides by a strict two-thirds quorum, and fat pointers and carried headers are checked harder.
//! v18 brings FeaturenetUpgrade3 at 189,000: a staking action on an existing bond names the bond's
//! current version, the txid of the last transaction that created or acted on it (the node's wallet
//! fills it in). v18 also replaces the peer-to-peer network, and a v18 node cannot talk to a v17 one.
//! v19 brings FeaturenetUpgrade4 at 213,000: a bond can be withdrawn only once the block that
//! unbonded it is final (and, as before, in a later staking period than the unbond).
//! v20 schedules no fork and keeps v19's protocol version, so only the build commit tells the two
//! apart. It moves `secret.seed` out of the chain cache and renames the cache, which takes a one-time
//! `zebrad migrate-seed`; after that the node must not go back to v19.
//! v21 also schedules no fork, keeps the protocol version and v20's data directory, and talks to
//! v20 nodes: upgrading from v20 is a binary swap. From v21 `getpeerinfo` lists the peers the node
//! is connected to on the v18 network, and BFT blocks are called trailing finality certificates
//! (TFCs) in its logs.
//! v22 ships FeaturenetUpgrade5 (protocol 170,169) without scheduling it, and still talks to v21
//! nodes. It moves the state database from format 31 to 32 in place on its first start (v21
//! cannot open it afterwards) and keeps the record of what the finalizer key signed in
//! `tenderlink.wal` beside `secret.seed`. Its logs are logfmt (`ts=... level=INFO event=...`).
//! v23 schedules no upgrade either and keeps v22's database format and protocol version. It lets a
//! node take the featurenet slash rule from its config without a resync (see `SLASH_RULE`).
//! A node that does not know an upgrade is cut off by its peers once the chain reaches it.

use serde_json::Value;

/// A hard fork, with the first release that schedules it and the protocol version that release
/// advertises.
pub struct Fork {
    pub name: &'static str,
    pub height: u64,
    pub release: &'static str,
    pub protocol: u64,
}

/// In activation order.
pub const FORKS: &[Fork] = &[
    Fork { name: "FeaturenetUpgrade1", height: 55_296, release: "v15", protocol: 170_165 },
    Fork { name: "FeaturenetUpgrade2", height: 165_000, release: "v17", protocol: 170_166 },
    Fork { name: "FeaturenetUpgrade3", height: 189_000, release: "v18", protocol: 170_167 },
    Fork { name: "FeaturenetUpgrade4", height: 213_000, release: "v19", protocol: 170_168 },
];

const UPGRADE2: &Fork = &FORKS[1];

/// The newest node release. It can be newer than the release of the newest fork.
pub const LATEST_RELEASE: &str = "v23";

/// Blocks before its end of support at which the TUI (and zebrad, from v23) starts warning: a week
/// of the featurenet's 25 s blocks.
const EOS_WARN_BLOCKS: u64 = 7 * 3_456;

/// What this node reports about an upgrade, read from `getblockchaininfo.upgrades`.
pub struct Upgrade {
    pub height: u64,
    pub active: bool,
}

pub fn scheduled(chain: &Value, fork: &Fork) -> Option<Upgrade> {
    let ups = chain.get("upgrades")?.as_object()?;
    ups.values().find(|u| u.get("name").and_then(Value::as_str) == Some(fork.name)).map(|u| Upgrade {
        height: u.get("activationheight").and_then(Value::as_u64).unwrap_or(fork.height),
        active: u.get("status").and_then(Value::as_str) == Some("active"),
    })
}

/// True when the node runs a release that knows `fork`: it schedules it or speaks its protocol.
fn knows(info: &Value, chain: &Value, fork: &Fork) -> bool {
    scheduled(chain, fork).is_some() || info.get("protocolversion").and_then(Value::as_u64).is_some_and(|p| p >= fork.protocol)
}

/// True when the node runs v15 or later, so it takes `wallet_staking_action` and power-of-10 bonds.
pub fn node_is_v15(info: &Value, chain: &Value) -> bool {
    knows(info, chain, &FORKS[0])
}

/// True when the node runs v19 or later, where a withdrawal waits for the unbonding block to be
/// final once FeaturenetUpgrade4 is active.
pub fn node_is_v19(info: &Value, chain: &Value) -> bool {
    knows(info, chain, &FORKS[3])
}

/// True when the node runs v18 or later, whose peers are on the new network rather than the legacy
/// Zcash one that `getpeerinfo` reports.
pub fn node_is_v18(info: &Value, chain: &Value) -> bool {
    knows(info, chain, &FORKS[2])
}

/// Where the chain's own activation height is known, it wins over the built-in one.
fn fork_height(chain: &Value, fork: &Fork) -> u64 {
    scheduled(chain, fork).map_or(fork.height, |u| u.height)
}

/// Whether BFT decides by the strict quorum, floor(2n/3)+1, rather than 2f+1. The roster that votes
/// on the next BFT height is the stake at the PoW block BFT finalized last, so the rule follows the
/// finalized height across FeaturenetUpgrade2.
pub fn strict_quorum(chain: &Value, finalized: Option<u64>) -> bool {
    finalized.is_some_and(|f| f >= fork_height(chain, UPGRADE2))
}

/// Commits of the upstream release tags (`ShieldedLabs/crosslink_monolith`). Where two tags share a
/// commit, the final release is listed first so it wins.
const RELEASES: &[(&str, &str)] = &[
    ("v23", "d3e79b7d4d928c375806709bd244418472e72637"),
    ("v22", "029368143069ee334c022c8a4d991368ee508ad5"),
    ("v21", "ced7cd076dcb638ed9360de763ed57cfcf8c5f4a"),
    ("v20", "f6e3d28c954b42a89932fb3e35623e341ef01631"),
    ("v19", "93f44c75cec78f70a2d40d866726988e06d64ad4"),
    ("v18", "8ea914c0c6a351147474f3ec71e01b14ca30c3fd"),
    ("v17", "3fb7a038d69d3681f4e22e44e240a0f032b2ad53"),
    ("v17_rc1", "97e7f10ef673b14c114cb7c94f5a94986347a429"),
    ("v16", "1dd0b12ddea75dfb0f8f8749b900c9dbb35eb353"),
    ("v15", "68a076cf3c866c339a89b5684eccea64a4229d7a"),
    ("v14", "eca0207c19469df3abd9da8290bf0aea94da8642"),
    ("v13", "807b995223b6e663cad4cb9890f4ade7dd320295"),
    ("v12", "6d19ec06268ec6f92db0f01e290540032666ef20"),
    ("v12_rc1", "82c5ab383320bbcefffc747217d3381a0fce9bf6"),
    ("s2v11", "2c346b29c06ec19cd5ad4e58752d531888342157"),
    ("s2v10", "b2373576294fc6db1f4254d785c2e5c1a2cf24fe"),
    ("s2v9", "164d7bee065462b627aaa7b030619e82b22f6c75"),
    ("s2v8", "52082e07d8326dda47c69f2994d68e2088aff778"),
];

/// The newest release family the node belongs to, from the forks it knows ("v18", "v15"), or
/// `None` when it predates them all.
fn family(info: &Value, chain: &Value) -> Option<&'static str> {
    FORKS.iter().rev().find(|f| knows(info, chain, f)).map(|f| f.release)
}

/// The node's release: by name when its build commit is a release tag, otherwise from what it
/// reports over RPC. The commit comes from the node's startup log, so it is only known when the
/// TUI can read that log.
pub fn node_release(commit: Option<&str>, info: &Value, chain: &Value) -> String {
    let family = match family(info, chain) {
        Some(r) => format!("{r} or later"),
        None => format!("before {}", FORKS[0].release),
    };
    if let Some(c) = commit.filter(|c| c.len() >= 7) {
        if let Some((tag, _)) = RELEASES.iter().find(|(_, full)| full.starts_with(c)) {
            return format!("{tag} (commit {})", &c[..7]);
        }
        return format!("{family}, untagged build (commit {})", &c[..c.len().min(7)]);
    }
    if info.is_null() {
        return "-".into();
    }
    format!("{family} (from its protocol version)")
}

/// Short form for the title bar: the tag alone when known.
pub fn node_release_short(commit: Option<&str>, info: &Value, chain: &Value) -> Option<String> {
    let c = commit.filter(|c| c.len() >= 7)?;
    RELEASES.iter().find(|(_, full)| full.starts_with(c)).map(|(tag, _)| tag.to_string()).or_else(|| {
        Some(match family(info, chain) {
            Some(r) => format!("{r}+"),
            None => format!("pre-{}", FORKS[0].release),
        })
    })
}

/// The release this node must be upgraded to when it lacks a scheduled fork. The newest release
/// covers every fork before it.
pub fn needed_release(info: &Value, chain: &Value) -> Option<&'static str> {
    let newest_fork = FORKS[FORKS.len() - 1].release;
    (!info.is_null() && family(info, chain) != Some(newest_fork)).then_some(LATEST_RELEASE)
}

/// The tagged release this node runs, when its build commit is one.
fn tagged_release(commit: Option<&str>) -> Option<&'static str> {
    let c = commit.filter(|c| c.len() >= 7)?;
    RELEASES.iter().find(|(_, full)| full.starts_with(c)).map(|(tag, _)| *tag)
}

/// A note for a node on a tagged release older than the newest one that no fork forces it off yet.
/// Untagged builds are not named: their commit says nothing about which release they follow.
pub fn newer_release(commit: Option<&str>, info: &Value, chain: &Value) -> Option<String> {
    let tag = tagged_release(commit)?;
    if tag == LATEST_RELEASE || info.is_null() || needed_release(info, chain).is_some() {
        return None;
    }
    Some(if tag == "v19" {
        format!(
            "{LATEST_RELEASE} is out. From v20 the node keeps secret.seed outside the chain cache: stop the node, back \
             up its data directory and secret.seed, run `zebrad migrate-seed` once, then start it with the slash rule in \
             zebrad.toml (see the README)"
        )
    } else if matches!(tag, "v20" | "v21" | "v22") {
        format!(
            "{LATEST_RELEASE} is out: no migration. Stop the node, back up, swap the binary, put the slash rule in \
             zebrad.toml and start it. Keep secret.seed and tenderlink.wal in place (see the README)"
        )
    } else {
        format!("{LATEST_RELEASE} is out; this node runs {tag}")
    })
}

/// A slash fork rule, as `[[crosslink.slashforks]]` in `zebrad.toml` holds it.
pub struct SlashRule {
    pub pow_activation_height: u64,
    pub bft_certificate_height: u64,
    pub terminated_finalizers: &'static [&'static str],
}

/// The rule published with v23 that restarts finality after the stall of December 24. No release
/// up to v23 has it built in: a node runs it only when its config holds it, and one without it
/// follows the chain up to the block before `pow_activation_height` and then stands still.
pub const SLASH_RULE: SlashRule = SlashRule {
    pow_activation_height: 311_040,
    bft_certificate_height: 206_950,
    terminated_finalizers: &["b8c5272fe6d34980ba6e8aa88d65a6cbf3daabaabea80bdd51a5a5d3bce30c9e"],
};

/// What the node's config says about `SLASH_RULE`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RuleInConfig {
    Present,
    /// A rule for the same BFT height that is not the published one. Nodes holding different rules
    /// do not count each other's votes.
    Differs,
    Missing,
}

/// Looks for `SLASH_RULE` in the text of a `zebrad.toml`; `None` when it does not parse.
pub fn rule_in_config(text: &str) -> Option<RuleInConfig> {
    use toml_edit::{DocumentMut, Item, TableLike, Value};
    let doc = text.parse::<DocumentMut>().ok()?;
    let crosslink = doc.get("crosslink").and_then(Item::as_table_like);
    // Older configs call the list `hardforks`, and zebrad still reads that name.
    let list = crosslink.and_then(|c| c.get("slashforks").or_else(|| c.get("hardforks")));
    let rules: Vec<&dyn TableLike> = match list {
        Some(Item::ArrayOfTables(a)) => a.iter().map(|t| t as &dyn TableLike).collect(),
        Some(Item::Value(Value::Array(a))) => {
            a.iter().filter_map(Value::as_inline_table).map(|t| t as &dyn TableLike).collect()
        }
        _ => Vec::new(),
    };
    let int = |t: &dyn TableLike, key: &str| t.get(key).and_then(Item::as_integer).and_then(|n| u64::try_from(n).ok());
    let mut same_height = rules.into_iter().filter(|t| int(*t, "bft_certificate_height") == Some(SLASH_RULE.bft_certificate_height)).peekable();
    if same_height.peek().is_none() {
        return Some(RuleInConfig::Missing);
    }
    let all_match = same_height.all(|t| {
        let finalizers: Option<Vec<&str>> =
            t.get("terminated_finalizers").and_then(Item::as_array).map(|a| a.iter().filter_map(Value::as_str).collect());
        int(t, "pow_activation_height") == Some(SLASH_RULE.pow_activation_height)
            && finalizers.as_deref() == Some(SLASH_RULE.terminated_finalizers)
    });
    Some(if all_match { RuleInConfig::Present } else { RuleInConfig::Differs })
}

/// One line on the slash rule, and whether it needs attention. `None` when the config could not be
/// checked, or when the node is past the rule's height without it in the config: it could only get
/// there with the rule, so a release that has it built in must be running.
pub fn slash_rule_line(rule: Option<RuleInConfig>, tip: u64, avg_block_secs: Option<f64>) -> Option<(String, bool)> {
    let height = SLASH_RULE.pow_activation_height;
    let left = height.saturating_sub(tip);
    match rule? {
        RuleInConfig::Present if left == 0 => Some((format!("in zebrad.toml, active since {height}; keep it there unedited"), false)),
        RuleInConfig::Present => Some((
            format!("in zebrad.toml (read at node start); blocks cite the new TFCs from {height} ({left} blocks{})", eta(left, avg_block_secs)),
            false,
        )),
        RuleInConfig::Differs => Some((
            format!("! the rule in zebrad.toml for BFT height {} is not the published one (see the README)", SLASH_RULE.bft_certificate_height),
            true,
        )),
        RuleInConfig::Missing if left == 0 => None,
        RuleInConfig::Missing => Some((
            format!(
                "! not in zebrad.toml: without it the node stands still at {} ({} blocks{}); see the README",
                height - 1,
                left - 1,
                eta(left - 1, avg_block_secs)
            ),
            true,
        )),
    }
}

pub fn is_power_of_10(mut n: u64) -> bool {
    if n == 0 {
        return false;
    }
    while n % 10 == 0 {
        n /= 10;
    }
    n == 1
}

/// The powers of 10 just below and just above `n` (the same value twice when `n` is one).
pub fn nearest_powers_of_10(n: u64) -> (u64, u64) {
    let mut lo = 1u64;
    while lo.checked_mul(10).is_some_and(|x| x <= n) {
        lo *= 10;
    }
    let hi = if lo == n { lo } else { lo.saturating_mul(10) };
    (lo, hi)
}

fn eta(blocks: u64, avg_block_secs: Option<f64>) -> String {
    match avg_block_secs {
        Some(secs) if secs > 0.0 => {
            let at = chrono::Utc::now() + chrono::Duration::seconds((blocks as f64 * secs) as i64);
            format!(", about {}", at.format("%Y-%m-%d %H:%M UTC"))
        }
        _ => String::new(),
    }
}

/// One line for status panels, and whether it needs attention. It names the next upgrade, or
/// the last one once all are active, and warns when the node lacks one.
pub fn status_line(info: &Value, chain: &Value, tip: u64, avg_block_secs: Option<f64>) -> (String, bool) {
    if info.is_null() {
        return ("-".into(), false);
    }
    for fork in FORKS {
        let height = fork_height(chain, fork);
        let known = knows(info, chain, fork);
        let active = scheduled(chain, fork).is_some_and(|u| u.active) || tip >= height;
        match (known, active) {
            (false, true) => {
                return (
                    format!("! this node predates {} and the network forked at {height}: upgrade the node software", fork.release),
                    true,
                )
            }
            (false, false) => {
                return (
                    format!(
                        "! this node predates {}: upgrade before height {height} ({} blocks{}) or it is cut off",
                        fork.release,
                        height - tip,
                        eta(height - tip, avg_block_secs)
                    ),
                    true,
                )
            }
            (true, false) => {
                return (
                    format!("{} at {height} in {} blocks{} (node is ready)", fork.name, height - tip, eta(height - tip, avg_block_secs)),
                    false,
                )
            }
            (true, true) => {}
        }
    }
    let last = &FORKS[FORKS.len() - 1];
    (format!("{} active since {}", last.name, fork_height(chain, last)), false)
}

/// When this node release stops running, from `getdeprecationinfo`, and whether that is close.
/// zebrad refuses to run past this height, so the node must be upgraded before it.
pub fn end_of_support(deprecation: &Value, tip: u64, avg_block_secs: Option<f64>) -> Option<(String, bool)> {
    let h = deprecation.get("end_of_service")?.get("block_height")?.as_u64()?;
    if tip >= h {
        return Some((format!("! reached at {h}: this release no longer runs, upgrade the node software"), true));
    }
    let left = h - tip;
    let warn = left <= EOS_WARN_BLOCKS;
    Some((format!("{}height {h} ({left} blocks{})", if warn { "! " } else { "" }, eta(left, avg_block_secs)), warn))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chain(forks: &[(&str, u64, &str)]) -> Value {
        let ups: serde_json::Map<String, Value> = forks
            .iter()
            .enumerate()
            .map(|(i, (name, h, st))| (i.to_string(), json!({"name": name, "activationheight": h, "status": st})))
            .collect();
        json!({ "upgrades": ups })
    }

    #[test]
    fn powers_of_10() {
        for (n, ok) in [(0, false), (1, true), (10, true), (11, false), (1_000_000_000, true), (64_996_300_000, false)] {
            assert_eq!(is_power_of_10(n), ok, "{n}");
        }
        assert_eq!(nearest_powers_of_10(1_250_000_000), (1_000_000_000, 10_000_000_000));
        assert_eq!(nearest_powers_of_10(100), (100, 100));
        assert_eq!(nearest_powers_of_10(7), (1, 10));
    }

    #[test]
    fn names_the_node_release_from_its_commit() {
        let v15 = (json!({"protocolversion": 170165}), json!({}));
        assert_eq!(node_release(Some("68a076c"), &v15.0, &v15.1), "v15 (commit 68a076c)");
        assert_eq!(node_release(Some("1dd0b12d"), &v15.0, &v15.1), "v16 (commit 1dd0b12)");
        assert_eq!(node_release(Some("eca0207c19"), &json!({"protocolversion": 170160}), &json!({})), "v14 (commit eca0207)");
        assert!(node_release(Some("1234567"), &v15.0, &v15.1).starts_with("v15 or later, untagged"));
        assert_eq!(node_release(None, &v15.0, &v15.1), "v15 or later (from its protocol version)");
        assert_eq!(node_release_short(Some("68a076c"), &v15.0, &v15.1).as_deref(), Some("v15"));
        assert_eq!(node_release_short(None, &v15.0, &v15.1), None);
        let v17 = (json!({"protocolversion": 170166}), json!({}));
        assert_eq!(node_release(Some("97e7f10"), &v17.0, &v17.1), "v17_rc1 (commit 97e7f10)");
        assert!(node_release(Some("1234567"), &v17.0, &v17.1).starts_with("v17 or later, untagged"));
        assert_eq!(node_release_short(Some("1234567"), &v17.0, &v17.1).as_deref(), Some("v17+"));
        assert_eq!(node_release(Some("3fb7a03"), &v17.0, &v17.1), "v17 (commit 3fb7a03)");
        let v18 = (json!({"protocolversion": 170167}), json!({}));
        assert_eq!(node_release(Some("8ea914c0"), &v18.0, &v18.1), "v18 (commit 8ea914c)");
        assert_eq!(node_release_short(Some("1234567"), &v18.0, &v18.1).as_deref(), Some("v18+"));
        let v19 = (json!({"protocolversion": 170168}), json!({}));
        assert_eq!(node_release(Some("93f44c75"), &v19.0, &v19.1), "v19 (commit 93f44c7)");
        assert_eq!(node_release(Some("f6e3d28"), &v19.0, &v19.1), "v20 (commit f6e3d28)");
        assert_eq!(node_release_short(Some("f6e3d28c"), &v19.0, &v19.1).as_deref(), Some("v20"));
        assert_eq!(node_release(Some("ced7cd0"), &v19.0, &v19.1), "v21 (commit ced7cd0)");
        assert_eq!(node_release_short(Some("ced7cd07"), &v19.0, &v19.1).as_deref(), Some("v21"));
        assert_eq!(node_release(Some("0293681"), &v19.0, &v19.1), "v22 (commit 0293681)");
        assert_eq!(node_release(Some("d3e79b7"), &v19.0, &v19.1), "v23 (commit d3e79b7)");
        assert_eq!(node_release_short(Some("d3e79b7d"), &v19.0, &v19.1).as_deref(), Some("v23"));
    }

    #[test]
    fn walks_the_upgrades_in_order() {
        let v16 = json!({"protocolversion": 170165});
        let v16_chain = chain(&[("FeaturenetUpgrade1", 55_296, "active")]);
        let (line, warn) = status_line(&v16, &v16_chain, 131_000, None);
        assert!(warn && line.contains("predates v17") && line.contains("165000"), "{line}");
        let (line, warn) = status_line(&v16, &v16_chain, 166_000, None);
        assert!(warn && line.contains("network forked at 165000"), "{line}");
        assert_eq!(needed_release(&v16, &v16_chain), Some("v23"));

        let v17 = json!({"protocolversion": 170166});
        let v17_chain = chain(&[("FeaturenetUpgrade1", 55_296, "active"), ("FeaturenetUpgrade2", 165_000, "pending")]);
        let (line, warn) = status_line(&v17, &v17_chain, 131_000, None);
        assert!(!warn && line.starts_with("FeaturenetUpgrade2 at 165000 in 34000 blocks"), "{line}");
        let (line, warn) = status_line(&v17, &v17_chain, 169_000, None);
        assert!(warn && line.contains("predates v18") && line.contains("189000 (20000 blocks"), "{line}");
        assert_eq!(needed_release(&v17, &v17_chain), Some("v23"));

        let v18 = json!({"protocolversion": 170167});
        let v18_chain = chain(&[
            ("FeaturenetUpgrade1", 55_296, "active"),
            ("FeaturenetUpgrade2", 165_000, "active"),
            ("FeaturenetUpgrade3", 189_000, "pending"),
        ]);
        let (line, warn) = status_line(&v18, &v18_chain, 169_000, None);
        assert!(!warn && line.starts_with("FeaturenetUpgrade3 at 189000 in 20000 blocks"), "{line}");
        let (line, warn) = status_line(&v18, &v18_chain, 190_000, None);
        assert!(warn && line.contains("predates v19") && line.contains("213000 (23000 blocks"), "{line}");
        assert_eq!(needed_release(&v18, &v18_chain), Some("v23"));

        let v19 = json!({"protocolversion": 170168});
        let v19_chain = chain(&[
            ("FeaturenetUpgrade1", 55_296, "active"),
            ("FeaturenetUpgrade2", 165_000, "active"),
            ("FeaturenetUpgrade3", 189_000, "active"),
            ("FeaturenetUpgrade4", 213_000, "pending"),
        ]);
        let (line, warn) = status_line(&v19, &v19_chain, 190_000, None);
        assert!(!warn && line.starts_with("FeaturenetUpgrade4 at 213000 in 23000 blocks"), "{line}");
        let (line, warn) = status_line(&v19, &v19_chain, 213_000, None);
        assert!(!warn && line == "FeaturenetUpgrade4 active since 213000", "{line}");
        assert_eq!(needed_release(&v19, &v19_chain), None);
        assert!(node_is_v19(&v19, &v19_chain) && !node_is_v19(&v18, &v18_chain));

        // v20 to v23 schedule no fork of their own: an older node is told about v23, but not told
        // to upgrade. A v19 node still needs v20's seed migration; later ones only swap binaries.
        // All of them need the slash rule.
        let note = newer_release(Some("93f44c7"), &v19, &v19_chain).unwrap();
        assert!(note.starts_with("v23 is out") && note.contains("migrate-seed") && note.contains("slash rule"), "{note}");
        for v in ["f6e3d28", "ced7cd0", "0293681"] {
            let note = newer_release(Some(v), &v19, &v19_chain).unwrap();
            assert!(note.starts_with("v23 is out") && note.contains("no migration") && note.contains("slash rule") && note.contains("tenderlink.wal") && !note.contains("migrate-seed"), "{note}");
        }
        assert_eq!(newer_release(Some("d3e79b7"), &v19, &v19_chain), None);
        assert_eq!(newer_release(Some("1234567"), &v19, &v19_chain), None);
        assert_eq!(newer_release(None, &v19, &v19_chain), None);
        // A node a fork has left behind gets the upgrade warning instead.
        assert_eq!(newer_release(Some("8ea914c"), &v18, &v18_chain), None);

        let v14 = json!({"protocolversion": 170160});
        let (line, warn) = status_line(&v14, &json!({"upgrades": {}}), 50_000, None);
        assert!(warn && line.contains("predates v15"), "{line}");
        assert!(!node_is_v15(&v14, &json!({"upgrades": {}})));
        assert!(node_is_v15(&v14, &v16_chain));
    }

    #[test]
    fn finds_the_slash_rule_in_the_config() {
        let published = r#"
[crosslink]
seed_file = "/x"

[[crosslink.slashforks]]
pow_activation_height = 311040
bft_certificate_height = 206950
terminated_finalizers = ["b8c5272fe6d34980ba6e8aa88d65a6cbf3daabaabea80bdd51a5a5d3bce30c9e"]
"#;
        assert_eq!(rule_in_config(published), Some(RuleInConfig::Present));
        assert_eq!(rule_in_config(&published.replace("slashforks", "hardforks")), Some(RuleInConfig::Present));
        assert_eq!(rule_in_config(&published.replace("311040", "311041")), Some(RuleInConfig::Differs));
        assert_eq!(rule_in_config(&published.replace("b8c5", "b8c6")), Some(RuleInConfig::Differs));
        assert_eq!(rule_in_config(&published.replace("206950", "206951")), Some(RuleInConfig::Missing));
        let inline = r#"crosslink.slashforks = [{ pow_activation_height = 311040, bft_certificate_height = 206950, terminated_finalizers = ["b8c5272fe6d34980ba6e8aa88d65a6cbf3daabaabea80bdd51a5a5d3bce30c9e"] }]"#;
        assert_eq!(rule_in_config(inline), Some(RuleInConfig::Present));
        for none in ["", "[crosslink]\n", "[crosslink]\nslashforks = []\n"] {
            assert_eq!(rule_in_config(none), Some(RuleInConfig::Missing), "{none}");
        }
        // The rule pasted under a leftover `slashforks = []` is a duplicate key; zebrad refuses it too.
        assert_eq!(rule_in_config(&published.replace("seed_file = \"/x\"", "slashforks = []")), None);
    }

    #[test]
    fn says_what_the_slash_rule_means_for_the_node() {
        let (line, warn) = slash_rule_line(Some(RuleInConfig::Present), 311_000, None).unwrap();
        assert!(!warn && line.contains("from 311040 (40 blocks)"), "{line}");
        let (line, warn) = slash_rule_line(Some(RuleInConfig::Missing), 311_000, None).unwrap();
        assert!(warn && line.contains("stands still at 311039 (39 blocks)"), "{line}");
        assert!(slash_rule_line(Some(RuleInConfig::Missing), 311_039, None).unwrap().1);
        assert!(slash_rule_line(Some(RuleInConfig::Missing), 311_040, None).is_none());
        assert!(!slash_rule_line(Some(RuleInConfig::Present), 311_040, None).unwrap().1);
        assert!(slash_rule_line(Some(RuleInConfig::Differs), 320_000, None).unwrap().1);
        assert!(slash_rule_line(None, 1, None).is_none());
    }

    #[test]
    fn strict_quorum_follows_the_finalized_height() {
        let c = chain(&[("FeaturenetUpgrade2", 165_000, "pending")]);
        assert!(!strict_quorum(&c, None));
        assert!(!strict_quorum(&c, Some(164_999)));
        assert!(strict_quorum(&c, Some(165_000)));
    }

    #[test]
    fn reads_end_of_support() {
        let d = json!({"end_of_service": {"block_height": 188_376, "estimated_time": 1_795_349_488}});
        let (line, warn) = end_of_support(&d, 131_000, None).unwrap();
        assert!(!warn && line == "height 188376 (57376 blocks)", "{line}");
        assert!(end_of_support(&d, 185_000, None).unwrap().1);
        assert!(end_of_support(&d, 188_376, None).unwrap().0.contains("no longer runs"));
        assert!(end_of_support(&json!(null), 1, None).is_none());
    }
}
