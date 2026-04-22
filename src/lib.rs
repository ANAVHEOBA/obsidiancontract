#![allow(unexpected_cfgs, deprecated)]

use solana_program::{account_info::AccountInfo, entrypoint, entrypoint::ProgramResult, pubkey::Pubkey};

pub mod error;
pub mod instruction;
pub mod organization;
pub mod pda;
pub mod processor;
pub mod rfq;
pub mod settlement;
pub mod utils;

#[cfg(not(feature = "no-entrypoint"))]
entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    processor::process(program_id, accounts, instruction_data)
}
