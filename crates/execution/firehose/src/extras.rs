//! Firehose chain-specific hooks for Base / OP Stack.
//!
//! Two hooks live here, both installed on a [`reth_firehose::FirehoseWrappedExecutor`]
//! (directly on the live path, indirectly via [`crate::OpFirehoseEvmConfig`] on the pipeline
//! path):
//!
//! * [`OpPostTxExtras`] — re-emits the three fee-vault balance changes that
//!   [`base_common_evm::BaseHandler::reward_beneficiary`] applies via `Journal::balance_incr`
//!   during revm's `post_execution` phase. Revm fires no inspector hooks in that phase, so without
//!   this the `L1FeeVault` / `BaseFeeVault` / `OperatorFeeVault` credits would be invisible to the
//!   tracer.
//!
//! * [`OpPreTxAdjust`] — patches the per-tx [`firehose_tracer::types::TxEvent`] before it
//!   reaches the tracer. OP deposit transaction envelopes carry no nonce field
//!   ([`alloy_op_consensus::TxDeposit::nonce`] returns a literal `0`); the effective nonce is
//!   the sender account's pre-execution nonce, which this hook reads from the DB and writes
//!   into the event.

use alloy_evm::Evm as _;
use alloy_primitives::{Address, B256, Bytes, U256};
use base_common_consensus::{AccountChange, Predeploys, TxBaseConstants};
use base_common_evm::{
    BaseContext, BaseEvm, BaseFeature, BaseSpecId, BaseTransaction, BaseTxTr, BaseUpgrade,
    DEPOSIT_TRANSACTION_TYPE, TxBaseCommittedPhases,
};
use firehose_tracer::{
    firehose_debug,
    pb::sf::ethereum::r#type::v2::{
        AccountAbstractionAccountChange, AccountAbstractionCallInput, AccountAbstractionCallPhase,
        AccountAbstractionTrxInput, AccountAbstractionTrxOutput,
        account_abstraction_account_change, balance_change::Reason,
    },
    types::{TxEvent, TxType},
    utils::u256_to_protobuf,
};
use reth_firehose::{
    PostTxExtras, PreTxAdjust,
    inspector::{FirehoseInspectorApi, RootJournalReasons},
};
use reth_revm::revm::{
    context::TxEnv,
    context_interface::{Block as _, ContextTr},
    handler::PrecompileProvider,
    inspector::Inspector,
    interpreter::{InterpreterResult, interpreter::EthInterpreter},
};

/// Emits the three OP Stack fee vault balance changes that `BaseHandler::reward_beneficiary`
/// applies via `Journal::balance_incr` during revm's `post_execution` phase.
#[derive(Debug, Clone, Copy, Default)]
pub struct OpPostTxExtras;

impl<DB, I, P> PostTxExtras<BaseEvm<DB, I, P>> for OpPostTxExtras
where
    DB: alloy_evm::Database,
    I: Inspector<BaseContext<DB>, EthInterpreter> + FirehoseInspectorApi,
    P: PrecompileProvider<BaseContext<DB>, Output = InterpreterResult>,
{
    fn emit_post_tx_extras(&self, evm: &mut BaseEvm<DB, I, P>, gas_used: u64, base_fee: u64) {
        firehose_debug!(
            "OpPostTxExtras::emit_post_tx_extras called (gas_used={}, base_fee={})",
            gas_used,
            base_fee
        );
        // A Base transaction (EIP-8130) credits its fee recipients on the journal inside its root
        // call (see `OpPreTxAdjust`), so only its committed phase count is left to record. The
        // block executor has already taken it from the handoff slot, which still holds it until
        // the next transaction starts.
        if evm.ctx().tx().is_base_tx() {
            let committed_phases = TxBaseCommittedPhases::last();
            let (_, inspector, _) = evm.components_mut();
            inspector.tracer_mut().set_account_abstraction_trx_output(
                AccountAbstractionTrxOutput { committed_phases },
            );
            return;
        }

        // Deposit txs return early in `BaseHandler::reward_beneficiary` without crediting any
        // vault — skip them here so we do not emit phantom entries.
        let (enveloped, spec): (Bytes, BaseSpecId) = {
            let ctx = evm.ctx();
            let tx = ctx.tx();
            if tx.is_deposit() {
                firehose_debug!("OpPostTxExtras: skipping deposit tx");
                return;
            }
            // Non-deposit txs are guaranteed to carry envelope bytes (validated upstream in
            // `BaseHandler::validate_env`). If we hit the None branch it's an internal bug —
            // emit nothing rather than panic: the tracer stays consistent with the handler,
            // which would have errored out before reaching `reward_beneficiary`.
            let Some(bytes) = tx.enveloped_tx().cloned() else {
                firehose_debug!("OpPostTxExtras: non-deposit tx has no enveloped bytes — skipping");
                return;
            };
            (bytes, *ctx.cfg().spec())
        };

        firehose_debug!("OpPostTxExtras: enveloped_len={}, spec={:?}", enveloped.len(), spec);

        // CRITICAL: `calculate_tx_l1_cost` caches its result on `L1BlockInfo.tx_l1_cost`
        // (see `l1block.rs:297`). The OP handler relies on that cache being `None` at the
        // start of each tx — `Handler::execution_result` clears it after `reward_beneficiary`
        // runs (see `handler.rs:324`) so the next tx's `validate_against_state_and_deduct_caller`
        // computes the L1 cost from *its own* envelope. Our hook runs *after* that clear, so
        // calling `calculate_tx_l1_cost` here re-caches *this* tx's value. Without an explicit
        // re-clear below, tx N+1's `tx_cost_with_tx` would short-circuit at the cache check
        // and charge the caller tx N's L1 cost — the post-state diverges, state root mismatch.
        let (l1_cost, operator_fee_cost) = {
            let l1 = evm.ctx_mut().chain_mut();
            let l1_cost = l1.calculate_tx_l1_cost(&enveloped, spec);
            let operator_fee_cost = if spec.is_enabled_in(BaseUpgrade::Isthmus) {
                l1.operator_fee_charge(&enveloped, U256::from(gas_used), spec)
            } else {
                U256::ZERO
            };
            l1.clear_tx_l1_cost();
            (l1_cost, operator_fee_cost)
        };
        let base_fee_amount = U256::from(base_fee as u128).saturating_mul(U256::from(gas_used));

        firehose_debug!(
            "OpPostTxExtras: l1_cost={}, base_fee_amount={}, operator_fee_cost={}",
            l1_cost,
            base_fee_amount,
            operator_fee_cost
        );

        // Emission order matches the geth-instrumented op-node: BaseFeeVault (0x...19) →
        // L1FeeVault (0x...1A) → OperatorFeeVault (0x...1B). Note this differs from
        // `BaseHandler::reward_beneficiary`'s journal-balance_incr order (L1 → base → operator)
        // — the handler order doesn't matter for state since increments commute, but the
        // firehose trace contract pins ordinals to the geth instrumentation, so we emit in
        // address-ascending order here. Generic coinbase-tip emission already fired (inspector)
        // before these. Skip zero-amount entries to avoid phantom balance changes (Isthmus
        // gate, pre-London basefee, etc.).
        let (db, inspector, _) = evm.components_mut();
        for (vault, amount) in [
            (Predeploys::BASE_FEE_VAULT, base_fee_amount),
            (Predeploys::L1_FEE_VAULT, l1_cost),
            (Predeploys::OPERATOR_FEE_VAULT, operator_fee_cost),
        ] {
            if amount.is_zero() {
                firehose_debug!(
                    "OpPostTxExtras: skipping zero-amount credit for vault={:?}",
                    vault
                );
                continue;
            }
            let old = db.basic(vault).ok().flatten().map(|i| i.balance).unwrap_or(U256::ZERO);
            let new = old.saturating_add(amount);
            firehose_debug!(
                "OpPostTxExtras: emitting vault={:?} old={} new={} delta={}",
                vault,
                old,
                new,
                amount
            );
            inspector.tracer_mut().on_balance_change(vault, old, new, Reason::RewardTransactionFee);
        }
    }
}

/// Patches the per-tx [`TxEvent`] for OP Stack deposit transactions.
///
/// Deposit envelopes ([`alloy_op_consensus::TxDeposit`]) carry no nonce field: their
/// `Transaction::nonce()` impl returns a literal `0`. The effective nonce is the sender
/// account's current on-chain nonce (post-Regolith the state transition increments it as part
/// of the deposit). This hook reads the pre-execution nonce from the DB and writes it into the
/// event so the trace matches what geth's instrumented node emits.
#[derive(Debug, Clone, Copy, Default)]
pub struct OpPreTxAdjust;

impl<DB, I, P> PreTxAdjust<BaseEvm<DB, I, P>> for OpPreTxAdjust
where
    DB: alloy_evm::Database,
    I: Inspector<BaseContext<DB>, EthInterpreter> + FirehoseInspectorApi,
    P: PrecompileProvider<BaseContext<DB>, Output = InterpreterResult>,
{
    fn adjust_tx_event(
        &self,
        evm: &mut BaseEvm<DB, I, P>,
        tx_env: &BaseTransaction<TxEnv>,
        tx_event: &mut TxEvent,
        sender: Address,
    ) {
        if matches!(tx_event.tx_type, TxType::AccountAbstraction) {
            Self::adjust_eip8130_tx_event(evm, tx_env, tx_event, sender);
            return;
        }

        // Only OP deposit txs need any fixup — every other envelope carries a real nonce and
        // is correctly classified as `GasBuy` by the generic depth-0 inspector path.
        if !matches!(tx_event.tx_type, TxType::OptimismDeposit) {
            return;
        }
        debug_assert_eq!(TxType::OptimismDeposit as u8, DEPOSIT_TRANSACTION_TYPE);
        let (db, inspector, _) = evm.components_mut();
        let nonce = db.basic(sender).ok().flatten().map(|i| i.nonce).unwrap_or(0);
        firehose_debug!(
            "OpPreTxAdjust: deposit tx sender={:?} envelope_nonce={} db_nonce={}",
            sender,
            tx_event.nonce,
            nonce
        );
        tx_event.nonce = nonce;

        // Reclassify the depth-0 sender balance change. For deposit txs,
        // `BaseHandler::validate_against_state_and_deduct_caller` writes
        // `balance + mint − effective_balance_spending` (op-revm/handler.rs:104-142). For
        // typical deposits (zero gas cost, zero spending) the change is purely the `mint`
        // credit — the geth-instrumented op-node tags this as `IncreaseMint` (reason 18),
        // not `GasBuy` (reason 7). The generic inspector defaults to `GasBuy`; this override
        // takes over for the next depth-0 emission only (single-shot, consumed inside
        // `enter_frame_pre_hook`). Non-deposit OP txs hit the early return above and keep
        // the default `GasBuy` reason.
        inspector.set_root_balance_reason(Reason::IncreaseMint);
    }
}

impl OpPreTxAdjust {
    /// Fills the fields of an EIP-8130 transaction (type `0x79`) the generic mapper cannot read
    /// from the envelope, and records its fees from the journal.
    ///
    /// The executor charges the payer, increments the nonce and applies the account changes on
    /// the journal before the root call, and refunds the payer and credits the beneficiary and
    /// the fee vaults after the last call, all outside the calls below the root call. The
    /// inspector records them inside the root call with the reasons set here.
    pub fn adjust_eip8130_tx_event<DB, I, P>(
        evm: &mut BaseEvm<DB, I, P>,
        tx_env: &BaseTransaction<TxEnv>,
        tx_event: &mut TxEvent,
        sender: Address,
    ) where
        DB: alloy_evm::Database,
        I: Inspector<BaseContext<DB>, EthInterpreter> + FirehoseInspectorApi,
        P: PrecompileProvider<BaseContext<DB>, Output = InterpreterResult>,
    {
        // Every type 0x79 transaction environment is built from its envelope, so this cannot
        // fail. The tracer has no transaction context yet, so the message carries it.
        let Some(parts) = tx_env.base_tx_parts() else {
            panic!(
                "Firehose cannot trace transaction {} (index {}) at block #{}: an EIP-8130 \
                 transaction reached the EVM without its envelope",
                tx_event.hash,
                tx_event.index,
                evm.ctx().block().number()
            );
        };
        let signed = &parts.signed;
        let tx = signed.tx();
        let beneficiary = evm.ctx().block().beneficiary();

        // An open payer signature that does not recover makes the transaction invalid: the
        // executor rejects it before the root call and the block is discarded, so there is
        // nothing to trace.
        let Ok(payer) = signed.resolved_payer(sender) else {
            return;
        };

        let account_changes = tx.account_changes.iter().map(Self::account_change).collect();

        let call_phases = tx
            .calls
            .iter()
            .map(|calls| AccountAbstractionCallPhase {
                calls: calls
                    .iter()
                    .map(|call| AccountAbstractionCallInput {
                        to: call.to.to_vec(),
                        value: u256_to_protobuf(call.value),
                        data: call.data.to_vec(),
                        call_index: 0,
                    })
                    .collect(),
            })
            .collect();

        tx_event.to = None;
        // `sender_auth` is the sender's `r || s || v` secp256k1 signature when the sender is
        // recovered, and `authenticator || data` when it is named.
        let sender_auth = signed.sender_auth();
        let k1_signature = if tx.sender.is_none() {
            Some(sender_auth.as_ref())
        } else {
            sender_auth.strip_prefix(TxBaseConstants::K1_AUTHENTICATOR.as_slice())
        }
        .filter(|signature| signature.len() == 65);
        if let Some(signature) = k1_signature {
            tx_event.r = B256::from_slice(&signature[..32]);
            tx_event.s = B256::from_slice(&signature[32..64]);
            // Typed transactions record the y-parity, trimmed like a big integer.
            let y_parity = signature[64].saturating_sub(27);
            tx_event.v = Some(if y_parity == 0 {
                Bytes::new()
            } else {
                Bytes::copy_from_slice(&[y_parity])
            });
        }
        tx_event.account_abstraction_trx_input = Some(AccountAbstractionTrxInput {
            nonce_key: u256_to_protobuf(tx.nonce_key),
            payer: payer.to_vec(),
            valid_after: tx.valid_after,
            valid_before: tx.valid_before,
            metadata: tx.metadata.to_vec(),
            account_changes,
            call_phases,
            sender_auth: if k1_signature.is_some() { Vec::new() } else { sender_auth.to_vec() },
        });

        // Under gas-limit billing the payer pays for the whole reserved budget at the price it
        // was pre-charged at, so there is no refund and no journal entry for one. Listing it
        // anyway would hand its reason to the payer's next credit, such as its tip when it is
        // also the beneficiary.
        let refunds_payer =
            !evm.ctx().cfg().spec().is_feature_enabled(BaseFeature::GasLimitBilling);
        // In the order `TxBaseExecutor::settle_fees` credits them: an account listed twice, such
        // as a payer that is also the beneficiary, takes its reasons in this order.
        let increases = refunds_payer
            .then_some((payer, Reason::GasRefund))
            .into_iter()
            .chain([
                (Predeploys::BASE_FEE_VAULT, Reason::RewardTransactionFee),
                (beneficiary, Reason::RewardTransactionFee),
                (Predeploys::L1_FEE_VAULT, Reason::RewardTransactionFee),
                (Predeploys::OPERATOR_FEE_VAULT, Reason::RewardTransactionFee),
            ])
            .collect();
        let (_, inspector, _) = evm.components_mut();
        inspector.set_root_journal_reasons(RootJournalReasons {
            decreases: vec![(payer, Reason::GasBuy)],
            increases,
        });
    }

    /// Maps an EIP-8130 account change entry to the block model.
    pub fn account_change(change: &AccountChange) -> AccountAbstractionAccountChange {
        let change = match change {
            AccountChange::Delegation(delegation) => {
                account_abstraction_account_change::Change::DelegationTarget(
                    if delegation.target.is_zero() {
                        Vec::new()
                    } else {
                        delegation.target.to_vec()
                    },
                )
            }
        };
        AccountAbstractionAccountChange { change: Some(change) }
    }
}
