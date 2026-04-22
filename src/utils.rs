use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::{
    account_info::AccountInfo,
    clock::Clock,
    entrypoint::ProgramResult,
    program::invoke_signed,
    program_error::ProgramError,
    pubkey::Pubkey,
    rent::Rent,
    system_instruction, system_program,
    sysvar::Sysvar,
};

use crate::{
    error::ObsidianError,
    organization::state::{Role, RoleBinding},
};

pub fn assert_signer(account: &AccountInfo) -> ProgramResult {
    if !account.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    Ok(())
}

pub fn assert_owned_by(account: &AccountInfo, owner: &Pubkey) -> ProgramResult {
    if account.owner != owner {
        return Err(ProgramError::IncorrectProgramId);
    }
    Ok(())
}

pub fn assert_writable(account: &AccountInfo) -> ProgramResult {
    if !account.is_writable {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(())
}

pub fn assert_system_program(account: &AccountInfo) -> ProgramResult {
    if !system_program::check_id(account.key) {
        return Err(ProgramError::IncorrectProgramId);
    }
    Ok(())
}

pub fn assert_pda(
    seeds: &[&[u8]],
    program_id: &Pubkey,
    expected: &Pubkey,
) -> Result<u8, ProgramError> {
    let (derived, bump) = Pubkey::find_program_address(seeds, program_id);
    if &derived != expected {
        return Err(ProgramError::InvalidSeeds);
    }
    Ok(bump)
}

pub fn account_initialized(account: &AccountInfo, program_id: &Pubkey) -> bool {
    account.owner == program_id && account.lamports() > 0 && !account.data_is_empty()
}

pub fn load_state<T: BorshDeserialize>(account: &AccountInfo) -> Result<T, ProgramError> {
    let data = account.try_borrow_data()?;
    let mut slice: &[u8] = &data;
    T::deserialize(&mut slice).map_err(|_| ProgramError::InvalidAccountData)
}

pub fn store_state<T: BorshSerialize>(account: &AccountInfo, state: &T) -> ProgramResult {
    let mut data = account.try_borrow_mut_data()?;
    data.fill(0);
    state
        .serialize(&mut &mut data[..])
        .map_err(|_| ProgramError::AccountDataTooSmall)
}

pub fn create_pda_account<'a>(
    payer: &AccountInfo<'a>,
    new_account: &AccountInfo<'a>,
    system_program_account: &AccountInfo<'a>,
    program_id: &Pubkey,
    space: usize,
    signer_seeds: &[&[u8]],
) -> ProgramResult {
    assert_signer(payer)?;
    assert_writable(new_account)?;
    assert_system_program(system_program_account)?;

    let rent = Rent::get()?;
    let lamports = rent.minimum_balance(space);

    invoke_signed(
        &system_instruction::create_account(
            payer.key,
            new_account.key,
            lamports,
            space as u64,
            program_id,
        ),
        &[payer.clone(), new_account.clone()],
        &[signer_seeds],
    )
}

pub fn current_timestamp() -> Result<i64, ProgramError> {
    Ok(Clock::get()?.unix_timestamp)
}

pub fn require_string_len(value: &str, max: usize, error: ObsidianError) -> ProgramResult {
    if value.len() > max {
        return Err(error.into());
    }
    Ok(())
}

pub fn require_unique_pubkeys(values: &[Pubkey]) -> ProgramResult {
    for (index, value) in values.iter().enumerate() {
        if values[(index + 1)..].iter().any(|candidate| candidate == value) {
            return Err(ObsidianError::DuplicateDealer.into());
        }
    }
    Ok(())
}

pub fn checked_add(lhs: u64, rhs: u64) -> Result<u64, ProgramError> {
    lhs.checked_add(rhs)
        .ok_or(ObsidianError::ArithmeticOverflow.into())
}

pub fn checked_sub(lhs: u64, rhs: u64) -> Result<u64, ProgramError> {
    lhs.checked_sub(rhs)
        .ok_or(ObsidianError::ArithmeticOverflow.into())
}

pub fn assert_role_binding(
    program_id: &Pubkey,
    role_binding_account: &AccountInfo,
    organization: &Pubkey,
    user: &Pubkey,
    role: Role,
) -> Result<RoleBinding, ProgramError> {
    assert_owned_by(role_binding_account, program_id)?;
    let binding: RoleBinding = load_state(role_binding_account)?;
    if binding.organization != *organization || binding.user != *user || binding.role != role {
        return Err(ObsidianError::InvalidRoleBinding.into());
    }
    Ok(binding)
}
