use solana_program::{account_info::AccountInfo, entrypoint::ProgramResult, pubkey::Pubkey};

use crate::instruction::ObsidianInstruction;

pub fn process(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    match ObsidianInstruction::unpack(instruction_data)? {
        ObsidianInstruction::Organization(instruction) => {
            crate::organization::processor::process(program_id, accounts, instruction)
        }
        ObsidianInstruction::Rfq(instruction) => {
            crate::rfq::processor::process(program_id, accounts, instruction)
        }
        ObsidianInstruction::Settlement(instruction) => {
            crate::settlement::processor::process(program_id, accounts, instruction)
        }
    }
}
