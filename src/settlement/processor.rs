use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    pubkey::Pubkey,
};

use crate::{
    error::ObsidianError,
    organization::state::{Organization, Role},
    pda,
    rfq::state::{ExecutionReceipt, ExecutionStatus, RebalanceIntent, RebalanceState},
    settlement::{
        instruction::SettlementInstruction,
        state::{new_vault, RemoteSettlementReceipt, SettlementJob, SettlementState, TreasuryVault},
    },
    utils::{
        account_initialized, assert_pda, assert_role_binding, assert_signer, assert_system_program,
        checked_add, checked_sub, create_pda_account, current_timestamp, load_state, store_state,
    },
};

pub fn process(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction: SettlementInstruction,
) -> ProgramResult {
    match instruction {
        SettlementInstruction::InitializeTreasuryVault { total_units } => {
            process_initialize_treasury_vault(program_id, accounts, total_units)
        }
        SettlementInstruction::ReserveForRebalance => process_reserve_for_rebalance(program_id, accounts),
        SettlementInstruction::RequestRemoteSettlement {
            request_ref_hash,
            policy_ref_hash,
        } => process_request_remote_settlement(program_id, accounts, request_ref_hash, policy_ref_hash),
        SettlementInstruction::RecordRemoteReceipt {
            remote_tx_hash,
            adapter_receipt_hash,
            completion_ref_hash,
        } => process_record_remote_receipt(
            program_id,
            accounts,
            remote_tx_hash,
            adapter_receipt_hash,
            completion_ref_hash,
        ),
        SettlementInstruction::FinalizeRebalance => process_finalize_rebalance(program_id, accounts),
        SettlementInstruction::FailRebalance {
            failure_code,
            failure_ref_hash,
        } => process_fail_rebalance(program_id, accounts, failure_code, failure_ref_hash),
    }
}

fn process_initialize_treasury_vault(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    total_units: u64,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let admin = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let vault_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(admin)?;
    assert_system_program(system_program)?;

    let organization: Organization = load_state(organization_account)?;
    if organization.admin != *admin.key {
        return Err(ObsidianError::Unauthorized.into());
    }

    let (_, bump) = pda::treasury_vault(program_id, organization_account.key);
    assert_pda(
        &[b"vault", organization_account.key.as_ref()],
        program_id,
        vault_account.key,
    )?;

    if account_initialized(vault_account, program_id) {
        return Err(ObsidianError::VaultAlreadyInitialized.into());
    }

    create_pda_account(
        admin,
        vault_account,
        system_program,
        program_id,
        TreasuryVault::SPACE,
        &[b"vault", organization_account.key.as_ref(), &[bump]],
    )?;

    let vault = new_vault(*organization_account.key, *admin.key, total_units, current_timestamp()?, bump);
    store_state(vault_account, &vault)?;
    msg!("TreasuryVaultInitialized {}", vault_account.key);
    Ok(())
}

fn process_reserve_for_rebalance(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let orchestrator = next_account_info(account_info_iter)?;
    let orchestrator_role_binding = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let execution_receipt_account = next_account_info(account_info_iter)?;
    let vault_account = next_account_info(account_info_iter)?;

    assert_signer(orchestrator)?;

    let intent: RebalanceIntent = load_state(intent_account)?;
    assert_role_binding(
        program_id,
        orchestrator_role_binding,
        &intent.organization,
        orchestrator.key,
        Role::SettlementOrchestrator,
    )?;
    if intent.state != RebalanceState::Accepted {
        return Err(ObsidianError::InvalidStateTransition.into());
    }

    let execution_receipt: ExecutionReceipt =
        load_state(execution_receipt_account).map_err(|_| ObsidianError::ExecutionReceiptMissing)?;
    if execution_receipt.intent != *intent_account.key || execution_receipt.status != ExecutionStatus::Accepted {
        return Err(ObsidianError::ExecutionReceiptMissing.into());
    }

    let mut vault: TreasuryVault = load_state(vault_account)?;
    if vault.organization != intent.organization {
        return Err(ObsidianError::Unauthorized.into());
    }
    if vault.available_units() < intent.rebalance_amount {
        return Err(ObsidianError::VaultInsufficientBalance.into());
    }

    vault.reserved_units = checked_add(vault.reserved_units, intent.rebalance_amount)?;
    vault.updated_at = current_timestamp()?;
    store_state(vault_account, &vault)?;
    msg!("LocalReserveCreated {}", intent_account.key);
    Ok(())
}

fn process_request_remote_settlement(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    request_ref_hash: [u8; 32],
    policy_ref_hash: [u8; 32],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let orchestrator = next_account_info(account_info_iter)?;
    let orchestrator_role_binding = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let execution_receipt_account = next_account_info(account_info_iter)?;
    let vault_account = next_account_info(account_info_iter)?;
    let settlement_job_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(orchestrator)?;
    assert_system_program(system_program)?;

    let mut intent: RebalanceIntent = load_state(intent_account)?;
    assert_role_binding(
        program_id,
        orchestrator_role_binding,
        &intent.organization,
        orchestrator.key,
        Role::SettlementOrchestrator,
    )?;
    if intent.state != RebalanceState::Accepted {
        return Err(ObsidianError::InvalidStateTransition.into());
    }

    let mut execution_receipt: ExecutionReceipt =
        load_state(execution_receipt_account).map_err(|_| ObsidianError::ExecutionReceiptMissing)?;
    if execution_receipt.intent != *intent_account.key || execution_receipt.status != ExecutionStatus::Accepted {
        return Err(ObsidianError::ExecutionReceiptMissing.into());
    }

    let vault: TreasuryVault = load_state(vault_account)?;
    if vault.organization != intent.organization || vault.reserved_units < intent.rebalance_amount {
        return Err(ObsidianError::VaultReservationMissing.into());
    }

    let (_, bump) = pda::settlement_job(program_id, intent_account.key);
    assert_pda(
        &[b"settlement", intent_account.key.as_ref()],
        program_id,
        settlement_job_account.key,
    )?;
    if account_initialized(settlement_job_account, program_id) {
        return Err(ObsidianError::SettlementJobAlreadyExists.into());
    }

    create_pda_account(
        orchestrator,
        settlement_job_account,
        system_program,
        program_id,
        SettlementJob::SPACE,
        &[b"settlement", intent_account.key.as_ref(), &[bump]],
    )?;

    let now = current_timestamp()?;
    let job = SettlementJob {
        version: crate::organization::state::STATE_VERSION,
        organization: intent.organization,
        intent: *intent_account.key,
        execution_receipt: *execution_receipt_account.key,
        vault: *vault_account.key,
        orchestrator: *orchestrator.key,
        reserved_amount: intent.rebalance_amount,
        request_ref_hash,
        policy_ref_hash,
        remote_receipt: Pubkey::default(),
        state: SettlementState::Requested,
        requested_at: now,
        completed_at: 0,
        failure_code: 0,
        failure_ref_hash: [0u8; 32],
        bump,
    };
    store_state(settlement_job_account, &job)?;

    execution_receipt.status = ExecutionStatus::RemoteSettlementPending;
    store_state(execution_receipt_account, &execution_receipt)?;

    intent.state = RebalanceState::RemoteSettlementPending;
    intent.updated_at = now;
    store_state(intent_account, &intent)?;
    msg!("RemoteSettlementRequested {}", intent_account.key);
    Ok(())
}

fn process_record_remote_receipt(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    remote_tx_hash: [u8; 32],
    adapter_receipt_hash: [u8; 32],
    completion_ref_hash: [u8; 32],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let orchestrator = next_account_info(account_info_iter)?;
    let orchestrator_role_binding = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let settlement_job_account = next_account_info(account_info_iter)?;
    let remote_receipt_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(orchestrator)?;
    assert_system_program(system_program)?;

    let intent: RebalanceIntent = load_state(intent_account)?;
    assert_role_binding(
        program_id,
        orchestrator_role_binding,
        &intent.organization,
        orchestrator.key,
        Role::SettlementOrchestrator,
    )?;

    let mut job: SettlementJob = load_state(settlement_job_account).map_err(|_| ObsidianError::SettlementJobMissing)?;
    if job.intent != *intent_account.key || !matches!(job.state, SettlementState::Requested) {
        return Err(ObsidianError::SettlementJobMissing.into());
    }

    let (_, bump) = pda::remote_receipt(program_id, settlement_job_account.key);
    assert_pda(
        &[b"remote-receipt", settlement_job_account.key.as_ref()],
        program_id,
        remote_receipt_account.key,
    )?;
    if account_initialized(remote_receipt_account, program_id) {
        return Err(ObsidianError::RemoteReceiptAlreadyExists.into());
    }

    create_pda_account(
        orchestrator,
        remote_receipt_account,
        system_program,
        program_id,
        RemoteSettlementReceipt::SPACE,
        &[b"remote-receipt", settlement_job_account.key.as_ref(), &[bump]],
    )?;

    let receipt = RemoteSettlementReceipt {
        version: crate::organization::state::STATE_VERSION,
        organization: intent.organization,
        intent: *intent_account.key,
        settlement_job: *settlement_job_account.key,
        remote_tx_hash,
        adapter_receipt_hash,
        completion_ref_hash,
        recorded_at: current_timestamp()?,
        finalized: false,
        bump,
    };
    store_state(remote_receipt_account, &receipt)?;

    job.remote_receipt = *remote_receipt_account.key;
    job.state = SettlementState::ReceiptRecorded;
    store_state(settlement_job_account, &job)?;
    msg!("RemoteSettlementCompleted {}", intent_account.key);
    Ok(())
}

fn process_finalize_rebalance(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let orchestrator = next_account_info(account_info_iter)?;
    let orchestrator_role_binding = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let execution_receipt_account = next_account_info(account_info_iter)?;
    let settlement_job_account = next_account_info(account_info_iter)?;
    let remote_receipt_account = next_account_info(account_info_iter)?;
    let vault_account = next_account_info(account_info_iter)?;

    assert_signer(orchestrator)?;

    let mut intent: RebalanceIntent = load_state(intent_account)?;
    assert_role_binding(
        program_id,
        orchestrator_role_binding,
        &intent.organization,
        orchestrator.key,
        Role::SettlementOrchestrator,
    )?;
    if intent.state != RebalanceState::RemoteSettlementPending {
        return Err(ObsidianError::InvalidStateTransition.into());
    }

    let mut execution_receipt: ExecutionReceipt =
        load_state(execution_receipt_account).map_err(|_| ObsidianError::ExecutionReceiptMissing)?;
    let mut job: SettlementJob = load_state(settlement_job_account).map_err(|_| ObsidianError::SettlementJobMissing)?;
    let mut remote_receipt: RemoteSettlementReceipt =
        load_state(remote_receipt_account).map_err(|_| ObsidianError::RemoteReceiptMissing)?;
    let mut vault: TreasuryVault = load_state(vault_account)?;

    if job.intent != *intent_account.key
        || job.execution_receipt != *execution_receipt_account.key
        || job.remote_receipt != *remote_receipt_account.key
        || job.state != SettlementState::ReceiptRecorded
    {
        return Err(ObsidianError::SettlementJobMissing.into());
    }
    if remote_receipt.finalized {
        return Err(ObsidianError::InvalidStateTransition.into());
    }
    if vault.reserved_units < job.reserved_amount || vault.total_units < job.reserved_amount {
        return Err(ObsidianError::VaultReservationMissing.into());
    }

    let now = current_timestamp()?;
    vault.reserved_units = checked_sub(vault.reserved_units, job.reserved_amount)?;
    vault.total_units = checked_sub(vault.total_units, job.reserved_amount)?;
    vault.updated_at = now;
    store_state(vault_account, &vault)?;

    remote_receipt.finalized = true;
    store_state(remote_receipt_account, &remote_receipt)?;

    execution_receipt.status = ExecutionStatus::Completed;
    execution_receipt.settled_at = now;
    store_state(execution_receipt_account, &execution_receipt)?;

    job.state = SettlementState::Completed;
    job.completed_at = now;
    store_state(settlement_job_account, &job)?;

    intent.state = RebalanceState::Completed;
    intent.updated_at = now;
    store_state(intent_account, &intent)?;
    msg!("RebalanceCompleted {}", intent_account.key);
    Ok(())
}

fn process_fail_rebalance(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    failure_code: u16,
    failure_ref_hash: [u8; 32],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let orchestrator = next_account_info(account_info_iter)?;
    let orchestrator_role_binding = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let execution_receipt_account = next_account_info(account_info_iter)?;
    let settlement_job_account = next_account_info(account_info_iter)?;
    let vault_account = next_account_info(account_info_iter)?;

    assert_signer(orchestrator)?;

    let mut intent: RebalanceIntent = load_state(intent_account)?;
    assert_role_binding(
        program_id,
        orchestrator_role_binding,
        &intent.organization,
        orchestrator.key,
        Role::SettlementOrchestrator,
    )?;
    if intent.state != RebalanceState::RemoteSettlementPending {
        return Err(ObsidianError::InvalidStateTransition.into());
    }

    let mut execution_receipt: ExecutionReceipt =
        load_state(execution_receipt_account).map_err(|_| ObsidianError::ExecutionReceiptMissing)?;
    let mut job: SettlementJob = load_state(settlement_job_account).map_err(|_| ObsidianError::SettlementJobMissing)?;
    let mut vault: TreasuryVault = load_state(vault_account)?;

    if job.intent != *intent_account.key || !matches!(job.state, SettlementState::Requested | SettlementState::ReceiptRecorded) {
        return Err(ObsidianError::SettlementJobMissing.into());
    }
    if vault.reserved_units < job.reserved_amount {
        return Err(ObsidianError::VaultReservationMissing.into());
    }

    let now = current_timestamp()?;
    vault.reserved_units = checked_sub(vault.reserved_units, job.reserved_amount)?;
    vault.updated_at = now;
    store_state(vault_account, &vault)?;

    execution_receipt.status = ExecutionStatus::Failed;
    store_state(execution_receipt_account, &execution_receipt)?;

    job.state = SettlementState::Failed;
    job.completed_at = now;
    job.failure_code = failure_code;
    job.failure_ref_hash = failure_ref_hash;
    store_state(settlement_job_account, &job)?;

    intent.state = RebalanceState::Failed;
    intent.updated_at = now;
    store_state(intent_account, &intent)?;
    msg!("RebalanceFailed {}", intent_account.key);
    Ok(())
}
