use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::{
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
    system_program,
};

use crate::{instruction::ObsidianInstruction, organization::state::Role, pda};

#[derive(BorshSerialize, BorshDeserialize, Debug, Clone, PartialEq)]
pub enum SettlementInstruction {
    InitializeTreasuryVault { total_units: u64 },
    ReserveForRebalance,
    RequestRemoteSettlement {
        request_ref_hash: [u8; 32],
        policy_ref_hash: [u8; 32],
    },
    RecordRemoteReceipt {
        remote_tx_hash: [u8; 32],
        adapter_receipt_hash: [u8; 32],
        completion_ref_hash: [u8; 32],
    },
    FinalizeRebalance,
    FailRebalance {
        failure_code: u16,
        failure_ref_hash: [u8; 32],
    },
}

fn encode(instruction: SettlementInstruction) -> Instruction {
    let data = ObsidianInstruction::Settlement(instruction)
        .pack()
        .expect("instruction serialization must succeed");
    Instruction {
        program_id: Pubkey::default(),
        accounts: Vec::new(),
        data,
    }
}

pub fn initialize_treasury_vault(
    program_id: &Pubkey,
    admin: Pubkey,
    organization: Pubkey,
    total_units: u64,
) -> (Instruction, Pubkey) {
    let (vault, _) = pda::treasury_vault(program_id, &organization);
    let mut instruction = encode(SettlementInstruction::InitializeTreasuryVault { total_units });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(admin, true),
        AccountMeta::new_readonly(organization, false),
        AccountMeta::new(vault, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, vault)
}

pub fn reserve_for_rebalance(
    program_id: &Pubkey,
    orchestrator: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
    execution_receipt: Pubkey,
) -> (Instruction, Pubkey, Pubkey) {
    let (orchestrator_role, _) =
        pda::role_binding(program_id, &organization, &orchestrator, Role::SettlementOrchestrator);
    let (vault, _) = pda::treasury_vault(program_id, &organization);
    let mut instruction = encode(SettlementInstruction::ReserveForRebalance);
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(orchestrator, true),
        AccountMeta::new_readonly(orchestrator_role, false),
        AccountMeta::new_readonly(intent, false),
        AccountMeta::new_readonly(execution_receipt, false),
        AccountMeta::new(vault, false),
    ];
    (instruction, orchestrator_role, vault)
}

pub fn request_remote_settlement(
    program_id: &Pubkey,
    orchestrator: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
    execution_receipt: Pubkey,
    request_ref_hash: [u8; 32],
    policy_ref_hash: [u8; 32],
) -> (Instruction, Pubkey, Pubkey, Pubkey) {
    let (orchestrator_role, _) =
        pda::role_binding(program_id, &organization, &orchestrator, Role::SettlementOrchestrator);
    let (vault, _) = pda::treasury_vault(program_id, &organization);
    let (settlement_job, _) = pda::settlement_job(program_id, &intent);
    let mut instruction = encode(SettlementInstruction::RequestRemoteSettlement {
        request_ref_hash,
        policy_ref_hash,
    });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(orchestrator, true),
        AccountMeta::new_readonly(orchestrator_role, false),
        AccountMeta::new(intent, false),
        AccountMeta::new(execution_receipt, false),
        AccountMeta::new(vault, false),
        AccountMeta::new(settlement_job, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, orchestrator_role, vault, settlement_job)
}

pub fn record_remote_receipt(
    program_id: &Pubkey,
    orchestrator: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
    settlement_job: Pubkey,
    remote_tx_hash: [u8; 32],
    adapter_receipt_hash: [u8; 32],
    completion_ref_hash: [u8; 32],
) -> (Instruction, Pubkey, Pubkey) {
    let (orchestrator_role, _) =
        pda::role_binding(program_id, &organization, &orchestrator, Role::SettlementOrchestrator);
    let (remote_receipt, _) = pda::remote_receipt(program_id, &settlement_job);
    let mut instruction = encode(SettlementInstruction::RecordRemoteReceipt {
        remote_tx_hash,
        adapter_receipt_hash,
        completion_ref_hash,
    });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(orchestrator, true),
        AccountMeta::new_readonly(orchestrator_role, false),
        AccountMeta::new_readonly(intent, false),
        AccountMeta::new(settlement_job, false),
        AccountMeta::new(remote_receipt, false),
        AccountMeta::new_readonly(system_program::id(), false),
    ];
    (instruction, orchestrator_role, remote_receipt)
}

pub fn finalize_rebalance(
    program_id: &Pubkey,
    orchestrator: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
    execution_receipt: Pubkey,
    settlement_job: Pubkey,
    remote_receipt: Pubkey,
) -> (Instruction, Pubkey, Pubkey) {
    let (orchestrator_role, _) =
        pda::role_binding(program_id, &organization, &orchestrator, Role::SettlementOrchestrator);
    let (vault, _) = pda::treasury_vault(program_id, &organization);
    let mut instruction = encode(SettlementInstruction::FinalizeRebalance);
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(orchestrator, true),
        AccountMeta::new_readonly(orchestrator_role, false),
        AccountMeta::new(intent, false),
        AccountMeta::new(execution_receipt, false),
        AccountMeta::new(settlement_job, false),
        AccountMeta::new(remote_receipt, false),
        AccountMeta::new(vault, false),
    ];
    (instruction, orchestrator_role, vault)
}

pub fn fail_rebalance(
    program_id: &Pubkey,
    orchestrator: Pubkey,
    organization: Pubkey,
    intent: Pubkey,
    execution_receipt: Pubkey,
    settlement_job: Pubkey,
    failure_code: u16,
    failure_ref_hash: [u8; 32],
) -> (Instruction, Pubkey, Pubkey) {
    let (orchestrator_role, _) =
        pda::role_binding(program_id, &organization, &orchestrator, Role::SettlementOrchestrator);
    let (vault, _) = pda::treasury_vault(program_id, &organization);
    let mut instruction = encode(SettlementInstruction::FailRebalance {
        failure_code,
        failure_ref_hash,
    });
    instruction.program_id = *program_id;
    instruction.accounts = vec![
        AccountMeta::new(orchestrator, true),
        AccountMeta::new_readonly(orchestrator_role, false),
        AccountMeta::new(intent, false),
        AccountMeta::new(execution_receipt, false),
        AccountMeta::new(settlement_job, false),
        AccountMeta::new(vault, false),
    ];
    (instruction, orchestrator_role, vault)
}
