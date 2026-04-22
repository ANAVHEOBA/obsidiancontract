use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::program_error::ProgramError;

use crate::{
    organization::instruction::OrganizationInstruction,
    rfq::instruction::RfqInstruction,
    settlement::instruction::SettlementInstruction,
};

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq)]
pub enum ObsidianInstruction {
    Organization(OrganizationInstruction),
    Rfq(RfqInstruction),
    Settlement(SettlementInstruction),
}

impl ObsidianInstruction {
    pub fn unpack(input: &[u8]) -> Result<Self, ProgramError> {
        let mut slice = input;
        Self::deserialize(&mut slice).map_err(|_| ProgramError::InvalidInstructionData)
    }

    pub fn pack(&self) -> Result<Vec<u8>, ProgramError> {
        let mut data = Vec::new();
        self.serialize(&mut data)
            .map_err(|_| ProgramError::InvalidInstructionData)?;
        Ok(data)
    }
}
