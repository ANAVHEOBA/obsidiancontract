use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::{
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
    system_program,
};

use crate::{instruction::ObsidianInstruction, organization::state::Role, pda};

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq)]
pub enum OrganizationInstruction {
    CreateOrganization { name: String },
    GrantRole { role: Role },
    SetPolicyLimits {
        max_rebalance_amount: u64,
        approval_threshold: u64,
        max_invited_dealers: u8,
        policy_reference_hash: [u8; 32],
    },
    SetDealerAllowlist { dealers: Vec<Pubkey> },
    ApproveRebalance,
    CancelRebalance,
}

fn encode(instruction: OrganizationInstruction) -> Instruction {
    let data = ObsidianInstruction::Organization(instruction)
        .pack()
        .expect("instruction serialization must succeed");
    Instruction {
        program_id: Pubkey::default(),
        accounts: Vec::new(),
        data,
    }
}

pub fn create_organization(program_id: &Pubkey, admin: Pubkey, name: impl Into<String>) -> (Instruction, Pubkey) {
    let (organization, _) = pda::organization(program_id, &admin);
    let mut instruction = encode(OrganizationInstruction::CreateOrganization { name: name.into() });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(admin, true),
        AccountMeta::new(organization, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, organization)
}

pub fn grant_role(
    program_id: &Pubkey,
    admin: Pubkey,
    organization: Pubkey,
    user: Pubkey,
    role: Role,
) -> (Instruction, Pubkey) {
    let (role_binding, _) = pda::role_binding(program_id, &organization, &user, role);
    let mut instruction = encode(OrganizationInstruction::GrantRole { role });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(admin, true),
        AccountMeta::new_readonly(organization, false),
        AccountMeta::new(role_binding, false),
        AccountMeta::new_readonly(user, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, role_binding)
}

pub fn set_policy_limits(
    program_id: &Pubkey,
    admin: Pubkey,
    organization: Pubkey,
    max_rebalance_amount: u64,
    approval_threshold: u64,
    max_invited_dealers: u8,
    policy_reference_hash: [u8; 32],
) -> (Instruction, Pubkey) {
    let (policy_set, _) = pda::policy(program_id, &organization);
    let mut instruction = encode(OrganizationInstruction::SetPolicyLimits {
        max_rebalance_amount,
        approval_threshold,
        max_invited_dealers,
        policy_reference_hash,
    });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(admin, true),
        AccountMeta::new_readonly(organization, false),
        AccountMeta::new(policy_set, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, policy_set)
}

pub fn set_dealer_allowlist(
    program_id: &Pubkey,
    admin: Pubkey,
    organization: Pubkey,
    dealers: Vec<Pubkey>,
) -> (Instruction, Pubkey) {
    let (allowlist, _) = pda::dealer_allowlist(program_id, &organization);
    let mut instruction = encode(OrganizationInstruction::SetDealerAllowlist { dealers });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(admin, true),
        AccountMeta::new_readonly(organization, false),
        AccountMeta::new(allowlist, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, allowlist)
}

pub fn approve_rebalance(
    program_id: &Pubkey,
    approver: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
) -> (Instruction, Pubkey, Pubkey) {
    let (role_binding, _) = pda::role_binding(program_id, &organization, &approver, Role::Approver);
    let (approval_record, _) = pda::approval_record(program_id, &intent, &approver);
    let mut instruction = encode(OrganizationInstruction::ApproveRebalance);
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(approver, true),
        AccountMeta::new_readonly(role_binding, false),
        AccountMeta::new_readonly(organization, false),
        AccountMeta::new(intent, false),
        AccountMeta::new(approval_record, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, role_binding, approval_record)
}

pub fn cancel_rebalance(
    program_id: &Pubkey,
    actor: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
) -> (Instruction, Pubkey) {
    let (role_binding, _) = pda::role_binding(program_id, &organization, &actor, Role::Operator);
    let mut instruction = encode(OrganizationInstruction::CancelRebalance);
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(actor, true),
        AccountMeta::new_readonly(role_binding, false),
        AccountMeta::new_readonly(organization, false),
        AccountMeta::new(intent, false),
    ];
    (instruction, role_binding)
}
