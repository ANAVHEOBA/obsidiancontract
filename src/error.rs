use solana_program::program_error::ProgramError;
use thiserror::Error;

#[derive(Error, Debug, Copy, Clone, PartialEq, Eq)]
#[repr(u32)]
pub enum ObsidianError {
    #[error("invalid instruction data")]
    InvalidInstruction = 0,
    #[error("caller is not authorized")]
    Unauthorized = 1,
    #[error("organization already exists")]
    OrganizationAlreadyExists = 2,
    #[error("rebalance intent already exists")]
    RebalanceAlreadyExists = 3,
    #[error("account already initialized")]
    AccountAlreadyInitialized = 4,
    #[error("invalid role binding")]
    InvalidRoleBinding = 5,
    #[error("name is too long")]
    NameTooLong = 6,
    #[error("string field is too long")]
    StringTooLong = 7,
    #[error("too many dealers")]
    TooManyDealers = 8,
    #[error("duplicate dealer detected")]
    DuplicateDealer = 9,
    #[error("policy limits are invalid")]
    InvalidPolicy = 10,
    #[error("policy has not been configured")]
    PolicyNotConfigured = 11,
    #[error("dealer is not allowlisted")]
    DealerNotAllowed = 12,
    #[error("rebalance amount exceeds policy")]
    PolicyLimitExceeded = 13,
    #[error("approval is required")]
    ApprovalRequired = 14,
    #[error("approval is not required")]
    ApprovalNotRequired = 15,
    #[error("rebalance already approved")]
    AlreadyApproved = 16,
    #[error("invalid state transition")]
    InvalidStateTransition = 17,
    #[error("rfq has expired")]
    RfqExpired = 18,
    #[error("rfq has not expired")]
    RfqNotExpired = 19,
    #[error("dealer has already submitted a quote")]
    QuoteAlreadySubmitted = 20,
    #[error("quote was not found")]
    QuoteNotFound = 21,
    #[error("selected quote is not valid for the intent")]
    InvalidQuoteSelection = 22,
    #[error("execution receipt already exists")]
    ExecutionReceiptAlreadyExists = 23,
    #[error("execution receipt missing")]
    ExecutionReceiptMissing = 24,
    #[error("treasury vault already exists")]
    VaultAlreadyInitialized = 25,
    #[error("insufficient unreserved vault balance")]
    VaultInsufficientBalance = 26,
    #[error("vault reservation missing")]
    VaultReservationMissing = 27,
    #[error("settlement job already exists")]
    SettlementJobAlreadyExists = 28,
    #[error("settlement job missing")]
    SettlementJobMissing = 29,
    #[error("remote receipt already exists")]
    RemoteReceiptAlreadyExists = 30,
    #[error("remote receipt missing")]
    RemoteReceiptMissing = 31,
    #[error("arithmetic overflow")]
    ArithmeticOverflow = 32,
}

impl From<ObsidianError> for ProgramError {
    fn from(value: ObsidianError) -> Self {
        ProgramError::Custom(value as u32)
    }
}
