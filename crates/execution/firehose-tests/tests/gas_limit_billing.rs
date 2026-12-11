//! Firehose tracing of an ordinary transaction under gas-limit billing, run through the real Base
//! executor and the Firehose wrapper on an Everest genesis.
//!
//! Everest bills every non-deposit transaction for the whole gas limit it reserved: the receipt
//! reports `gas_used == gas_limit` and nothing is refunded. The trace must report the same gas and
//! fee movements as the state: no gas refund, and a tip computed on the gas limit.

use alloy_consensus::{SignableTransaction, TxEip1559};
use alloy_primitives::{Address, Bytes, TxKind, U256, address};
use alloy_signer::SignerSync;
use base_common_consensus::{BaseTransactionSigned, BaseTxEnvelope, Predeploys};
use base_firehose_tests::{BlockInvariants, TraceContext, run_block};
use base_test_utils::{Account, build_test_genesis_everest};
use firehose_tracer::pb::sf::ethereum::r#type::v2::{self as pbeth, balance_change::Reason};

const BENEFICIARY: Address = address!("0x4200000000000000000000000000000000000011");
/// Well above the 21,000 a plain transfer uses.
const GAS_LIMIT: u64 = 100_000;
const BASE_FEE: u128 = 1;
const PRIORITY_FEE: u128 = 1;

#[test]
fn transfer_is_billed_and_traced_for_its_whole_gas_limit() {
    let genesis = build_test_genesis_everest();
    let context = TraceContext {
        number: 1,
        timestamp: genesis.timestamp + 2,
        gas_limit: 30_000_000,
        miner: BENEFICIARY,
        base_fee_per_gas: Some(BASE_FEE),
        difficulty: Some(U256::ZERO),
    };
    let alice = Account::Alice;
    let tx = transfer(genesis.config.chain_id, alice, Account::Bob.address());

    let outcome = run_block(&genesis, &context, vec![tx]).expect("block runs");
    BlockInvariants::assert(&outcome.block).expect("block invariants hold");
    let trx = outcome.block.transaction_traces.first().expect("one transaction");

    assert_eq!(pbeth::TransactionTraceStatus::Succeeded as i32, trx.status);
    assert_eq!(GAS_LIMIT, trx.gas_used, "billed for the whole gas limit");
    let receipt = trx.receipt.as_ref().expect("receipt");
    assert_eq!(GAS_LIMIT, receipt.cumulative_gas_used);

    let changes: Vec<_> = trx.calls.iter().flat_map(|call| &call.balance_changes).collect();
    let amount = |address: Address, reason: Reason| {
        changes
            .iter()
            .filter(|change| change.address == address.to_vec() && change.reason == reason as i32)
            .map(|change| big(&change.new_value).abs_diff(big(&change.old_value)))
            .collect::<Vec<_>>()
    };
    assert!(
        amount(alice.address(), Reason::GasRefund).is_empty(),
        "nothing is refunded under gas-limit billing"
    );
    assert_eq!(
        vec![U256::from(GAS_LIMIT) * U256::from(PRIORITY_FEE)],
        amount(BENEFICIARY, Reason::RewardTransactionFee),
        "the tip is paid on the gas limit"
    );
    assert_eq!(
        vec![U256::from(GAS_LIMIT) * U256::from(BASE_FEE)],
        amount(Predeploys::BASE_FEE_VAULT, Reason::RewardTransactionFee),
        "the base fee is paid on the gas limit"
    );
}

fn transfer(chain_id: u64, from: Account, to: Address) -> BaseTransactionSigned {
    let tx = TxEip1559 {
        chain_id,
        nonce: 0,
        gas_limit: GAS_LIMIT,
        max_fee_per_gas: 1_000_000_000,
        max_priority_fee_per_gas: PRIORITY_FEE,
        to: TxKind::Call(to),
        value: U256::from(1),
        access_list: Default::default(),
        input: Bytes::new(),
    };
    let signature = from.signer().sign_hash_sync(&tx.signature_hash()).expect("sign");
    BaseTxEnvelope::Eip1559(tx.into_signed(signature))
}

fn big(value: &Option<pbeth::BigInt>) -> U256 {
    value.as_ref().map_or(U256::ZERO, |value| U256::from_be_slice(&value.bytes))
}
