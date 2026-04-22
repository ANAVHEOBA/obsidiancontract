use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::pubkey::Pubkey;

use crate::organization::state::{DealerAllowlist, STATE_VERSION};

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebalanceState {
    ApprovalPending,
    Open,
    Quoted,
    Accepted,
    RemoteSettlementPending,
    Completed,
    Expired,
    Cancelled,
    Failed,
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionStatus {
    Accepted,
    RemoteSettlementPending,
    Completed,
    Failed,
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct RebalanceIntent {
    pub version: u8,
    pub organization: Pubkey,
    pub rebalance_id: u64,
    pub operator: Pubkey,
    pub source_chain: String,
    pub source_asset: String,
    pub target_asset: String,
    pub rebalance_amount: u64,
    pub expiry_ts: i64,
    pub invited_dealers: Vec<Pubkey>,
    pub size_band_commitment: [u8; 32],
    pub min_execution_commitment: [u8; 32],
    pub confidential_ref_hash: [u8; 32],
    pub state: RebalanceState,
    pub approval_required: bool,
    pub approved_at: i64,
    pub quote_count: u16,
    pub accepted_quote: Pubkey,
    pub execution_receipt: Pubkey,
    pub created_at: i64,
    pub updated_at: i64,
    pub bump: u8,
}

impl RebalanceIntent {
    pub const MAX_CHAIN_LEN: usize = 16;
    pub const MAX_ASSET_LEN: usize = 16;
    pub const MAX_INVITED_DEALERS: usize = DealerAllowlist::MAX_DEALERS;
    pub const SPACE: usize = 1
        + 32
        + 8
        + 32
        + 4
        + Self::MAX_CHAIN_LEN
        + 4
        + Self::MAX_ASSET_LEN
        + 4
        + Self::MAX_ASSET_LEN
        + 8
        + 8
        + 4
        + (32 * Self::MAX_INVITED_DEALERS)
        + 32
        + 32
        + 32
        + 1
        + 1
        + 8
        + 2
        + 32
        + 32
        + 8
        + 8
        + 1;

    pub fn quote_submission_allowed(&self) -> bool {
        matches!(self.state, RebalanceState::Open | RebalanceState::Quoted)
    }
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct QuoteCommitment {
    pub version: u8,
    pub organization: Pubkey,
    pub intent: Pubkey,
    pub dealer: Pubkey,
    pub quote_commitment_hash: [u8; 32],
    pub quote_reference_hash: [u8; 32],
    pub submitted_at: i64,
    pub bump: u8,
}

impl QuoteCommitment {
    pub const SPACE: usize = 1 + 32 + 32 + 32 + 32 + 32 + 8 + 1;
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct ExecutionReceipt {
    pub version: u8,
    pub organization: Pubkey,
    pub intent: Pubkey,
    pub selected_quote: Pubkey,
    pub operator: Pubkey,
    pub dealer: Pubkey,
    pub accepted_quote_reference_hash: [u8; 32],
    pub selection_receipt_hash: [u8; 32],
    pub status: ExecutionStatus,
    pub accepted_at: i64,
    pub settled_at: i64,
    pub bump: u8,
}

impl ExecutionReceipt {
    pub const SPACE: usize = 1 + 32 + 32 + 32 + 32 + 32 + 32 + 32 + 1 + 8 + 8 + 1;
}

pub fn new_intent(
    organization: Pubkey,
    rebalance_id: u64,
    operator: Pubkey,
    source_chain: String,
    source_asset: String,
    target_asset: String,
    rebalance_amount: u64,
    expiry_ts: i64,
    invited_dealers: Vec<Pubkey>,
    size_band_commitment: [u8; 32],
    min_execution_commitment: [u8; 32],
    confidential_ref_hash: [u8; 32],
    state: RebalanceState,
    approval_required: bool,
    created_at: i64,
    bump: u8,
) -> RebalanceIntent {
    RebalanceIntent {
        version: STATE_VERSION,
        organization,
        rebalance_id,
        operator,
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
        approved_at: 0,
        quote_count: 0,
        accepted_quote: Pubkey::default(),
        execution_receipt: Pubkey::default(),
        created_at,
        updated_at: created_at,
        bump,
    }
}
