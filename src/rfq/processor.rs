use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    pubkey::Pubkey,
};

use crate::{
    error::ObsidianError,
    organization::state::{DealerAllowlist, Organization, PolicySet, Role},
    pda,
    rfq::{
        instruction::RfqInstruction,
        state::{new_intent, ExecutionReceipt, ExecutionStatus, QuoteCommitment, RebalanceIntent, RebalanceState},
    },
    utils::{
        account_initialized, assert_pda, assert_role_binding, assert_signer, assert_system_program,
        create_pda_account, current_timestamp, load_state, require_string_len,
        require_unique_pubkeys, store_state,
    },
};

pub fn process(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction: RfqInstruction,
) -> ProgramResult {
    match instruction {
        RfqInstruction::CreateRebalanceIntent {
            rebalance_id,
            source_chain,
            source_asset,
            target_asset,
            rebalance_amount,
            expiry_ts,
            invited_dealers,
            size_band_commitment,
            min_execution_commitment,
            confidential_ref_hash,
        } => process_create_rebalance_intent(
            program_id,
            accounts,
            rebalance_id,
            source_chain,
            source_asset,
            target_asset,
            rebalance_amount,
            expiry_ts,
            invited_dealers,
            size_band_commitment,
            min_execution_commitment,
            confidential_ref_hash,
        ),
        RfqInstruction::SubmitQuoteCommitment {
            quote_commitment_hash,
            quote_reference_hash,
        } => process_submit_quote_commitment(
            program_id,
            accounts,
            quote_commitment_hash,
            quote_reference_hash,
        ),
        RfqInstruction::AcceptQuote {
            selection_receipt_hash,
            accepted_quote_reference_hash,
        } => process_accept_quote(
            program_id,
            accounts,
            selection_receipt_hash,
            accepted_quote_reference_hash,
        ),
        RfqInstruction::ExpireRfq => process_expire_rfq(accounts),
    }
}

#[allow(clippy::too_many_arguments)]
fn process_create_rebalance_intent(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    rebalance_id: u64,
    source_chain: String,
    source_asset: String,
    target_asset: String,
    rebalance_amount: u64,
    expiry_ts: i64,
    invited_dealers: Vec<Pubkey>,
    size_band_commitment: [u8; 32],
    min_execution_commitment: [u8; 32],
    confidential_ref_hash: [u8; 32],
) -> ProgramResult {
    if invited_dealers.is_empty() || invited_dealers.len() > RebalanceIntent::MAX_INVITED_DEALERS {
        return Err(ObsidianError::TooManyDealers.into());
    }
    require_unique_pubkeys(&invited_dealers)?;
    require_string_len(&source_chain, RebalanceIntent::MAX_CHAIN_LEN, ObsidianError::StringTooLong)?;
    require_string_len(&source_asset, RebalanceIntent::MAX_ASSET_LEN, ObsidianError::StringTooLong)?;
    require_string_len(&target_asset, RebalanceIntent::MAX_ASSET_LEN, ObsidianError::StringTooLong)?;

    let account_info_iter = &mut accounts.iter();
    let operator = next_account_info(account_info_iter)?;
    let operator_role_binding = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let policy_account = next_account_info(account_info_iter)?;
    let allowlist_account = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(operator)?;
    assert_system_program(system_program)?;

    let _organization: Organization = load_state(organization_account)?;
    assert_role_binding(
        program_id,
        operator_role_binding,
        organization_account.key,
        operator.key,
        Role::Operator,
    )?;
    let policy: PolicySet = load_state(policy_account).map_err(|_| ObsidianError::PolicyNotConfigured)?;
    if policy.organization != *organization_account.key {
        return Err(ObsidianError::PolicyNotConfigured.into());
    }
    let allowlist: DealerAllowlist = load_state(allowlist_account)?;
    if allowlist.organization != *organization_account.key {
        return Err(ObsidianError::DealerNotAllowed.into());
    }
    if invited_dealers.len() > policy.max_invited_dealers as usize {
        return Err(ObsidianError::TooManyDealers.into());
    }
    if rebalance_amount == 0 || rebalance_amount > policy.max_rebalance_amount {
        return Err(ObsidianError::PolicyLimitExceeded.into());
    }

    for dealer in &invited_dealers {
        if !allowlist.contains(dealer) {
            return Err(ObsidianError::DealerNotAllowed.into());
        }
    }

    let now = current_timestamp()?;
    if expiry_ts <= now {
        return Err(ObsidianError::RfqExpired.into());
    }

    let (_, bump) = pda::rebalance_intent(program_id, organization_account.key, rebalance_id);
    assert_pda(
        &[b"intent", organization_account.key.as_ref(), &rebalance_id.to_le_bytes()],
        program_id,
        intent_account.key,
    )?;

    if account_initialized(intent_account, program_id) {
        return Err(ObsidianError::RebalanceAlreadyExists.into());
    }

    create_pda_account(
        operator,
        intent_account,
        system_program,
        program_id,
        RebalanceIntent::SPACE,
        &[b"intent", organization_account.key.as_ref(), &rebalance_id.to_le_bytes(), &[bump]],
    )?;

    let approval_required = rebalance_amount > policy.approval_threshold;
    let state = if approval_required {
        RebalanceState::ApprovalPending
    } else {
        RebalanceState::Open
    };

    let intent = new_intent(
        *organization_account.key,
        rebalance_id,
        *operator.key,
        source_chain,
        source_asset,
        target_asset,
        rebalance_amount,
        expiry_ts,
        invited_dealers,
        size_band_commitment,
        min_execution_commitment,
        confidential_ref_hash,
        state,
        approval_required,
        now,
        bump,
    );
    store_state(intent_account, &intent)?;
    msg!("RebalanceRfqOpened {}", intent_account.key);
    Ok(())
}

fn process_submit_quote_commitment(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    quote_commitment_hash: [u8; 32],
    quote_reference_hash: [u8; 32],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let dealer = next_account_info(account_info_iter)?;
    let dealer_role_binding = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let quote_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(dealer)?;
    assert_system_program(system_program)?;

    let mut intent: RebalanceIntent = load_state(intent_account)?;
    if !intent.quote_submission_allowed() {
        return Err(ObsidianError::InvalidStateTransition.into());
    }

    let now = current_timestamp()?;
    if now >= intent.expiry_ts {
        return Err(ObsidianError::RfqExpired.into());
    }
    if !intent.invited_dealers.iter().any(|value| value == dealer.key) {
        return Err(ObsidianError::DealerNotAllowed.into());
    }

    assert_role_binding(
        program_id,
        dealer_role_binding,
        &intent.organization,
        dealer.key,
        Role::Dealer,
    )?;

    let (_, bump) = pda::quote_commitment(program_id, intent_account.key, dealer.key);
    assert_pda(
        &[b"quote", intent_account.key.as_ref(), dealer.key.as_ref()],
        program_id,
        quote_account.key,
    )?;

    if account_initialized(quote_account, program_id) {
        return Err(ObsidianError::QuoteAlreadySubmitted.into());
    }

    create_pda_account(
        dealer,
        quote_account,
        system_program,
        program_id,
        QuoteCommitment::SPACE,
        &[b"quote", intent_account.key.as_ref(), dealer.key.as_ref(), &[bump]],
    )?;

    let quote = QuoteCommitment {
        version: crate::organization::state::STATE_VERSION,
        organization: intent.organization,
        intent: *intent_account.key,
        dealer: *dealer.key,
        quote_commitment_hash,
        quote_reference_hash,
        submitted_at: now,
        bump,
    };
    store_state(quote_account, &quote)?;

    intent.quote_count = intent.quote_count.saturating_add(1);
    if intent.state == RebalanceState::Open {
        intent.state = RebalanceState::Quoted;
    }
    intent.updated_at = now;
    store_state(intent_account, &intent)?;
    msg!("QuoteSubmitted {} {}", intent_account.key, dealer.key);
    Ok(())
}

fn process_accept_quote(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    selection_receipt_hash: [u8; 32],
    accepted_quote_reference_hash: [u8; 32],
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let operator = next_account_info(account_info_iter)?;
    let operator_role_binding = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let selected_quote_account = next_account_info(account_info_iter)?;
    let execution_receipt_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(operator)?;
    assert_system_program(system_program)?;

    let mut intent: RebalanceIntent = load_state(intent_account)?;
    assert_role_binding(
        program_id,
        operator_role_binding,
        &intent.organization,
        operator.key,
        Role::Operator,
    )?;

    if !matches!(intent.state, RebalanceState::Open | RebalanceState::Quoted) {
        return Err(ObsidianError::InvalidStateTransition.into());
    }
    if intent.approval_required && intent.state == RebalanceState::ApprovalPending {
        return Err(ObsidianError::ApprovalRequired.into());
    }
    if current_timestamp()? >= intent.expiry_ts {
        return Err(ObsidianError::RfqExpired.into());
    }

    let quote: QuoteCommitment = load_state(selected_quote_account).map_err(|_| ObsidianError::QuoteNotFound)?;
    if quote.intent != *intent_account.key || quote.organization != intent.organization {
        return Err(ObsidianError::InvalidQuoteSelection.into());
    }

    let (_, bump) = pda::execution_receipt(program_id, intent_account.key);
    assert_pda(
        &[b"execution", intent_account.key.as_ref()],
        program_id,
        execution_receipt_account.key,
    )?;

    if account_initialized(execution_receipt_account, program_id) {
        return Err(ObsidianError::ExecutionReceiptAlreadyExists.into());
    }

    create_pda_account(
        operator,
        execution_receipt_account,
        system_program,
        program_id,
        ExecutionReceipt::SPACE,
        &[b"execution", intent_account.key.as_ref(), &[bump]],
    )?;

    let now = current_timestamp()?;
    let receipt = ExecutionReceipt {
        version: crate::organization::state::STATE_VERSION,
        organization: intent.organization,
        intent: *intent_account.key,
        selected_quote: *selected_quote_account.key,
        operator: *operator.key,
        dealer: quote.dealer,
        accepted_quote_reference_hash,
        selection_receipt_hash,
        status: ExecutionStatus::Accepted,
        accepted_at: now,
        settled_at: 0,
        bump,
    };
    store_state(execution_receipt_account, &receipt)?;

    intent.state = RebalanceState::Accepted;
    intent.accepted_quote = *selected_quote_account.key;
    intent.execution_receipt = *execution_receipt_account.key;
    intent.updated_at = now;
    store_state(intent_account, &intent)?;
    msg!("QuoteAccepted {} {}", intent_account.key, selected_quote_account.key);
    Ok(())
}

fn process_expire_rfq(accounts: &[AccountInfo]) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let actor = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;

    assert_signer(actor)?;
    let mut intent: RebalanceIntent = load_state(intent_account)?;
    match intent.state {
        RebalanceState::ApprovalPending | RebalanceState::Open | RebalanceState::Quoted => {}
        _ => return Err(ObsidianError::InvalidStateTransition.into()),
    }

    let now = current_timestamp()?;
    if now < intent.expiry_ts {
        return Err(ObsidianError::RfqNotExpired.into());
    }

    intent.state = RebalanceState::Expired;
    intent.updated_at = now;
    store_state(intent_account, &intent)?;
    msg!("RfqExpired {}", intent_account.key);
    Ok(())
}
