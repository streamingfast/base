//! Reth engine persistence-default initialization utilities.

use reth_node_core::args::DefaultEngineValues;

/// Reth's defaults are block counts sized for 2s blocks; these keep the same time margins at
/// Denim's 200ms block interval. The memory block buffer target stays at reth's default (5) and
/// state masking is off: state reads walk each in-memory block before the database, so a
/// larger window slows `eth_call`.
const PERSISTENCE_THRESHOLD: u64 = 70;
const NUM_STATE_MASKING_BLOCKS: u64 = 0;
const PERSISTENCE_BACKPRESSURE_THRESHOLD: u64 = 160;

/// Gap, in blocks, above which the engine hands a catch-up to the pipeline instead of fetching
/// the missing blocks live. Reth's 32 is about 64s of 2s blocks but only 6.4s at 200ms, less than
/// one pipeline cycle with full pruning (~13s, 65-77 new blocks), so the node never got back to
/// live sync. 320 is ~64s of 200ms blocks; reth sizes the block buffer at twice the threshold
/// (640), which holds the whole gap plus the blocks arriving during a cycle.
const BACKFILL_RUN_THRESHOLD: u64 = 320;

/// Reth engine default initialization for Base execution layer binaries.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Engine;

impl Engine {
    /// Initializes Reth's global engine persistence defaults.
    ///
    /// Explicit `--engine.*` flags still override these values.
    ///
    /// ### Panics
    ///
    /// Panics if the engine defaults were already initialized.
    pub fn init_engine() {
        DefaultEngineValues::default()
            .with_persistence_threshold(PERSISTENCE_THRESHOLD)
            .with_num_state_masking_blocks(NUM_STATE_MASKING_BLOCKS)
            .with_persistence_backpressure_threshold(PERSISTENCE_BACKPRESSURE_THRESHOLD)
            .with_backfill_run_threshold(BACKFILL_RUN_THRESHOLD)
            .try_init()
            .expect("failed to initialize engine defaults");
    }
}

/// Initializes Reth's global engine persistence defaults.
///
/// Use this in execution layer binaries (base-node-reth, base-builder) before parsing the CLI.
#[macro_export]
macro_rules! init_engine {
    () => {
        $crate::Engine::init_engine()
    };
}

#[cfg(test)]
mod tests {
    use reth_node_core::args::EngineArgs;

    use super::*;

    #[test]
    fn engine_defaults_scale_for_denim_blocks() {
        Engine::init_engine();

        let args = EngineArgs::default();
        assert_eq!(args.persistence_threshold, 70);
        assert_eq!(args.memory_block_buffer_target(), 5);
        assert_eq!(args.num_state_masking_blocks(), 0);
        assert_eq!(args.persistence_backpressure_threshold(), 160);
        assert_eq!(args.tree_config().backfill_run_threshold(), 320);
        assert_eq!(args.tree_config().block_buffer_limit(), 640);
        args.validate().unwrap();
    }
}
