mod common;

use common::{
    get_execution_receipt, get_intent, get_remote_receipt, get_settlement_job, get_vault, TestBench, Workspace,
};
use obsidiancontract::{
    error::ObsidianError,
    settlement::instruction as settle_ix,
    settlement::state::SettlementState,
    rfq::state::{ExecutionStatus, RebalanceState},
};
use solana_program_test::BanksClientError;
use solana_sdk::{
    clock::Clock,
    instruction::InstructionError,
    signature::Signer,
    transaction::TransactionError,
};

#[tokio::test]
async fn settlement_success_path_completes_rebalance_and_consumes_reserved_balance() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let clock: Clock = bench.clock().await;

    let intent = workspace
        .create_intent(&mut bench, 21, 500_000, clock.unix_timestamp + 600)
        .await;
    let quote = workspace
        .submit_quote(&mut bench, &workspace.dealer_a, intent, 90)
        .await;
    let execution_receipt = workspace.accept_quote(&mut bench, intent, quote).await;
    let settlement_job = workspace
        .request_settlement(&mut bench, intent, execution_receipt)
        .await;
    let remote_receipt = workspace
        .record_remote_receipt(&mut bench, intent, settlement_job)
        .await;

    let (finalize_ix, _, _) = settle_ix::finalize_rebalance(
        &bench.program_id,
        workspace.orchestrator.pubkey(),
        workspace.organization,
        intent,
        execution_receipt,
        settlement_job,
        remote_receipt,
    );
    bench.send(vec![finalize_ix], &[&workspace.orchestrator]).await;

    let intent_state = get_intent(&mut bench, intent).await;
    let execution_state = get_execution_receipt(&mut bench, execution_receipt).await;
    let job_state = get_settlement_job(&mut bench, settlement_job).await;
    let remote_state = get_remote_receipt(&mut bench, remote_receipt).await;
    let vault_state = get_vault(&mut bench, workspace.vault).await;

    assert_eq!(intent_state.state, RebalanceState::Completed);
    assert_eq!(execution_state.status, ExecutionStatus::Completed);
    assert_eq!(job_state.state, SettlementState::Completed);
    assert!(remote_state.finalized);
    assert_eq!(vault_state.reserved_units, 0);
    assert_eq!(vault_state.total_units, 1_500_000);
}

#[tokio::test]
async fn settlement_failure_releases_reservation_and_marks_flow_failed() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let clock: Clock = bench.clock().await;

    let intent = workspace
        .create_intent(&mut bench, 22, 500_000, clock.unix_timestamp + 600)
        .await;
    let quote = workspace
        .submit_quote(&mut bench, &workspace.dealer_b, intent, 91)
        .await;
    let execution_receipt = workspace.accept_quote(&mut bench, intent, quote).await;
    let settlement_job = workspace
        .request_settlement(&mut bench, intent, execution_receipt)
        .await;

    let (fail_ix, _, _) = settle_ix::fail_rebalance(
        &bench.program_id,
        workspace.orchestrator.pubkey(),
        workspace.organization,
        intent,
        execution_receipt,
        settlement_job,
        502,
        [44u8; 32],
    );
    bench.send(vec![fail_ix], &[&workspace.orchestrator]).await;

    let intent_state = get_intent(&mut bench, intent).await;
    let execution_state = get_execution_receipt(&mut bench, execution_receipt).await;
    let job_state = get_settlement_job(&mut bench, settlement_job).await;
    let vault_state = get_vault(&mut bench, workspace.vault).await;

    assert_eq!(intent_state.state, RebalanceState::Failed);
    assert_eq!(execution_state.status, ExecutionStatus::Failed);
    assert_eq!(job_state.state, SettlementState::Failed);
    assert_eq!(job_state.failure_code, 502);
    assert_eq!(vault_state.reserved_units, 0);
    assert_eq!(vault_state.total_units, 2_000_000);
}

#[tokio::test]
async fn remote_settlement_request_requires_a_prior_reservation() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let clock: Clock = bench.clock().await;

    let intent = workspace
        .create_intent(&mut bench, 23, 500_000, clock.unix_timestamp + 600)
        .await;
    let quote = workspace
        .submit_quote(&mut bench, &workspace.dealer_a, intent, 92)
        .await;
    let execution_receipt = workspace.accept_quote(&mut bench, intent, quote).await;

    let (request_ix, _, _, _) = settle_ix::request_remote_settlement(
        &bench.program_id,
        workspace.orchestrator.pubkey(),
        workspace.organization,
        intent,
        execution_receipt,
        [5u8; 32],
        [6u8; 32],
    );
    let err = bench
        .send_expect_err(vec![request_ix], &[&workspace.orchestrator])
        .await;
    assert_program_error(err, ObsidianError::VaultReservationMissing as u32);
}

fn assert_program_error(err: BanksClientError, code: u32) {
    match err.unwrap() {
        TransactionError::InstructionError(_, instruction_error) => {
            let actual = match instruction_error {
                InstructionError::Custom(value) => value,
                other => panic!("unexpected instruction error: {other:?}"),
            };
            assert_eq!(actual, code);
        }
        other => panic!("unexpected transaction error: {other:?}"),
    }
}
