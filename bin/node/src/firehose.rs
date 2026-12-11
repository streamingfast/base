//! Firehose tracer wiring for `base-reth-node`.
//!
//! Initializes the process-wide Firehose tracer and installs the startup hook that emits
//! `FIRE INIT` and, on an empty chain, the genesis block. Canonical blocks are then traced by the
//! engine as it executes them.

use std::{
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base_common_genesis::DenimTimestampSchedule;
use base_node_runner::{BaseNodeExtension, FromExtensionConfig, NodeHooks};
use firehose_tracer::types::BlockData;
use reth_chainspec::{ChainSpecProvider, EthChainSpec};

/// Runner-level extension that emits `FIRE INIT` and, on an empty chain, the genesis block.
///
/// Must run in the component-initialized hook: the tracer panics on a block that starts before
/// `on_blockchain_init`, and the consensus engine can execute blocks before node-started hooks run.
#[derive(Debug)]
pub struct FirehoseExtension;

impl BaseNodeExtension for FirehoseExtension {
    fn apply(self: Box<Self>, hooks: NodeHooks) -> NodeHooks {
        hooks.add_component_initialized_hook(|node| {
            let chain_spec = node.provider.chain_spec();
            let _ = DENIM_SCHEDULE.set(chain_spec.denim_timestamp_schedule()?);
            reth_firehose::tracer().on_blockchain_init(
                "reth",
                concat!("base-", env!("CARGO_PKG_VERSION")),
                firehose_tracer::config::ChainConfig::new(chain_spec.chain().id()),
            );
            reth_firehose::emit_genesis_block_on_empty_chain(&node.provider, chain_spec.genesis())
        })
    }
}

impl FromExtensionConfig for FirehoseExtension {
    type Config = ();

    fn from_config(_: Self::Config) -> Self {
        Self
    }
}

/// The running chain's Denim schedule (`None` when Denim is not scheduled), read by
/// [`fire_block_time`]. Set before `FIRE INIT`, so before any block is traced.
static DENIM_SCHEDULE: OnceLock<Option<DenimTimestampSchedule>> = OnceLock::new();

/// The FIRE BLOCK line time, which becomes the Firehose block time.
fn fire_block_time(block: &BlockData) -> SystemTime {
    block_time(DENIM_SCHEDULE.get().and_then(Option::as_ref), block)
}

/// From Denim on, consensus requires a block's `BaseTime` deposit to carry the millisecond part
/// of the schedule's time for its number, so the schedule gives the block's time in milliseconds.
/// Earlier blocks use the header time in seconds.
fn block_time(schedule: Option<&DenimTimestampSchedule>, block: &BlockData) -> SystemTime {
    match schedule {
        Some(schedule) if schedule.is_subsecond_active_at_block(block.number) => {
            UNIX_EPOCH + Duration::from_millis(schedule.block_timestamp_millis(block.number))
        }
        _ => UNIX_EPOCH + Duration::from_secs(block.time),
    }
}

fn tracer_config() -> firehose_tracer::config::Config {
    firehose_tracer::config::Config {
        chain_client: firehose_tracer::config::ChainClient::Reth,
        fire_block_time: Some(fire_block_time),
        ..Default::default()
    }
}

/// Initializes the process-wide Firehose tracer with the default `reth` chain-client config.
pub fn init() {
    reth_firehose::init_tracer(tracer_config());
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use base_execution_chainspec::BaseChainSpec;

    use super::*;

    #[test]
    fn block_time_follows_the_denim_schedule() {
        // Denim activates at block 5 (time 1010); blocks then come every 200 ms.
        let schedule = DenimTimestampSchedule {
            genesis_block_number: 0,
            genesis_timestamp: 1000,
            legacy_block_interval: NonZeroU64::new(2).unwrap(),
            denim_activation_timestamp: 1010,
        };
        let block = |number, time| BlockData { number, time, ..Default::default() };

        for (number, time, want_ms) in [
            (4, 1008, 1_008_000),
            (5, 1010, 1_010_000),
            (6, 1010, 1_010_200),
            (10, 1011, 1_011_000),
        ] {
            assert_eq!(
                block_time(Some(&schedule), &block(number, time)),
                UNIX_EPOCH + Duration::from_millis(want_ms),
                "block {number}"
            );
        }
        assert_eq!(block_time(None, &block(6, 1010)), UNIX_EPOCH + Duration::from_secs(1010));
    }

    #[test]
    fn mainnet_block_time_switches_to_milliseconds_at_denim() {
        // Denim is configured for 1_793_901_600 and activates on the first 2-second slot at or
        // after it: block 53_556_127, at 1_793_901_601.
        let schedule = BaseChainSpec::mainnet()
            .denim_timestamp_schedule()
            .expect("mainnet has a block time")
            .expect("mainnet schedules Denim");
        let block = |number, time| BlockData { number, time, ..Default::default() };

        for (number, time, want_ms) in [
            (53_556_126, 1_793_901_599, 1_793_901_599_000),
            (53_556_127, 1_793_901_601, 1_793_901_601_000),
            (53_556_128, 1_793_901_601, 1_793_901_601_200),
            (53_556_132, 1_793_901_602, 1_793_901_602_000),
        ] {
            assert_eq!(
                block_time(Some(&schedule), &block(number, time)),
                UNIX_EPOCH + Duration::from_millis(want_ms),
                "block {number}"
            );
        }
    }
}
