mod common;

use common::{
    get_allowlist, get_approval, get_organization, get_policy, get_role_binding, get_intent, TestBench, Workspace,
};
use obsidiancontract::{
    error::ObsidianError,
    organization::{instruction as org_ix, state::Role},
    rfq::state::RebalanceState,
};
use solana_program_test::BanksClientError;
use solana_sdk::{signature::Signer, transaction::TransactionError};

#[tokio::test]
async fn organization_bootstrap_persists_roles_policy_and_allowlist() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 1_500_000, 750_000).await;

    let organization = get_organization(&mut bench, workspace.organization).await;
    assert_eq!(organization.admin, bench.payer_pubkey());
    assert_eq!(organization.name, "Obsidian Treasury");

    let operator_role = get_role_binding(&mut bench, workspace.operator_role).await;
    assert_eq!(operator_role.role, Role::Operator);
    assert_eq!(operator_role.user, workspace.operator.pubkey());

    let policy = get_policy(&mut bench, workspace.policy).await;
    assert_eq!(policy.max_rebalance_amount, 1_500_000);
    assert_eq!(policy.approval_threshold, 750_000);
    assert_eq!(policy.max_invited_dealers, 4);

    let allowlist = get_allowlist(&mut bench, workspace.allowlist).await;
    assert_eq!(allowlist.dealers.len(), 2);
    assert!(allowlist.contains(&workspace.dealer_a.pubkey()));
    assert!(allowlist.contains(&workspace.dealer_b.pubkey()));
}

#[tokio::test]
async fn non_admin_cannot_grant_roles() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 1_500_000, 750_000).await;

    let (ix, _) = org_ix::grant_role(
        &bench.program_id,
        workspace.operator.pubkey(),
        workspace.organization,
        workspace.outsider_dealer.pubkey(),
        Role::AuditReviewer,
    );

    let err = bench.send_expect_err(vec![ix], &[&workspace.operator]).await;
    assert_program_error(err, ObsidianError::Unauthorized as u32);
}

#[tokio::test]
async fn approval_record_opens_large_rebalance() {
    let mut bench = TestBench::start().await;
    let workspace = Workspace::bootstrap(&mut bench, 2_000_000, 750_000).await;
    let now = bench.clock().await.unix_timestamp;
    let intent = workspace
        .create_intent(&mut bench, 7, 1_000_000, now + 1_000)
        .await;

    let created_intent = get_intent(&mut bench, intent).await;
    assert_eq!(created_intent.state, RebalanceState::ApprovalPending);

    let approval_record = workspace.approve_intent(&mut bench, intent).await;
    let record = get_approval(&mut bench, approval_record).await;
    assert_eq!(record.intent, intent);
    assert_eq!(record.approver, workspace.approver.pubkey());

    let approved_intent = get_intent(&mut bench, intent).await;
    assert_eq!(approved_intent.state, RebalanceState::Open);
    assert!(approved_intent.approved_at > 0);
}

fn assert_program_error(err: BanksClientError, code: u32) {
    match err.unwrap() {
        TransactionError::InstructionError(_, instruction_error) => {
            let actual = match instruction_error {
                solana_sdk::instruction::InstructionError::Custom(value) => value,
                other => panic!("unexpected instruction error: {other:?}"),
            };
            assert_eq!(actual, code);
        }
        other => panic!("unexpected transaction error: {other:?}"),
    }
}
