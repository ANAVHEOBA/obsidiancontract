mod common;

use common::{get_intent, get_quote, TestBench, Workspace};
use obsidiancontract::{
    error::ObsidianError,
    organization::instruction as org_ix,
    rfq::{instruction as rfq_ix, state::RebalanceState},
};
use solana_program_test::BanksClientError;
use solana_sdk::{
    clock::Clock,
    instruction::InstructionError,
    signature::Signer,
    transaction::TransactionError,
};

#[tokio::test]
async fn operator_creates_open_rfq_and_accepts_dealer_quote() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let clock: Clock = bench.clock().await;

    let intent = workspace
        .create_intent(&mut bench, 11, 500_000, clock.unix_timestamp + 600)
        .await;
    let created = get_intent(&mut bench, intent).await;
    assert_eq!(created.state, RebalanceState::Open);
    assert!(!created.approval_required);

    let quote = workspace
        .submit_quote(&mut bench, &workspace.dealer_a, intent, 41)
        .await;
    let quote_state = get_quote(&mut bench, quote).await;
    assert_eq!(quote_state.dealer, workspace.dealer_a.pubkey());

    let receipt = workspace.accept_quote(&mut bench, intent, quote).await;
    let accepted = get_intent(&mut bench, intent).await;
    assert_eq!(accepted.state, RebalanceState::Accepted);
    assert_eq!(accepted.accepted_quote, quote);
    assert_eq!(accepted.execution_receipt, receipt);
}

#[tokio::test]
async fn non_invited_dealer_is_rejected() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let clock: Clock = bench.clock().await;
    let intent = workspace
        .create_intent(&mut bench, 12, 500_000, clock.unix_timestamp + 600)
        .await;

    let (ix, _, _) = rfq_ix::submit_quote_commitment(
        &bench.program_id,
        workspace.outsider_dealer.pubkey(),
        workspace.organization,
        intent,
        [55u8; 32],
        [56u8; 32],
    );
    let err = bench
        .send_expect_err(vec![ix], &[&workspace.outsider_dealer])
        .await;
    assert_program_error(err, ObsidianError::DealerNotAllowed as u32);
}

#[tokio::test]
async fn expired_rfq_can_be_explicitly_closed() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let clock: Clock = bench.clock().await;
    let intent = workspace
        .create_intent(&mut bench, 13, 500_000, clock.unix_timestamp + 1)
        .await;

    let root_slot = bench.root_slot().await;
    bench.warp_to_slot(root_slot + 5_000);

    let expire_ix = rfq_ix::expire_rfq(&bench.program_id, workspace.operator.pubkey(), intent);
    bench.send(vec![expire_ix], &[&workspace.operator]).await;

    let expired = get_intent(&mut bench, intent).await;
    assert_eq!(expired.state, RebalanceState::Expired);
}

#[tokio::test]
async fn operator_can_cancel_unaccepted_rebalance() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let clock: Clock = bench.clock().await;
    let intent = workspace
        .create_intent(&mut bench, 14, 500_000, clock.unix_timestamp + 600)
        .await;
    let quote = workspace
        .submit_quote(&mut bench, &workspace.dealer_a, intent, 88)
        .await;
    assert_ne!(quote, solana_program::pubkey::Pubkey::default());

    let (cancel_ix, _) =
        org_ix::cancel_rebalance(&bench.program_id, workspace.operator.pubkey(), workspace.organization, intent);
    bench.send(vec![cancel_ix], &[&workspace.operator]).await;

    let cancelled = get_intent(&mut bench, intent).await;
    assert_eq!(cancelled.state, RebalanceState::Cancelled);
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
