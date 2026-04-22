use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::pubkey::Pubkey;

pub const STATE_VERSION: u8 = 1;

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Operator,
    Approver,
    Dealer,
    SettlementOrchestrator,
    AuditReviewer,
}

impl Role {
    pub fn as_seed(&self) -> &'static [u8] {
        match self {
            Self::Operator => b"operator",
            Self::Approver => b"approver",
            Self::Dealer => b"dealer",
            Self::SettlementOrchestrator => b"orchestrator",
            Self::AuditReviewer => b"audit",
        }
    }
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct Organization {
    pub version: u8,
    pub admin: Pubkey,
    pub name: String,
    pub created_at: i64,
    pub bump: u8,
}

impl Organization {
    pub const MAX_NAME_LEN: usize = 64;
    pub const SPACE: usize = 1 + 32 + 4 + Self::MAX_NAME_LEN + 8 + 1;
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct RoleBinding {
    pub version: u8,
    pub organization: Pubkey,
    pub user: Pubkey,
    pub role: Role,
    pub granted_at: i64,
    pub bump: u8,
}

impl RoleBinding {
    pub const SPACE: usize = 1 + 32 + 32 + 1 + 8 + 1;
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct PolicySet {
    pub version: u8,
    pub organization: Pubkey,
    pub max_rebalance_amount: u64,
    pub approval_threshold: u64,
    pub max_invited_dealers: u8,
    pub policy_reference_hash: [u8; 32],
    pub updated_at: i64,
    pub bump: u8,
}

impl PolicySet {
    pub const SPACE: usize = 1 + 32 + 8 + 8 + 1 + 32 + 8 + 1;
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct DealerAllowlist {
    pub version: u8,
    pub organization: Pubkey,
    pub dealers: Vec<Pubkey>,
    pub updated_at: i64,
    pub bump: u8,
}

impl DealerAllowlist {
    pub const MAX_DEALERS: usize = 16;
    pub const SPACE: usize = 1 + 32 + 4 + (32 * Self::MAX_DEALERS) + 8 + 1;

    pub fn contains(&self, dealer: &Pubkey) -> bool {
        self.dealers.iter().any(|value| value == dealer)
    }
}

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRecord {
    pub version: u8,
    pub organization: Pubkey,
    pub intent: Pubkey,
    pub approver: Pubkey,
    pub approved_at: i64,
    pub bump: u8,
}

impl ApprovalRecord {
    pub const SPACE: usize = 1 + 32 + 32 + 32 + 8 + 1;
}
