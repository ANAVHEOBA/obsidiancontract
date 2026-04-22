use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    pubkey::Pubkey,
};

use crate::{
    error::ObsidianError,
    organization::{
        instruction::OrganizationInstruction,
        state::{ApprovalRecord, DealerAllowlist, Organization, PolicySet, RoleBinding, STATE_VERSION},
    },
    pda,
    rfq::state::{RebalanceIntent, RebalanceState},
    utils::{
        account_initialized, assert_pda, assert_role_binding, assert_signer, assert_system_program,
        assert_writable, create_pda_account, current_timestamp, load_state, require_string_len,
        require_unique_pubkeys, store_state,
    },
};

pub fn process(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction: OrganizationInstruction,
) -> ProgramResult {
    match instruction {
        OrganizationInstruction::CreateOrganization { name } => {
            process_create_organization(program_id, accounts, name)
        }
        OrganizationInstruction::GrantRole { role } => process_grant_role(program_id, accounts, role),
        OrganizationInstruction::SetPolicyLimits {
            max_rebalance_amount,
            approval_threshold,
            max_invited_dealers,
            policy_reference_hash,
        } => process_set_policy_limits(
            program_id,
            accounts,
            max_rebalance_amount,
            approval_threshold,
            max_invited_dealers,
            policy_reference_hash,
        ),
        OrganizationInstruction::SetDealerAllowlist { dealers } => {
            process_set_dealer_allowlist(program_id, accounts, dealers)
        }
        OrganizationInstruction::ApproveRebalance => process_approve_rebalance(program_id, accounts),
        OrganizationInstruction::CancelRebalance => process_cancel_rebalance(program_id, accounts),
    }
}

fn process_create_organization(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    name: String,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let admin = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(admin)?;
    assert_system_program(system_program)?;
    require_string_len(&name, Organization::MAX_NAME_LEN, ObsidianError::NameTooLong)?;

    let (_, bump) = pda::organization(program_id, admin.key);
    assert_pda(&[b"organization", admin.key.as_ref()], program_id, organization_account.key)?;

    if account_initialized(organization_account, program_id) {
        return Err(ObsidianError::OrganizationAlreadyExists.into());
    }

    create_pda_account(
        admin,
        organization_account,
        system_program,
        program_id,
        Organization::SPACE,
        &[b"organization", admin.key.as_ref(), &[bump]],
    )?;

    let organization = Organization {
        version: STATE_VERSION,
        admin: *admin.key,
        name,
        created_at: current_timestamp()?,
        bump,
    };
    store_state(organization_account, &organization)?;
    msg!("OrganizationCreated {}", organization_account.key);
    Ok(())
}

fn process_grant_role(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    role: crate::organization::state::Role,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let admin = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let role_binding_account = next_account_info(account_info_iter)?;
    let user = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(admin)?;
    assert_system_program(system_program)?;

    let organization: Organization = load_state(organization_account)?;
    if organization.admin != *admin.key {
        return Err(ObsidianError::Unauthorized.into());
    }

    let (_, bump) = pda::role_binding(program_id, organization_account.key, user.key, role);
    assert_pda(
        &[b"role", organization_account.key.as_ref(), user.key.as_ref(), role.as_seed()],
        program_id,
        role_binding_account.key,
    )?;

    if account_initialized(role_binding_account, program_id) {
        return Err(ObsidianError::AccountAlreadyInitialized.into());
    }

    create_pda_account(
        admin,
        role_binding_account,
        system_program,
        program_id,
        RoleBinding::SPACE,
        &[
            b"role",
            organization_account.key.as_ref(),
            user.key.as_ref(),
            role.as_seed(),
            &[bump],
        ],
    )?;

    let role_binding = RoleBinding {
        version: STATE_VERSION,
        organization: *organization_account.key,
        user: *user.key,
        role,
        granted_at: current_timestamp()?,
        bump,
    };
    store_state(role_binding_account, &role_binding)?;
    msg!("RoleGranted {:?} {}", role, user.key);
    Ok(())
}

fn process_set_policy_limits(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    max_rebalance_amount: u64,
    approval_threshold: u64,
    max_invited_dealers: u8,
    policy_reference_hash: [u8; 32],
) -> ProgramResult {
    if max_rebalance_amount == 0 || approval_threshold > max_rebalance_amount || max_invited_dealers == 0 {
        return Err(ObsidianError::InvalidPolicy.into());
    }

    let account_info_iter = &mut accounts.iter();
    let admin = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let policy_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(admin)?;
    assert_system_program(system_program)?;

    let organization: Organization = load_state(organization_account)?;
    if organization.admin != *admin.key {
        return Err(ObsidianError::Unauthorized.into());
    }

    let (_, bump) = pda::policy(program_id, organization_account.key);
    assert_pda(&[b"policy", organization_account.key.as_ref()], program_id, policy_account.key)?;

    if !account_initialized(policy_account, program_id) {
        create_pda_account(
            admin,
            policy_account,
            system_program,
            program_id,
            PolicySet::SPACE,
            &[b"policy", organization_account.key.as_ref(), &[bump]],
        )?;
    } else {
        assert_writable(policy_account)?;
    }

    let policy = PolicySet {
        version: STATE_VERSION,
        organization: *organization_account.key,
        max_rebalance_amount,
        approval_threshold,
        max_invited_dealers,
        policy_reference_hash,
        updated_at: current_timestamp()?,
        bump,
    };
    store_state(policy_account, &policy)?;
    msg!("PolicyUpdated {}", organization_account.key);
    Ok(())
}

fn process_set_dealer_allowlist(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    dealers: Vec<Pubkey>,
) -> ProgramResult {
    if dealers.len() > DealerAllowlist::MAX_DEALERS {
        return Err(ObsidianError::TooManyDealers.into());
    }
    require_unique_pubkeys(&dealers)?;

    let account_info_iter = &mut accounts.iter();
    let admin = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let allowlist_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(admin)?;
    assert_system_program(system_program)?;

    let organization: Organization = load_state(organization_account)?;
    if organization.admin != *admin.key {
        return Err(ObsidianError::Unauthorized.into());
    }

    let (_, bump) = pda::dealer_allowlist(program_id, organization_account.key);
    assert_pda(
        &[b"dealers", organization_account.key.as_ref()],
        program_id,
        allowlist_account.key,
    )?;

    if !account_initialized(allowlist_account, program_id) {
        create_pda_account(
            admin,
            allowlist_account,
            system_program,
            program_id,
            DealerAllowlist::SPACE,
            &[b"dealers", organization_account.key.as_ref(), &[bump]],
        )?;
    } else {
        assert_writable(allowlist_account)?;
    }

    let allowlist = DealerAllowlist {
        version: STATE_VERSION,
        organization: *organization_account.key,
        dealers,
        updated_at: current_timestamp()?,
        bump,
    };
    store_state(allowlist_account, &allowlist)?;
    msg!("DealerAllowlistUpdated {}", organization_account.key);
    Ok(())
}

fn process_approve_rebalance(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let approver = next_account_info(account_info_iter)?;
    let role_binding_account = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;
    let approval_record_account = next_account_info(account_info_iter)?;
    let system_program = next_account_info(account_info_iter)?;

    assert_signer(approver)?;
    assert_system_program(system_program)?;

    let _organization: Organization = load_state(organization_account)?;
    assert_role_binding(
        program_id,
        role_binding_account,
        organization_account.key,
        approver.key,
        crate::organization::state::Role::Approver,
    )?;

    let mut intent: RebalanceIntent = load_state(intent_account)?;
    if intent.organization != *organization_account.key {
        return Err(ObsidianError::Unauthorized.into());
    }
    if !intent.approval_required {
        return Err(ObsidianError::ApprovalNotRequired.into());
    }
    if intent.state != RebalanceState::ApprovalPending {
        return Err(ObsidianError::InvalidStateTransition.into());
    }

    let (_, bump) = pda::approval_record(program_id, intent_account.key, approver.key);
    assert_pda(
        &[b"approval", intent_account.key.as_ref(), approver.key.as_ref()],
        program_id,
        approval_record_account.key,
    )?;

    if account_initialized(approval_record_account, program_id) {
        return Err(ObsidianError::AlreadyApproved.into());
    }

    create_pda_account(
        approver,
        approval_record_account,
        system_program,
        program_id,
        ApprovalRecord::SPACE,
        &[b"approval", intent_account.key.as_ref(), approver.key.as_ref(), &[bump]],
    )?;

    let approved_at = current_timestamp()?;
    let record = ApprovalRecord {
        version: STATE_VERSION,
        organization: *organization_account.key,
        intent: *intent_account.key,
        approver: *approver.key,
        approved_at,
        bump,
    };
    store_state(approval_record_account, &record)?;

    intent.state = RebalanceState::Open;
    intent.approved_at = approved_at;
    intent.updated_at = approved_at;
    store_state(intent_account, &intent)?;
    msg!("RebalanceApproved {}", intent_account.key);
    Ok(())
}

fn process_cancel_rebalance(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let actor = next_account_info(account_info_iter)?;
    let role_binding_account = next_account_info(account_info_iter)?;
    let organization_account = next_account_info(account_info_iter)?;
    let intent_account = next_account_info(account_info_iter)?;

    assert_signer(actor)?;
    let organization: Organization = load_state(organization_account)?;

    let is_admin = organization.admin == *actor.key;
    if !is_admin {
        assert_role_binding(
            program_id,
            role_binding_account,
            organization_account.key,
            actor.key,
            crate::organization::state::Role::Operator,
        )?;
    }

    let mut intent: RebalanceIntent = load_state(intent_account)?;
    if intent.organization != *organization_account.key {
        return Err(ObsidianError::Unauthorized.into());
    }

    match intent.state {
        RebalanceState::ApprovalPending | RebalanceState::Open | RebalanceState::Quoted => {}
        _ => return Err(ObsidianError::InvalidStateTransition.into()),
    }

    let now = current_timestamp()?;
    intent.state = RebalanceState::Cancelled;
    intent.updated_at = now;
    store_state(intent_account, &intent)?;
    msg!("RebalanceCancelled {}", intent_account.key);
    Ok(())
}
