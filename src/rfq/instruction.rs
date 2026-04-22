use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::{
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
    system_program,
};

use crate::{instruction::ObsidianInstruction, organization::state::Role, pda};

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq)]
pub enum RfqInstruction {
    CreateRebalanceIntent {
        rebalance_id: u64,
        source_chain: String,
        source_asset: String,
        target_asset: String,
        rebalance_amount: u64,
        expiry_ts: i64,
        invited_dealers: Vec<Pubkey>,
        size_band_commitment: [u8; 32],
        min_execution_commitment: [u8; 32],
        confidential_ref_hash: [u8; 32],
    },
    SubmitQuoteCommitment {
        quote_commitment_hash: [u8; 32],
        quote_reference_hash: [u8; 32],
    },
    AcceptQuote {
        selection_receipt_hash: [u8; 32],
        accepted_quote_reference_hash: [u8; 32],
    },
    ExpireRfq,
}

fn encode(instruction: RfqInstruction) -> Instruction {
    let data = ObsidianInstruction::Rfq(instruction)
        .pack()
        .expect("instruction serialization must succeed");
    Instruction {
        program_id: Pubkey::default(),
        accounts: Vec::new(),
        data,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn create_rebalance_intent(
    program_id: &Pubkey,
    operator: Pubkey,
    organization: Pubkey,
    rebalance_id: u64,
    source_chain: impl Into<String>,
    source_asset: impl Into<String>,
    target_asset: impl Into<String>,
    rebalance_amount: u64,
    expiry_ts: i64,
    invited_dealers: Vec<Pubkey>,
    size_band_commitment: [u8; 32],
    min_execution_commitment: [u8; 32],
    confidential_ref_hash: [u8; 32],
) -> (Instruction, Pubkey, Pubkey, Pubkey, Pubkey) {
    let (operator_role, _) = pda::role_binding(program_id, &organization, &operator, Role::Operator);
    let (policy, _) = pda::policy(program_id, &organization);
    let (allowlist, _) = pda::dealer_allowlist(program_id, &organization);
    let (intent, _) = pda::rebalance_intent(program_id, &organization, rebalance_id);

    let mut instruction = encode(RfqInstruction::CreateRebalanceIntent {
        rebalance_id,
        source_chain: source_chain.into(),
        source_asset: source_asset.into(),
        target_asset: target_asset.into(),
        rebalance_amount,
        expiry_ts,
        invited_dealers,
        size_band_commitment,
        min_execution_commitment,
        confidential_ref_hash,
    });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(operator, true),
        AccountMeta::new_readonly(operator_role, false),
        AccountMeta::new_readonly(organization, false),
        AccountMeta::new_readonly(policy, false),
        AccountMeta::new_readonly(allowlist, false),
        AccountMeta::new(intent, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, operator_role, policy, allowlist, intent)
}

pub fn submit_quote_commitment(
    program_id: &Pubkey,
    dealer: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
    quote_commitment_hash: [u8; 32],
    quote_reference_hash: [u8; 32],
) -> (Instruction, Pubkey, Pubkey) {
    let (dealer_role, _) = pda::role_binding(program_id, &organization, &dealer, Role::Dealer);
    let (quote_commitment, _) = pda::quote_commitment(program_id, &intent, &dealer);
    let mut instruction = encode(RfqInstruction::SubmitQuoteCommitment {
        quote_commitment_hash,
        quote_reference_hash,
    });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(dealer, true),
        AccountMeta::new_readonly(dealer_role, false),
        AccountMeta::new(intent, false),
        AccountMeta::new(quote_commitment, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, dealer_role, quote_commitment)
}

pub fn accept_quote(
    program_id: &Pubkey,
    operator: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
    selected_quote: Pubkey,
    selection_receipt_hash: [u8; 32],
    accepted_quote_reference_hash: [u8; 32],
) -> (Instruction, Pubkey, Pubkey) {
    let (operator_role, _) = pda::role_binding(program_id, &organization, &operator, Role::Operator);
    let (execution_receipt, _) = pda::execution_receipt(program_id, &intent);
    let mut instruction = encode(RfqInstruction::AcceptQuote {
        selection_receipt_hash,
        accepted_quote_reference_hash,
    });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(operator, true),
        AccountMeta::new_readonly(operator_role, false),
        AccountMeta::new(intent, false),
        AccountMeta::new_readonly(selected_quote, false),
        AccountMeta::new(execution_receipt, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, operator_role, execution_receipt)
}

pub fn expire_rfq(program_id: &Pubkey, actor: Pubkey, intent: Pubkey) -> Instruction {
    let mut instruction = encode(RfqInstruction::ExpireRfq);
    instruction.program_id = *program_id;
    instruction.accounts = vec![AccountMeta::new(actor, true), AccountMeta::new(intent, false)];
    instruction
}
