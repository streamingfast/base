## v1.7.0-fh3.1

### Changed

* Rebased on upstream Base `v1.7.0` (with `v1.5.7`), recommended for Base mainnet and Base Sepolia
  with no deadline. It moves `base-reth-node` to reth `v2.8.1`. Uses `streamingfast/reth`
  `base-v2.8.1-fh3.1` and `streamingfast/evm` `v0.39.0-sf`; `firehose-tracer` stays on
  5.7.0 and the Firehose block model is unchanged.
* Upstream renames EIP-8130 transactions (type `0x79`) to Base transactions and removes the
  Keystore, so `account_changes` only carries delegation entries and `sender_auth` only k1
  signatures. They are still traced as `TRX_TYPE_ACCOUNT_ABSTRACTION`.
* Upstream adds gas-limit billing, gated by Everest (not scheduled on any Base network): every
  non-deposit transaction is billed and reported for its whole gas limit, with no gas refund. A
  Base transaction whose payer is also the block beneficiary now records its tip as a fee reward
  instead of a gas refund.

### Removed

* Remove `--firehose-flashblocks-url` and the partial-block streamer behind it. Upstream removes
  flashblocks support from the node, and Base publishes no flashblocks since Denim. A node started
  with the flag now fails to parse its arguments. Upstream also removes `--flashblocks-url`,
  `--websocket-url`, `--max-pending-blocks-depth` and `--flashblocks.ping-interval`.

## v1.5.6-fh3.1-2

### Changed

* Raise the engine backfill threshold default to 320 blocks (about 64s at 200ms blocks, was reth's
  32), with a 640-block buffer. With full pruning a pipeline cycle takes ~13s, which let more than
  32 blocks pile up, so the node never left backfill and stayed behind the chain head. Full pruning
  (`--full`) works again; override with `--engine.backfill-threshold`. Uses `streamingfast/reth`
  `release/base-2.x` at `7d774052` (streamingfast/reth#116).

## v1.5.6-fh3.1-1

### Fixed

* Blocks replayed by staged sync now advertise the node's finalized block as LIB, or the block
  itself when it's at or below the finalized block. Before, every replayed block reported itself
  as final. On OP Stack, a node more than 32 blocks behind backfills up to the unsafe head, so a
  reader catching up after a restart or stall reported unsafe, reorgable blocks as final and
  pushed LIB past the chain's real finalized head. Uses `streamingfast/reth`
  `release/base-2.x` at `202ac0fe` (streamingfast/reth#110).

## v1.5.6-fh3.1

### Changed

* Rebased on upstream Base `v1.5.6`, recommended for Base mainnet and Base Sepolia with no
  deadline. Uses `streamingfast/reth` `base-v2.5.2.11-fh3.1`; `firehose-tracer` stays on 5.7.0 and
  the Firehose block model is unchanged.
* Upstream exempts deposit transactions from the EIP-7825 transaction gas limit cap during
  execution. The root call of a deposit with a gas limit above 16,777,216 now gets the whole gas
  limit minus the intrinsic gas, and its `gas_used` is only the gas it used.

## v1.5.5-fh3.1

### Changed

* Rebased on upstream Base `v1.5.5`, recommended for Base mainnet and Base Sepolia: it fixes the
  `eth_call` latency regression of `v1.5.4`. Uses `streamingfast/reth` `base-v2.5.2.11-fh3.1`;
  `firehose-tracer` stays on 5.7.0 and the Firehose block model is unchanged.
* Upstream returns `--engine.memory-block-buffer-target` of `base-reth-node` to 5 blocks (70 in
  `v1.5.4`). After an unclean shutdown the node still executes again and emits again the FIRE BLOCK
  lines of up to about 70 blocks, now fewer on average.

## v1.5.4-fh3.1

### Changed

* Rebased on upstream Base `v1.5.4` (with `v1.5.2` and `v1.5.3`), recommended for synchronization
  and block propagation at 200 ms block times. Uses `streamingfast/reth` `base-v2.5.2.11-fh3.1`;
  `firehose-tracer` stays on 5.7.0 and the Firehose block model is unchanged.
* Upstream raises the engine persistence defaults of `base-reth-node` to 70 blocks
  (`--engine.persistence-threshold`, `--engine.memory-block-buffer-target`) and 160 blocks
  (`--engine.persistence-backpressure-threshold`). After an unclean shutdown the node executes
  the blocks it held in memory again and emits their FIRE BLOCK lines again: up to about 14 s of
  chain at 200 ms blocks, instead of about 1 s.

## v1.5.1-fh3.1

### Changed

* Rebased on upstream Base `v1.5.1`. It schedules the Denim hardfork on Base mainnet at
  2026-11-05 18:00:00 UTC, so mainnet operators must run this release before then.
  `streamingfast/reth` stays on `base-v2.5.2.8-fh3.1-2` and `firehose-tracer` on 5.7.0; the
  Firehose block model is unchanged.
* From Denim on, Base publishes no flashblocks, so a node started with `--firehose-flashblocks-url`
  emits no partial blocks after the activation; full blocks come every 200 ms instead.

## v1.5.0-fh3.1-2

### Added

* Firehose traces EIP-8130 transactions (type `0x79`, enabled by Everest) as
  `TRX_TYPE_ACCOUNT_ABSTRACTION`, instead of stopping the node. The transaction's own fields are in
  `TransactionTrace.account_abstraction_trx_input`, with each signed call linked to the call that
  executed it, and `committed_phases` is in `TransactionReceipt.account_abstraction_trx_output`.
  The calls of a phase that reverted are `state_reverted`, including the ones that succeeded before
  it, while the phases that committed keep their state even though the transaction is `FAILED`.
  The payer's gas purchase and refund, the fee payouts, the nonce increment, the nonce manager
  writes and the delegation code are recorded on the root call.
  The Keystore account changes Zenith enables (EIP-8130 create and config change entries) are
  recorded in `account_changes`, and a sender that signs with a P-256, WebAuthn or delegate
  authenticator has its authentication in `sender_auth` instead of `v`, `r` and `s`.

### Changed

* Uses `streamingfast/reth` `base-v2.5.2.8-fh3.1-2` and `firehose-tracer` 5.7.0, which add the
  account abstraction tracing above.

## v1.5.0-fh3.1-1

### Changed

* The `<timestamp_unix_nano>` field of each FIRE BLOCK line, which becomes the Firehose block time,
  now has millisecond precision from Denim on, so consecutive 200 ms blocks get distinct times. It
  comes from the Denim schedule, which consensus requires the BaseTime deposit to match. Pre-Denim
  blocks keep whole seconds. The Ethereum block header's `timestamp` is unchanged.

## v1.5.0-fh3.1

### Changed

* Rebased on upstream Base `v1.5.0` and `streamingfast/reth` `base-v2.5.2.8-fh3.1` (Base's reth
  fork `base-v2.5.2.8` plus Firehose). Base Sepolia operators must run this release before the
  Denim hardfork on 2026-10-21 18:00:00 UTC. Denim produces blocks every 200 ms, so up to 5
  consecutive Firehose blocks share the same header `timestamp`; every block gets a BaseTime
  deposit at transaction index 1.

### Fixed

* Firehose now emits the state Base writes before a block's transactions without going through the
  EVM, which the tracer could not see. The Denim activation block now carries the BaseTime
  predeploy install: a block-level code change for `0xc0D3C0d3C0d3C0D3c0d3C0d3c0D3C0d3c0d30030`,
  and a system call from `0xfffffffffffffffffffffffffffffffffffffffe` to
  `0x4200000000000000000000000000000000000030` holding its implementation slot write. The Canyon
  `create2deployer` install and the Everest nonce manager code are emitted the same way.

### Known issues

* EIP-8130 transactions (type `0x79`) are enabled by the Everest upgrade, which an L1 signal can
  schedule without a new release. Firehose does not support them yet: the node stops on the first
  one with an error naming the transaction and its type. No network has scheduled Everest. See
  `ACTIVATIONS.md`.

## v1.4.2-fh3.1-2

### Changed

* The node no longer installs a Firehose execution extension (ExEx). It only emitted `FIRE INIT` and the genesis block; blocks are traced by the engine. Both are now emitted at startup before the consensus engine exists, so no block can be traced ahead of `FIRE INIT`. Unless another ExEx is enabled, the node stops writing the ExEx write-ahead log. `FIRE INIT` now reports the Base node version, as `reth base-1.4.2`, instead of the `reth-firehose` crate version.

### Fixed

* Firehose now emits the blocks a node builds from payload attributes alone (`no_tx_pool`). This is how the consensus node derives blocks from L1, for example when the node starts behind the chain and catches up from L1 data. These blocks were inserted already executed and skipped the engine validation that traces live blocks, so they were missing from the Firehose stream, which could not continue past the gap. Blocks received through `engine_newPayload` and blocks replayed by staged sync were not affected.

## v1.4.2-fh3.1-1

### Changed

* Firehose `Call.keccak_preimages` now keeps only the preimages that explain a storage slot written by the transaction: the hash is the storage key, the storage key is the hash plus a small offset (a struct field or array position), or the hash appears inside another kept preimage (up to 16 levels). Preimages of hashes that never lead to a written storage slot, and preimages over 256 bytes, are no longer recorded (see streamingfast/reth#57).
* Firehose limits the call input and return data a transaction records: past 50 MiB of internal call input or 25 MiB of return data, later calls keep only the 4-byte selector of their input and no return data, and set `Call.input_truncated` / `Call.return_data_truncated`. The root call is never cut, and a block that would still encode to more than 1 GiB has both limits halved until it fits (see streamingfast/reth#57).

## v1.4.2-fh3.1

### Changed

* Rebased on upstream Base `v1.4.2`. It schedules the Cobalt hardfork on Base mainnet at
  2026-09-30 18:00:00 UTC, so mainnet operators must run this release before then.
  `streamingfast/reth` stays on `base-v2.5.2.6-fh3.1`.

## v1.4.0-fh3.1-1

### Changed

* The Docker image is built on `firehose-ethereum` `v2.23.0`. The code is the same as
  `v1.4.0-fh3.1`.

## v1.4.0-fh3.1

### Changed

* Rebased on upstream Base `v1.4.0` and `streamingfast/reth` `base-v2.5.2.6-fh3.1` (Base's reth
  fork `base-v2.5.2.6` plus Firehose). Base Sepolia operators must run this release before the
  Cobalt hardfork on 2026-09-23 18:00:00 UTC.

* The new `base-builder-multiplex` payload service accepts the Firehose-wrapped EVM configuration
  and hands the unwrapped `BaseEvmConfig` to its basic payload builder, so payload building is the
  same as upstream.

### Added

* `base-system-tests --test firehose_cobalt_b20` runs the Cobalt precompile surfaces through the
  Firehose tracer on the Docker-backed stack: a B-20 seize, a scheduled and cancelled UI
  multiplier update, a composite policy and a call into the `NonceManager` precompile. It checks
  block invariants, that every traced receipt log equals the RPC receipt log, and a golden of the
  seize transaction.

### Notes

* Cobalt does not enable EIP-8130 transactions (type `0x79`). Upstream moved them behind the Zenith
  upgrade, which is `None` on every canonical chain, so tracing is unaffected on Base Sepolia and
  mainnet. The tracer would stop on a `0x79` transaction (the tx type has no Firehose mapping), so
  EIP-8130 tracing must be added before any network schedules Zenith.

## v1.3.2-fh3.1-1

### Changed

* Bumped `streamingfast/reth` to `base-v2.5.2.3-fh3.1-1`, which stops recording keccak preimages
  larger than 256 bytes. `Call.keccak_preimages` exists so a consumer can walk a storage slot back
  to the expression that produced it, and Solidity's slot derivations are small: 32 bytes for a
  dynamic array or a `bytes`/`string` longer than 31 bytes, 64 bytes for a mapping with a
  value-type key, and 32 bytes plus the key for a `mapping(string => V)`. 256 bytes covers all of
  those, with room for a 224-byte dynamic key. The large ones came from contracts hashing their own
  data and could reach 64 KiB each; they are dropped rather than truncated, since a truncated
  preimage no longer hashes back to its key.

## v1.3.2-fh3.1

### Changed

* Rebased on upstream Base `v1.3.2` and `streamingfast/reth` `base-v2.5.2.3-fh3.1` (Base's reth fork
  `base-v2.5.2.3` plus Firehose). Upstream removed Base's own engine validator, so live
  `engine_newPayload` blocks are now traced by reth's engine validator. `OpFirehoseEvmConfig`
  selects the OP hooks it installs (`OpPreTxAdjust`, `OpPostTxExtras`) through
  `reth_firehose::FirehoseLiveHooks`.

* Bumped `firehose-tracer`, `firehose-tracer-test` and `firehose-tracer-prestate` to `5.4.2`, which
  builds with alloy-genesis 2.3. `base-firehose-prestate` also carries the Denim upgrade timestamp
  into generated fixtures.

### Fixed

* Live-traced blocks now pass the state-root task its execution updates, run transactions in block
  order, and build the block access list, matching the untraced execution path.

### Added

* The live tracing regression test now checks the OP hooks: deposit nonces and `BaseFeeVault`
  fee credits in live-traced blocks.

## v1.2.0-fh3.2

### Fixed

* Stopped advertising a finalized block that is not an ancestor of the block being emitted
  (`streamingfast/reth` `base-v2.3.0-fh3.2`). Every `FIRE BLOCK` line carried the node's finalized
  head as of the moment the block executed, so a block from a side branch was published with a LIB
  number naming the canonical chain's block at that height; downstream marked it irreversible and
  then saw it replaced by the reorg. The advertised block is now clamped to the point where the
  emitted block's branch meets the canonical chain.

## v1.2.0-fh

### Added

* Added Firehose tracing-regression coverage for Base transactions: a prestate-driven test (block
  invariants + JSON projection golden) plus an end-to-end `base-system-tests` integration test
  tracing a B-20 precompile transfer. The chain-agnostic capture / invariants / projection / golden
  framework lives in the shared `firehose-tracer-test` crate (`evm-firehose-tracer-rs` `5.4.1`).

* Added `base-firehose-prestate` (`etc/tools/firehose-prestate`), a thin Base wrapper around
  `firehose-tracer-prestate` `5.4.1`, the chain-agnostic Rust port of
  `streamingfast/go-ethereum`'s `generate-prestate`. `generate` turns any mined Base mainnet or
  Sepolia transaction into a self-contained `prestate.json` that `run_prestate` replays through the
  tracer with no node and no Docker. Base supplies the chain-specific seam: the `BaseTxEnvelope`
  type, the genesis config re-projected from `ChainConfig` (the chain spec's own genesis drops
  every timestamped fork), the `L1Block` predeploy slots the OP L1-cost function reads outside the
  EVM journal, and the chain id. Without those L1 slots a replay computes a zero L1 fee.

* Added a `base_mainnet_replay` prestate case replaying Base mainnet transaction
  `0x32ecdb4e72df6ec331edb81256b58a768ba49d1e3e89a1a071b980a85d6b72c0` (block `49663794`, index
  `159`). Its golden was seeded from StreamingFast's production Firehose by the tool's `reference`
  subcommand (`sf.firehose.v2.Fetch/Block`), so the first run of the test compared the replay
  directly against production — and matched. That validation is a one-off proving the generator and
  the tracer agree with production; the golden is an ordinary `GOLDEN_UPDATE=1` one from then on,
  and further cases only need `generate`. Both sides share the
  `ProductionReplay` projection (`firehose-tracer-test`, re-exported from `base-firehose-tests`),
  which excludes only block-wide positional fields (ordinals, transaction index, log block index,
  cumulative gas used) and keeps gas accounting, the call tree, logs and absolute balance, nonce
  and storage values verbatim.

### Changed

* Bumped base to `v1.2.0`.
* Bumped `streamingfast/reth` dependencies from `tag = "v2.3.0-fh-5"` to `tag = "v2.3.0-fh-7"`.
  Upstream `v1.2.0` did not move off reth `v2.3.0`, revm `40.0.3` or alloy-evm `0.36.0`; the two new
  Firehose tags carry balance-change fixes only (see below), so the `Cargo.lock` diff is purely the
  git tag/rev of the `streamingfast/reth` source.
* Added `reth-eth-wire-types` to the `[patch."https://github.com/paradigmxyz/reth"]` table.
  Upstream `v1.2.0` began depending on it directly; without the patch entry it would resolve to a
  second copy from `paradigmxyz/reth` alongside the Firehose fork's copy.
* Stopped tracking the `.dev/` scratch directory and added it to `.gitignore`.

### Fixed

* The SELFDESTRUCT refund is now included when resolving an account's post-transaction balance
  (`streamingfast/reth` fh-7). revm credits the beneficiary in place and records the move only
  inside its `AccountDestroyed` journal entry on the truly-destroyed path (EIP-6780), so a coinbase,
  sender or fee vault that received a suicide refund reported a `RewardTransactionFee` /
  `GasRefund` `old_balance` contradicting the `SuicideRefund` event emitted moments earlier. The
  same resolver backs the OP fee-vault credits.
* Value-transfer balance changes are now emitted when a transaction sends value to a precompile and
  then fails (`streamingfast/reth` fh-6); the reverted callee had its `BalanceTransfer` journal
  entry truncated before the journal walk ran, dropping both balance changes.
* Replaced the stale `base-firehose-tests` `nop_transfer` full-protobuf golden with a JSON
  projection plus property invariants. The full-block golden recorded `gas_limit: 30000000` for the
  EIP-4788 beacon-roots system call while the current tracer reports `31566720`; the projection
  excludes volatile fields like gas, so it no longer rots on such changes.

### Notes

* Upstream `v1.2.0` lands EIP-8130 (account abstraction) with *phased* transaction execution and a
  Cobalt irregular state transition. Firehose tracing is unaffected on real networks for now:
  EIP-8130 is gated behind the Cobalt upgrade, and `cobalt_timestamp` is `None` for mainnet,
  sepolia, devnet and zeronet in `crates/common/chains/src/config.rs`. Note that the local Docker
  devnet *does* schedule it (`L2_BASE_COBALT_BLOCK=22` in `etc/docker/devnet-env`), so tracing a
  local devnet past block 22 will exercise the unsupported path. Tracing support for multi-phase
  transactions must be added before Cobalt activates anywhere real.

## v1.1.1-fh-1

* Bumped `streamingfast/reth` dependencies to `tag = "v2.3.0-fh-5"`, which fixes a call/receipt log-count mismatch panic (`N call logs but N+1 receipt logs`) when a native-precompile log (B-20 token event) is emitted at a journal index freed by a reverted opcode `LOG` — seen on Base mainnet block 48387796 (Uniswap V4 revert-based quote). Also pulls in fh-2 (post-tx balance resolver), fh-3 (keccak OOM cap), fh-4 (Docker release CI).
* Added a `FIREHOSE_TRACER_IGNORE_LOG_MISMATCH` env-var safety net (patched `firehose-tracer` to `v5.2.2`): when set, log-count / BlockIndex mismatches are logged and skipped instead of panicking.

## v1.1.1-fh

* Bumped base to `v1.1.1`
* Fixed issue seen on base-sepolia with new B20 native token: 
  logs and state changes are correctly output from precompiled contract calls

## v1.1.0-fh

* Bumped base to `v1.1.0`
* Bumped `streamingfast/reth` dependencies to `tag = "v2.3.0-fh"` (reth v2.3.0, revm 40, alloy-evm 0.36)
* Patched `alloy-evm` to the StreamingFast fork (`streamingfast/evm` branch `sf/v0.36.0`), which routes EVM system calls (EIP-4788, EIP-2935, etc.) through the Inspector so Firehose traces them — fixes the missing EIP-4788 beacon-roots pre-execution system call
* Added Beryl hardfork activation timestamps (Sepolia: 1_781_805_600, Zeronet: 1_780_678_800)
* Added Cobalt hardfork plumbing

## v1.0.1-fh

* Bumped base to `v1.0.1`
* Fixes on flash blocks: fetch fresh state on every block to avoid mismatches that cause UNDOs

## v1.0.0-fh

* Bumped base to `v1.0.0`

## v0.9.1-fh-1

* Fixed flash blocks to arrive in the right order and be 100% identical to the canonical blocks

## v0.9.1-fh

* bumped upstream to 0.9.1
* initial flashblocks wiring (not to be used yet)

## v0.9.0-fh

* bumped upstream to 0.9.0

## v0.8.0-fh

* Parity with geth implementation, except flashblocks

### Changes

* Update workspace version to `v0.8.0`.
* Update all `streamingfast/reth` dependencies from `branch = "release/reth-1.x"` to `tag = "v1.11.4-fh-1"`.

## v0.7.6-fh

### Operator Notes

This is the initial integration of the Firehose instrumentation into [base-reth](https://github.com/base/base-reth), enabling Firehose 3.0 block production from a Reth-based Base node.

Due to the block model changes which we couldn't record in a backward compatible way, this release uses block version 5 of the Firehose Ethereum Block protobuf model.

### Changes

* Initial integration of the Firehose instrumentation to `base-reth`.

  Coming from op-geth instrumentation, this release brings a new Ethereum Block version (`ver = 5` in the Firehose Ethereum Block protobuf model) that has the following semantic changes versus version 4:
  - `GasChanges` has been removed from the `Call` object and is not traced anymore, this was announced in January and is now effective in block version 5.
  - Bug fix where some `CodeChange` were emitted without a real code change (e.g. that `CodeChange.prev == CodeChange.new`), those are not emitted in block version 5.
  - Self destructs tracing is now handled drastically differently than in block version 4 fixing some bugs along the way.
    - While in block version 4 all self-destruct related changes (`CodeChange`, `BalanceChange`, etc) were all done at time of `SELFDESTRUCT` opcode, this is not true anymore in block version 5 where some changes are now deferred to when the transaction is finalized. This fixes some inconsistencies that could happened, for instances some self-destructs did not properly emit 'nonce changes' to 0, they now do.
  - State change hooks no longer record entries when old and new values are identical (no-op state changes are dropped).
  - System Calls may be emitted in a different order (the same final state is produced regardless of the order of those calls)

  Outside of `GasChanges`, there is no major differences in the actual output more around in which order some of the changes are emitted so everyone should be able to accept version 5 like if this was version 4.
