# crosslink-tui

A terminal front end for running a [Crosslink](https://github.com/ShieldedLabs/crosslink_monolith)
`zebrad` node: a menu on the left and one panel at a time on the right. It works in any terminal,
including tmux, on Linux, macOS and Windows.

It does not change the node. Everything goes through what the node already exposes: its JSON-RPC
endpoint, its `zebrad.toml`, its logs and, on Linux, its systemd unit.

## Panels

| Panel | What it does |
|---|---|
| Basic Status | Node release (for example v23) and a note when a newer one is out, sync state, peers, disk use, chain tip, the FeaturenetUpgrade4 countdown, whether the slash rule is in the node's config, the height at which this node release stops running, BFT finality summary, mempool, wallet balances |
| Peers and Sync | Peers on the network (from v18) with their finalized and tip heights next to yours, how many are at your finalized height, behind or ahead; legacy Zcash peers if that network is on; BFT peers |
| Mining | Edit the internal miner's payout address, threads, enabled and low-priority settings; shows running solvers and any GPU solver configured in systemd. Mining health: blocks found in the last hour and day, share of blocks and the Sol/s it implies, and, from the node's logs, accepted and rejected submits, blocks orphaned after acceptance, solutions discarded before submit, and GPU solver failures |
| Staking | Staking window, roster with each finalizer's address (yours marked), stake to a roster finalizer or to this node; list your bonds and unbond, withdraw or retarget them; merge small notes (v19); raw staking-action editor. Enforces power-of-10 bond amounts and offers the nearest valid amounts |
| Top Stakers | Bonded-stake ranking from the public cTAZ roster (`ctaz.cash`), with a bar for each finalizer. Shows how old the ranking is and greys it out once it passes the index's own freshness limit. A `seat` column shows actual committee membership from the node's voting roster, kept separate from bonded rank |
| BFT Finality | Health, BFT height/round/step, finality gap and quorum power; finality trend (decisions per 10 minutes and per hour, time per decision, a finality-gap sparkline); per-finalizer votes; round diagnosis; a block browser for any decided BFT block. Works on any node through `get_tfl_recency_status`; the diagnostic RPCs add health checks, power and round detail |
| Config | Every value in `zebrad.toml`: edit, add, remove, save, reload, or open in `$EDITOR` |
| Node Control | Service state; start, stop and restart with `sudo systemctl`, or a quick restart without sudo (Linux with systemd) |
| Logs | Live node logs with filters (warnings, mining, staking/BFT, wallet) |
| Version Info | Node release and the Zebra version it is based on, protocol version, network upgrade status, end of support, binary, config, unit and drop-in files, finalizer address, which extra RPCs the node has |

The header shows the node's release (for example `Crosslink Node v23`), its status and its BFT
height (`BFT STALLED` after 5 minutes without a decision). It also shows `UPGRADE NODE TO v23` when
a fork has left the node behind, `CHECK SLASH RULE` when the node's config lacks the slash rule or
holds a different one, `NODE RELEASE NEAR END OF SUPPORT` in the week before the node
release stops running, and `v23 AVAILABLE` on a node that runs an older tagged release.

Config saves keep comments and layout, write a timestamped `.bak` next to the file first, and refuse
to overwrite a file that changed on disk. Staking actions and node start/stop/restart ask for
confirmation, with Cancel selected by default.

## Node v23

The TUI targets node release v23 (`ShieldedLabs/crosslink_monolith`, tag `v23`). v23 schedules no
network upgrade, talks to v22 nodes and keeps v22's database format. Its purpose is to restart
finality, which stopped on December 24 at block 290,822, without a resync. What is new in v23:

| | What it means | What the TUI does |
|---|---|---|
| The slash rule | Finality restarts under a rule each operator adds to `zebrad.toml`; no release up to v23 has it built in. Blocks cite the new TFCs from block 311,040, about December 29 21:30 UTC. A node without the rule stands still at 311,039 | Basic Status and Version Info say whether the config holds the published rule; the header shows `CHECK SLASH RULE` when it is missing or different. The TUI never adds it for you |
| No resync to take the rule | On its first start with the rule, v23 drops the decisions the rule replaces and rejoins BFT | The Staking & BFT log filter shows those lines |
| Finalizers sign nothing below BFT height 206,950 | A finalizer with the rule takes those heights from its peers | Nothing |
| `tenderlink.aside` | On that first start a finalizer's record of what it signed from 206,950 up may move to this file, beside `secret.seed` and `tenderlink.wal` | Nothing; keep the three together |
| RPC fixes | A request without valid credentials gets an HTTP 401, not a dropped connection; ZEC amounts round to the nearest zatoshi | The status line already names a refused cookie |
| End of support at height 340,834 | v23 refuses to run past it, about January 7 UTC. Releases now warn one week and halt two weeks after their release height | Basic Status and Version Info show the height and an ETA; the header warns in the last week |

### The slash rule

This is the rule published in the [v23 release notes](https://github.com/ShieldedLabs/crosslink_monolith/releases/tag/v23).
Take it from there and check it against this copy. A rule that differs by one character is a different
rule, and nodes holding different rules do not count each other's votes:

```toml
[[crosslink.slashforks]]
pow_activation_height = 311040
bft_certificate_height = 206950
terminated_finalizers = ["b8c5272fe6d34980ba6e8aa88d65a6cbf3daabaabea80bdd51a5a5d3bce30c9e"]
```

Adopting it is each operator's choice. If the config already has a `slashforks = []` (or
`hardforks = []`) line under `[crosslink]`, delete that line first: with both, the node does not
start. zebrad reads the config when it starts, so restart the node after adding the rule.

The TUI checks the config file, not the running node, and reads it again every few seconds. With
`--rpc` and no `--config` it does not check, since the local config may not be that node's.

Carried over from v22:

| | What it means | What the TUI does |
|---|---|---|
| Logs are logfmt | Every line is `ts=... level=INFO event=... message="..." key=value`. Per-block events need `filter = "info,zebra_state::new_network=debug"` in `[tracing]` | The finalizer address, build commit, mining results and log filters read both formats. The Logs panel shortens each line to `time LEVEL event: message fields` |
| FeaturenetUpgrade5 is in the code, unscheduled | It switches block commitments to commit to a TFC's vote data apart from its signatures. A later release will name its height; until then nothing changes on the network. v22 advertises protocol version 170,169 | Version Info shows the protocol version. The fork countdown appears once a release schedules it |
| State database format 32 | The first start moves the v21 database (format 31) to format 32 in place and backfills FlyClient proof data in the background; no resync. v21 cannot open the database afterwards | Nothing; back up the data directory before upgrading if you may roll back |
| Finalizer signing record moves beside the seed | `tenderlink.wal`, the record of what the finalizer key signed at each recent height, now lives next to `secret.seed` instead of in the state, so deleting the state to resync no longer loses it. The first start moves the records over | Nothing; back it up with `secret.seed` |
| Transport limits | Defaults of 64 inbound and 32 outbound sessions and 10,000 packets per second each way. Set them in `[state]` (`network_max_stp_inbound_connections`, `network_max_stp_outbound_connections`, `network_stp_upload_pps`, `network_stp_download_pps`, `network_max_bft_addresses`) or on the `zebrad start` command line | Nothing; edit them in Config |
| Internal miner off by default | A config without `[mining] internal_miner` no longer mines | Mining shows the setting; set it to `true` in Config to keep mining |
| More log chatter | The transport prints its pacing (`queue clamp`, `congestion event`, `drain probe`) several times a second, and the wallet warns `wallet.voting_power_mismatch` for every roster member on every fetch (the roster carries no per-bond amounts for it to check) | "Hide repeated sync chatter" in Logs hides both |
| Wallet | Refuses a withdrawal before its staking day and shows the node's reason for a rejected transaction; a waiting send no longer shows as failed at each new block | Nothing; the TUI shows the node's error text |
| End of support at height 342,376 | v22 refuses to run past it, about January 7 UTC, so upgrade to v23 before then | Basic Status and Version Info show the height and an ETA; the header warns in the last week |

Carried over from v21:

| | What it means | What the TUI does |
|---|---|---|
| `getpeerinfo` and `getinfo` count the real peers | Before v21 they reported 0 from v18 on. `getpeerinfo` now lists each connected peer's address and state; its other fields keep their defaults | Peers and Sync lists them, and Connected Peers falls back to `getinfo` when the node log is not readable, so a remote node shows its peers too |
| BFT blocks are now trailing finality certificates (TFCs) | The node's logs, GUI and `export-chain` say TFC. RPC names and fields keep "bft" (`get_tfl_*`, `fat_pointer_to_bft_block`). TFC hashes print in stored order everywhere | The BFT block browser is labelled with both names, and the staking/BFT log filter also matches "TFC" |
| Peer bandwidth caps | `[state] network_max_upload_bytes_per_second` and `network_max_download_bytes_per_second`, 0 (no cap) by default. Over a cap, blocks and transactions wait; votes always go | Nothing; edit them in Config |
| Withdraw waits are shown in the wallet | A bond being unstaked cannot be withdrawn until the chain allows it | Staking already explains the rule, and the Withdraw confirmation repeats it |
| Payments from others' staking transactions | No longer show the payer's bond as yours | Nothing; My bonds reads `wallet_staking_positions` |
| End of support at height 287,484 (v21) | A v21 node refuses to run past 287,484, about December 22 UTC, so upgrade to v23 before then | The header warns in the last week |

Carried over from v20:

| | What it means | What the TUI does |
|---|---|---|
| The seed moves out of the chain cache | `secret.seed` now lives at `<application data directory>/crosslink/<chain>/secret.seed` (`~/.local/share/crosslink/crosslink_featurenet_20261001/secret.seed` on Linux), and the chain cache is renamed from `crosslink_featurenet_20260929_staking3d` to `crosslink_featurenet_20261001`. A config that sets `[state] cache_dir` must also set `[crosslink] seed_file` to an absolute path outside the cache. `zebrad migrate-seed` does the move once | Nothing to change: disk use is measured over the whole `cache_dir`. A node on v19 shows `v22 AVAILABLE` and a note with the migration steps |
| Keys printed byte-reversed everywhere | The roster RPCs now print finalizer keys and bond txids byte-reversed, like every other RPC and the node's logs. Keys an RPC prints can be passed back as they are | The TUI matches keys in either order, so it works with v19 and v20 nodes |
| Finalizer addresses in more RPCs | `wallet_staking_positions` and `get_tfl_recency_status` gain a `finalizer_addresses` map from key to `zfinv1...` address | My bonds names each bond's target by address and marks your own finalizer; the BFT Finality vote table names finalizers by address and marks this node with `*` |
| `wallet_staking_action` answers with an object | `{"txid", "kind", "bond_key"}`, in place of a string that was not valid JSON | The confirmation after a staking action lists the transaction, action and bond key |
| End of support at height 262,984 (v20) | A v20 node refuses to run past 262,984, about December 15 UTC, so upgrade to v23 before then | The header warns in the last week |

Carried over from v19:

| | What it means | What the TUI does |
|---|---|---|
| Hard fork `FeaturenetUpgrade4` at PoW height 213,000 | Nodes not on v19 are cut off at the fork. From it, a bond can be withdrawn only once the block that unbonded it is final, and still in a later staking period than the unbond. While finality is stalled, withdrawals wait | Basic Status and Version Info show the fork height with an ETA. Staking explains the rule, and the Withdraw confirmation repeats it. The node's `withdrawable` list does not check finality, so a listed bond can still be refused |
| End of support at height 237,014 (v19) | A v19 node refuses to run past 237,014, so upgrade to v23 before then | The header warns in the last week |
| `wallet_merge_notes` | New RPC: merges up to 20 eligible shielded notes into one, for a fee. A bond or send can spend only a fixed number of notes, and the wallet's error says to merge first. The merged note needs 3 confirmations | Staking has a Merge notes button, and offers to merge when a staking action fails for that reason |
| Lightwallet listen address | `[crosslink] lightwallet_server_listen_addr` and `lightwallet_server_ready_port` are new, optional settings | Nothing; the TUI does not use the lightwallet server |

Carried over from v18 and earlier:

| | What it means | What the TUI does |
|---|---|---|
| New peer-to-peer network | A v18 node cannot talk to a v17 one. PoW sync, BFT votes and transactions all travel over one UDP port | Peers and Sync lists the v18 peers and compares their heights with yours |
| One network port | `[state] network_local_port` sets the port, and `0` picks a random one on every start. `[network] public_address` now supplies only the IP to advertise. Pin the port if your router forwards one | Nothing; edit it in Config |
| Legacy Zcash network off by default | Before v21, `getpeerinfo` lists nothing and `getinfo` reports 0 connections | Connected Peers counts v18 peers instead, from the status line the node logs every few seconds (systemd journal or `--log-file`), or from `getpeerinfo` on v21 |
| Config fields removed | `[crosslink]` rejects unknown fields, so a node whose config still has `disable_zaino` does not start. `bft_peers` is ignored: BFT finds its peers over the new network | Delete stale fields in Config |
| Hard fork `FeaturenetUpgrade3` at PoW height 189,000 (v18) | Nodes not on v18 are cut off at the fork. From it, a staking action on an existing bond names the bond's current version (the txid of the last transaction that created or acted on it); the node's wallet fills that in | Basic Status and Version Info show the fork height with an ETA from recent block times. Staking actions are unchanged |
| `get_tfl_roster_with_addresses` | New RPC: the voting roster with each finalizer's `zfinv1...` address, which `get_tfl_roster_zats` leaves empty | The Staking roster uses it, so you can stake to any roster finalizer |
| RPC cookie auth is on by default (since v17) | Every RPC without zebrad's cookie is refused with HTTP 401 | The TUI sends the cookie (see below) |
| Strict BFT quorum (since FeaturenetUpgrade2) | A decision needs more than two thirds of the active stake, `floor(2n/3)+1`. Finality stalls until finalizers holding that much stake run a release that can talk to each other | The vote table and the extra-RPC patch compute the quorum the way the node does |
| Bonds must be a power of 10 zats | 1, 10, 100, 1000 cTAZ and so on. Unbonding and withdrawing take any amount | Staking refuses other amounts and offers the nearest valid ones; Fill max picks the largest that fits |
| Staking RPC is `wallet_staking_action` | It takes the action as a JSON object; `target_finalizer` is the finalizer's `zfinv1...` address | Staking actions use it |

### RPC cookie

With cookie auth on, zebrad writes a new cookie each time it starts, to `.cookie` in `[rpc]
cookie_dir`. That defaults to zebrad's cache directory, `~/.cache/zebra` on Linux, which is not
`[state] cache_dir`. The TUI reads the cookie again on every call, so a node restart does not break
it. `--rpc-cookie PATH` points it elsewhere, for example at a cookie copied from another machine.
If the node refuses the cookie, or there is none, the status line says which.

With `[rpc] enable_cookie_auth = false` in the node config, the TUI sends no cookie. Your own
scripts that call the RPC need the cookie when auth is on, for example:

```sh
curl -s -u "$(cat ~/.cache/zebra/.cookie)" -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","method":"getblockcount","params":[],"id":1}' http://127.0.0.1:8232
```

### Upgrading the node from v22, v21 or v20

1. Stop the node.
2. Back up its data directory (`[state] cache_dir`) and the folder holding `secret.seed`.
3. Put the v23 binary in place (build tag `v23`, or use the release binary for your platform).
4. Add [the slash rule](#the-slash-rule) to `zebrad.toml`, exactly as published, before the first
   start.
5. Start the node. No resync is needed. From v20 or v21, the first start also moves the state
   database to format 32 in place and writes `tenderlink.wal` beside `secret.seed`.
6. Version Info should show `v23` and the slash rule as `in zebrad.toml`.

If the log says the node `cannot follow BFT under the configured rules until it is synced again`,
stop it, delete `state` and `non_finalized_state` in the data directory, and start v23 again with
the rule. The release notes list the other startup messages.

If you run a finalizer:

- Do not delete `tenderlink.wal`, also not for a resync. Without it the finalizer can sign old
  heights a second time.
- Never put back an older copy of `tenderlink.wal` or `tenderlink.aside`, from a backup or another
  machine. Backups made before the upgrade are for investigation only.
- Once v23 has started with the rule, always start it with the rule, unedited, and do not go back
  to v22. A finalizer started even once without it stops voting at BFT height 206,950 for good.

### Upgrading the node from v19

Upgrade to v20's layout first, then run v23:

1. Build v23 from source (tag `v23`), or use the release binary for your platform. v23 has the
   same `migrate-seed` command as v20.
2. Stop the node. Back up its data directory (`[state] cache_dir`, `~/.cache/zebra` by default) and
   `secret.seed`, which is in the chain folder inside it.
3. If your config sets `[state] cache_dir`, add an absolute path outside the cache under
   `[crosslink]`, for example:

   ```toml
   [crosslink]
   seed_file = "/home/you/.local/share/crosslink/crosslink_featurenet_20261001/secret.seed"
   ```

4. Run `zebrad -c /path/to/zebrad.toml migrate-seed` exactly once, with the v23 binary and the same
   config and environment the node uses (no `-c` if you use no config). It renames the chain folder,
   moves the seed and checks the copy before removing the old one; if anything is off it changes
   nothing and says why.
5. Back up the seed again at its new location.
6. Put the v23 binary in place, add [the slash rule](#the-slash-rule) to `zebrad.toml`, and start the
   node as usual. It resumes from the renamed folder; no
   resync is needed. Version Info should show `v23`.

Do not go back to v19 after migrating: v19 would not find the seed and would start over with a new
seed and an empty chain. To roll back, restore the backup from step 2 and remove `seed_file`.

### Upgrading the node from v18 or v17

First upgrade to v19 the way the v19 release describes (from v17: delete `disable_zaino` from
`[crosslink]` and set `[state] network_local_port`), or go straight to the v23 binary and follow
the v19 steps above, adding those config changes. The chain cache resumes in place either way.

Finality waits until finalizers holding more than two thirds of the stake have upgraded, while PoW
blocks keep coming. BFT Finality shows who is voting.

## Platforms

| | Linux (systemd) | macOS, Windows, Linux without systemd |
|---|---|---|
| Status, peers, mining, staking, top stakers, BFT, config panels | yes | yes |
| Logs and finalizer address | from the unit's journal, or `--log-file` | from `--log-file` |
| Start, stop, restart | yes | no: start and stop zebrad yourself |

## Install

Download the archive for your platform from the
[releases page](https://github.com/USCMig/crosslink-tui/releases), unpack it, and run
`crosslink-tui` (`crosslink-tui.exe` on Windows). On macOS, if Gatekeeper blocks the unsigned
binary, run `xattr -d com.apple.quarantine crosslink-tui` once.

To build from source instead (Rust 1.85 or newer):

```sh
cargo build --release
./target/release/crosslink-tui
```

## Run

```sh
tmux new -A -s crosslink crosslink-tui                        # Linux, node run by systemd
crosslink-tui --config ./zebrad.toml --log-file ./zebrad.log  # node started by hand
```

Options:

```
--config PATH    zebrad.toml to manage (default: the -c path in the systemd unit's ExecStart,
                 else zebrad's default location for this OS)
--rpc URL        node JSON-RPC endpoint (default: http://<[rpc] listen_addr>)
--rpc-cookie PATH
                 zebrad's RPC auth cookie (default: <[rpc] cookie_dir>/.cookie, else
                 ~/.cache/zebra/.cookie on Linux; not used when enable_cookie_auth = false)
--log-file PATH  read node logs from this file (default on Linux: the unit's journal)
--service NAME   systemd unit running zebrad, Linux only (default: zebra-crosslink)
--read-only      watch only: no staking actions, config edits or start/stop/restart
--miner-address ADDR   payout address whose blocks count as this miner's (default: [mining] miner_address)
```

### Read-only mode

`--read-only` turns the TUI into a monitor. It hides every control that changes something (staking
and bond actions, config edits and saves, `$EDITOR`, start, stop and restart) and refuses those
actions even if one is reached another way. The header shows `READ-ONLY`. Use it to watch a node
that scripts or other tools already manage, or a node on another machine through `--rpc`.

```sh
crosslink-tui --read-only
crosslink-tui --read-only --rpc http://10.0.0.5:8232 --rpc-cookie ./node.cookie   # a remote node
```

A remote node needs `[rpc] listen_addr` reachable from this machine, and its cookie copied over when
cookie auth is on. Logs and service control need the TUI on the node's machine.

zebrad's default config locations are `~/.config/zebrad.toml` (Linux),
`~/Library/Preferences/zebrad.toml` (macOS) and `%APPDATA%\zebrad.toml` (Windows). To get a log file
when you start zebrad yourself, redirect its output, for example `zebrad start > zebrad.log 2>&1`.

## Requirements

- A Crosslink `zebrad` v23 node with RPC enabled (v22, v21, v20 and v19 still work). Every panel runs on the upstream release; six of
  the RPCs the TUI can use are extras the upstream release does not have (see below).
- Linux service control: the node runs as a systemd unit (default name `zebra-crosslink`), and the
  user running the TUI can read its journal (for example, as a member of `adm` or
  `systemd-journal`).

## Node RPCs

These RPCs ship with v23: `getinfo`, `getblockchaininfo`, `getblockheader`, `getblockhash`,
`getblock`, `getmininginfo`, `getmempoolinfo`, `getpeerinfo`, `getdeprecationinfo`,
`get_tfl_roster_with_addresses` (`get_tfl_roster_zats` on older nodes), `get_tfl_final_block_height_and_hash`, `get_tfl_recency_status`,
`wallet_staking_positions`, `wallet_spendable_funds`, `wallet_staking_action` and `wallet_merge_notes`.

These six are **not part of the upstream release**. The TUI uses them when the node has them, and
otherwise falls back or says on screen which one is missing:

| RPC | Used for | Without it |
|---|---|---|
| `get_tfl_finality_status` | Finality health, quorum power and diagnosis | Height, round, step and a stall check come from `get_tfl_recency_status` |
| `get_tfl_quorum_status` | Per-finalizer power, online state and votes | A vote table from `get_tfl_recency_status` and the roster |
| `get_tfl_round_diagnosis` | Proposal and vote state of each round | Shown as not available |
| `get_tfl_bft_internal_stats` | BFT internal stats; BFT peers in Peers and Sync | Shown as not available |
| `get_tfl_bft_block` | The BFT block (TFC) browser | Shown as not available |
| `get_wallet_sync_status` | Wallet scan height and balances | Balances come from `wallet_spendable_funds` and `wallet_staking_positions`; the scan height is not shown |

Version Info lists which of the six the connected node is missing.

## Adding the extra RPCs to your node

[`node-patches/v23-extra-rpcs.patch`](node-patches/v23-extra-rpcs.patch) adds all six to a v23
node (`v22-extra-rpcs.patch`, `v21-extra-rpcs.patch`, `v20-extra-rpcs.patch`, `v19-extra-rpcs.patch`, `v18-extra-rpcs.patch` and `v17-extra-rpcs.patch` are kept for older nodes). It only reads
state the node already keeps and changes no consensus, networking or wallet behaviour. Its quorum
figures follow the strict quorum from FeaturenetUpgrade2, as consensus does.
It touches six files: `tenderlink/src/lib.rs`, `wallet/src/lib.rs`, and in `zebra-crosslink/`:
`zebra-crosslink/src/lib.rs`, `zebra-rpc/src/methods.rs`, `zebra-state/src/crosslink.rs` and
`zebra-state/src/new_network/bft.rs`.

1. Get the v23 source, or go to your existing checkout:

   ```sh
   git clone https://github.com/ShieldedLabs/crosslink_monolith
   cd crosslink_monolith
   git checkout v23
   ```

2. Apply the patch from the repository root. The check step changes nothing; it only reports
   whether the patch fits:

   ```sh
   git apply --check /path/to/crosslink-tui/node-patches/v23-extra-rpcs.patch
   git apply /path/to/crosslink-tui/node-patches/v23-extra-rpcs.patch
   ```

   If your checkout has its own changes in those files and the check fails, try
   `git apply -3 ...`, which applies what it can and leaves conflict markers for you to resolve.

3. Rebuild the node:

   ```sh
   cd zebra-crosslink
   cargo build --release -p zebrad
   ```

4. Run the new `target/release/zebrad` in place of the old binary, with the same config, and
   restart the node (for example from the TUI's Node Control panel). Your chain state and wallet
   are untouched.

5. Check it worked: Version Info should show `Extra RPCs (not upstream): all present`, or from a
   shell (drop `-u ...` if cookie auth is off):

   ```sh
   curl -s -u "$(cat ~/.cache/zebra/.cookie)" -H 'Content-Type: application/json' \
     -d '{"jsonrpc":"2.0","method":"get_tfl_finality_status","params":[],"id":1}' \
     http://127.0.0.1:8232
   ```

A later node release may already include these RPCs, or may need the patch updated.

## Keys

| Key | Action |
|---|---|
| Up/Down | Move through the menu; the panel follows |
| Enter | Go into the panel |
| Tab / arrows | Move between controls |
| Esc | Close a dialog, or go back to the menu |
| Q | Quit |

## Notes

- **Mining health:** blocks found are read from the chain (the coinbase payee of about the last day
  of blocks), so they work against a remote node too; pass `--miner-address` if its config is not
  local. Submit results, orphans, discarded solutions and GPU solver state come from the node's
  logs, so they need the TUI on the node's machine or `--log-file`. zebrad logs every submit as
  "successfully mined a new block" whatever the verdict, so the counts use its `success=` value.
  A few discarded solutions an hour are normal: they are the built-in CPU solver's known bad
  solutions, which the node's own check throws away before submitting.
- **Data age:** if the node's RPC stops answering, the header shows `NOT LIVE` and node panels say
  how long ago their values were last current. The Top Stakers ranking shows the block and time the
  index observed, and is marked `EXPIRED` once it is older than the index's `max_age_seconds`
  (75 seconds today), because a failed refresh keeps the previous list on screen.
- **Restarts:** Start, Stop and Restart run `sudo systemctl ...`. The TUI steps aside so you can type
  your sudo password, then comes back. Quick restart sends SIGTERM to the node and relies on the
  unit's `Restart=always` to bring it back.
- **Staking window:** the window shown in the Staking panel uses the feature net defaults: a
  10368-block period with a 3456-block window at its start.
- **Finality trend:** the trend numbers come from what the TUI has watched since it started, so they
  fill in over the first hour. The block browser reads any decided BFT block by height.
- **Startup facts:** the finalizer address, solver count and build commit come from lines zebrad
  writes to its log at startup (logfmt events from v22, plain text before). With systemd, the TUI reads the journal forward from the moment the
  node started, which stays fast however busy the journal is.
- **Node release:** when the build commit is an upstream release tag, the TUI names the release
  (`v23 (commit d3e79b7)`); a build with local patches on top of a tag still reports the tag's
  commit. Without the log (a remote node), the release is inferred from the protocol version and the
  upgrades the node schedules (`v19 or later`). v20 and v21 have the same protocol version as v19, and v23 the same as v22, so only
  the commit tells them apart, and the `v23 AVAILABLE` note needs it. `zebrad build` (`v6.2.3`) is the Zebra version
  Crosslink is based on, not the Crosslink release.
- **Network peers:** on v18 to v21, Peers and Sync reads the status line the node logs every few
  seconds, which also carries each peer's heights. Like the startup facts, it needs the TUI on the
  node's machine or `--log-file`. v22 and v23 no longer log that line, so their peers come from
  `getpeerinfo` (addresses and state, no heights), as do a remote v21 node's; v18 to v20 have no RPC
  for their peers, so a remote node on those shows none. Peers are compared by height only: a peer at
  your finalized height has not been checked to hold the same block, but with finality working
  every honest node agrees on the finalized blocks.
- **One outbound request:** the Top Stakers page fetches the public roster document at
  `https://ctaz.cash/v14/api/roster` about every 45 seconds. It is a plain GET that sends no node or
  wallet data, but that site sees your IP address. Every other panel talks only to your own node.

## Releases

Pushing a tag such as `v0.5.6` runs `.github/workflows/release.yml`, which builds Linux (x86_64,
aarch64), macOS (Apple Silicon, Intel) and Windows (x86_64) binaries and attaches them to a GitHub
release for that tag.

## License

MIT. See [LICENSE](LICENSE).
