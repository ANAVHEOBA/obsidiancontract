use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::pubkey::Pubkey;

use crate::organization::state::STATE_VERSION;

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettlementState {
    Requested,
    ReceiptRecorded,
    Completed,
    Failed,
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct TreasuryVault {
    pub version: u8,
    pub organization: Pubkey,
    pub authority: Pubkey,
    pub total_units: u64,
    pub reserved_units: u64,
    pub updated_at: i64,
    pub bump: u8,
}

impl TreasuryVault {
    pub const SPACE: usize = 1 + 32 + 32 + 8 + 8 + 8 + 1;

    pub fn available_units(&self) -> u64 {
        self.total_units.saturating_sub(self.reserved_units)
    }
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct SettlementJob {
    pub version: u8,
    pub organization: Pubkey,
    pub intent: Pubkey,
    pub execution_receipt: Pubkey,
    pub vault: Pubkey,
    pub orchestrator: Pubkey,
    pub reserved_amount: u64,
    pub request_ref_hash: [u8; 32],
    pub policy_ref_hash: [u8; 32],
    pub remote_receipt: Pubkey,
    pub state: SettlementState,
    pub requested_at: i64,
    pub completed_at: i64,
    pub failure_code: u16,
    pub failure_ref_hash: [u8; 32],
    pub bump: u8,
}

impl SettlementJob {
    pub const SPACE: usize = 1 + 32 + 32 + 32 + 32 + 32 + 8 + 32 + 32 + 32 + 1 + 8 + 8 + 2 + 32 + 1;
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct RemoteSettlementReceipt {
    pub version: u8,
    pub organization: Pubkey,
    pub intent: Pubkey,
    pub settlement_job: Pubkey,
    pub remote_tx_hash: [u8; 32],
    pub adapter_receipt_hash: [u8; 32],
    pub completion_ref_hash: [u8; 32],
    pub recorded_at: i64,
    pub finalized: bool,
    pub bump: u8,
}

impl RemoteSettlementReceipt {
    pub const SPACE: usize = 1 + 32 + 32 + 32 + 32 + 32 + 32 + 8 + 1 + 1;
}

pub fn new_vault(organization: Pubkey, authority: Pubkey, total_units: u64, updated_at: i64, bump: u8) -> TreasuryVault {
    TreasuryVault {
        version: STATE_VERSION,
        organization,
        authority,
        total_units,
        reserved_units: 0,
        updated_at,
        bump,
    }
}
