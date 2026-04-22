use solana_program::pubkey::Pubkey;

use crate::organization::state::Role;

pub fn organization(program_id: &Pubkey, admin: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"organization", admin.as_ref()], program_id)
}

pub fn role_binding(
    program_id: &Pubkey,
    organization: &Pubkey,
    user: &Pubkey,
    role: Role,
) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[b"role", organization.as_ref(), user.as_ref(), role.as_seed()],
        program_id,
    )
}

pub fn policy(program_id: &Pubkey, organization: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"policy", organization.as_ref()], program_id)
}

pub fn dealer_allowlist(program_id: &Pubkey, organization: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"dealers", organization.as_ref()], program_id)
}

pub fn approval_record(program_id: &Pubkey, intent: &Pubkey, approver: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"approval", intent.as_ref(), approver.as_ref()], program_id)
}

pub fn rebalance_intent(program_id: &Pubkey, organization: &Pubkey, rebalance_id: u64) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[b"intent", organization.as_ref(), &rebalance_id.to_le_bytes()],
        program_id,
    )
}

pub fn quote_commitment(program_id: &Pubkey, intent: &Pubkey, dealer: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"quote", intent.as_ref(), dealer.as_ref()], program_id)
}

pub fn execution_receipt(program_id: &Pubkey, intent: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"execution", intent.as_ref()], program_id)
}

pub fn treasury_vault(program_id: &Pubkey, organization: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"vault", organization.as_ref()], program_id)
}

pub fn settlement_job(program_id: &Pubkey, intent: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"settlement", intent.as_ref()], program_id)
}

pub fn remote_receipt(program_id: &Pubkey, settlement_job: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[b"remote-receipt", settlement_job.as_ref()], program_id)
}
