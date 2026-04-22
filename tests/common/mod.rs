#![allow(dead_code, deprecated)]

use borsh::BorshDeserialize;
use obsidiancontract::{
    organization::{
        instruction as org_ix,
        state::{ApprovalRecord, DealerAllowlist, Organization, PolicySet, Role, RoleBinding},
    },
    rfq::{instruction as rfq_ix, state::{ExecutionReceipt, QuoteCommitment, RebalanceIntent}},
    settlement::{instruction as settle_ix, state::{RemoteSettlementReceipt, SettlementJob, TreasuryVault}},
};
use solana_program::pubkey::Pubkey;
use solana_program_test::{processor, BanksClientError, ProgramTest, ProgramTestContext};
use solana_sdk::{
    clock::Clock,
    instruction::Instruction,
    signature::{Keypair, Signer},
    system_instruction,
    transaction::Transaction,
};

pub struct TestBench {
    pub program_id: Pubkey,
    pub context: ProgramTestContext,
}

impl TestBench {
    pub async fn start() -> Self {
        let program_id = Pubkey::new_unique();
        let program_test = ProgramTest::new(
            "obsidiancontract",
            program_id,
            processor!(obsidiancontract::process_instruction),
        );
        let context = program_test.start_with_context().await;
        Self {
            program_id,
            context,
        }
    }

    pub fn payer_pubkey(&self) -> Pubkey {
        self.context.payer.pubkey()
    }

    pub async fn clock(&mut self) -> Clock {
        self.context
            .banks_client
            .get_sysvar()
            .await
            .expect("clock sysvar")
    }

    pub async fn root_slot(&mut self) -> u64 {
        self.context
            .banks_client
            .get_root_slot()
            .await
            .expect("root slot")
    }

    pub fn warp_to_slot(&mut self, slot: u64) {
        self.context.warp_to_slot(slot).expect("warp to slot");
    }

    pub async fn send(&mut self, instructions: Vec<Instruction>, extra_signers: &[&Keypair]) {
        self.context.last_blockhash = self
            .context
            .banks_client
            .get_latest_blockhash()
            .await
            .expect("latest blockhash");
        let mut signers = vec![&self.context.payer];
        signers.extend_from_slice(extra_signers);
        let mut tx =
            Transaction::new_with_payer(&instructions, Some(&self.context.payer.pubkey()));
        tx.sign(&signers, self.context.last_blockhash);
        self.context
            .banks_client
            .process_transaction(tx)
            .await
            .expect("transaction should succeed");
    }

    pub async fn send_expect_err(
        &mut self,
        instructions: Vec<Instruction>,
        extra_signers: &[&Keypair],
    ) -> BanksClientError {
        self.context.last_blockhash = self
            .context
            .banks_client
            .get_latest_blockhash()
            .await
            .expect("latest blockhash");
        let mut signers = vec![&self.context.payer];
        signers.extend_from_slice(extra_signers);
        let mut tx =
            Transaction::new_with_payer(&instructions, Some(&self.context.payer.pubkey()));
        tx.sign(&signers, self.context.last_blockhash);
        self.context
            .banks_client
            .process_transaction(tx)
            .await
            .expect_err("transaction should fail")
    }

    pub async fn get<T: BorshDeserialize>(&mut self, address: Pubkey) -> T {
        let account = self
            .context
            .banks_client
            .get_account(address)
            .await
            .expect("fetch account")
            .expect("account must exist");
        let mut slice: &[u8] = &account.data;
        T::deserialize(&mut slice).expect("deserialize account")
    }
}

pub struct Workspace {
    pub organization: Pubkey,
    pub operator: Keypair,
    pub approver: Keypair,
    pub dealer_a: Keypair,
    pub dealer_b: Keypair,
    pub outsider_dealer: Keypair,
    pub orchestrator: Keypair,
    pub operator_role: Pubkey,
    pub approver_role: Pubkey,
    pub dealer_a_role: Pubkey,
    pub dealer_b_role: Pubkey,
    pub outsider_dealer_role: Pubkey,
    pub orchestrator_role: Pubkey,
    pub policy: Pubkey,
    pub allowlist: Pubkey,
    pub vault: Pubkey,
}

impl Workspace {
    pub async fn bootstrap(bench: &mut TestBench, max_rebalance_amount: u64, approval_threshold: u64) -> Self {
        let operator = Keypair::new();
        let approver = Keypair::new();
        let dealer_a = Keypair::new();
        let dealer_b = Keypair::new();
        let outsider_dealer = Keypair::new();
        let orchestrator = Keypair::new();

        let (create_org_ix, organization) =
            org_ix::create_organization(&bench.program_id, bench.payer_pubkey(), "Obsidian Treasury");
        bench.send(vec![create_org_ix], &[]).await;

        bench
            .send(
                vec![
                    system_instruction::transfer(&bench.payer_pubkey(), &operator.pubkey(), 20_000_000),
                    system_instruction::transfer(&bench.payer_pubkey(), &approver.pubkey(), 20_000_000),
                    system_instruction::transfer(&bench.payer_pubkey(), &dealer_a.pubkey(), 20_000_000),
                    system_instruction::transfer(&bench.payer_pubkey(), &dealer_b.pubkey(), 20_000_000),
                    system_instruction::transfer(
                        &bench.payer_pubkey(),
                        &outsider_dealer.pubkey(),
                        20_000_000,
                    ),
                    system_instruction::transfer(
                        &bench.payer_pubkey(),
                        &orchestrator.pubkey(),
                        20_000_000,
                    ),
                ],
                &[],
            )
            .await;

        let (grant_operator_ix, operator_role) = org_ix::grant_role(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            operator.pubkey(),
            Role::Operator,
        );
        let (grant_approver_ix, approver_role) = org_ix::grant_role(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            approver.pubkey(),
            Role::Approver,
        );
        let (grant_dealer_a_ix, dealer_a_role) = org_ix::grant_role(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            dealer_a.pubkey(),
            Role::Dealer,
        );
        let (grant_dealer_b_ix, dealer_b_role) = org_ix::grant_role(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            dealer_b.pubkey(),
            Role::Dealer,
        );
        let (grant_outsider_ix, outsider_dealer_role) = org_ix::grant_role(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            outsider_dealer.pubkey(),
            Role::Dealer,
        );
        let (grant_orchestrator_ix, orchestrator_role) = org_ix::grant_role(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            orchestrator.pubkey(),
            Role::SettlementOrchestrator,
        );
        bench.send(
            vec![
                grant_operator_ix,
                grant_approver_ix,
                grant_dealer_a_ix,
                grant_dealer_b_ix,
                grant_outsider_ix,
                grant_orchestrator_ix,
            ],
            &[],
        )
        .await;

        let policy_hash = [7u8; 32];
        let (set_policy_ix, policy) = org_ix::set_policy_limits(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            max_rebalance_amount,
            approval_threshold,
            4,
            policy_hash,
        );
        let (set_allowlist_ix, allowlist) = org_ix::set_dealer_allowlist(
            &bench.program_id,
            bench.payer_pubkey(),
            organization,
            vec![dealer_a.pubkey(), dealer_b.pubkey()],
        );
        let (init_vault_ix, vault) =
            settle_ix::initialize_treasury_vault(&bench.program_id, bench.payer_pubkey(), organization, 2_000_000);
        bench.send(vec![set_policy_ix, set_allowlist_ix, init_vault_ix], &[])
            .await;

        Self {
            organization,
            operator,
            approver,
            dealer_a,
            dealer_b,
            outsider_dealer,
            orchestrator,
            operator_role,
            approver_role,
            dealer_a_role,
            dealer_b_role,
            outsider_dealer_role,
            orchestrator_role,
            policy,
            allowlist,
            vault,
        }
    }

    pub async fn create_intent(
        &self,
        bench: &mut TestBench,
        rebalance_id: u64,
        rebalance_amount: u64,
        expiry_ts: i64,
    ) -> Pubkey {
        let (ix, _, _, _, intent) = rfq_ix::create_rebalance_intent(
            &bench.program_id,
            self.operator.pubkey(),
            self.organization,
            rebalance_id,
            "ethereum",
            "USDC",
            "SOL-USDC",
            rebalance_amount,
            expiry_ts,
            vec![self.dealer_a.pubkey(), self.dealer_b.pubkey()],
            [1u8; 32],
            [2u8; 32],
            [3u8; 32],
        );
        bench.send(vec![ix], &[&self.operator]).await;
        intent
    }

    pub async fn approve_intent(&self, bench: &mut TestBench, intent: Pubkey) -> Pubkey {
        let (ix, _, approval_record) =
            org_ix::approve_rebalance(&bench.program_id, self.approver.pubkey(), self.organization, intent);
        bench.send(vec![ix], &[&self.approver]).await;
        approval_record
    }

    pub async fn submit_quote(
        &self,
        bench: &mut TestBench,
        dealer: &Keypair,
        intent: Pubkey,
        seed: u8,
    ) -> Pubkey {
        let (ix, _, quote) = rfq_ix::submit_quote_commitment(
            &bench.program_id,
            dealer.pubkey(),
            self.organization,
            intent,
            [seed; 32],
            [seed.wrapping_add(1); 32],
        );
        bench.send(vec![ix], &[dealer]).await;
        quote
    }

    pub async fn accept_quote(&self, bench: &mut TestBench, intent: Pubkey, quote: Pubkey) -> Pubkey {
        let (ix, _, receipt) = rfq_ix::accept_quote(
            &bench.program_id,
            self.operator.pubkey(),
            self.organization,
            intent,
            quote,
            [9u8; 32],
            [10u8; 32],
        );
        bench.send(vec![ix], &[&self.operator]).await;
        receipt
    }

    pub async fn request_settlement(
        &self,
        bench: &mut TestBench,
        intent: Pubkey,
        execution_receipt: Pubkey,
    ) -> Pubkey {
        let (reserve_ix, _, _) = settle_ix::reserve_for_rebalance(
            &bench.program_id,
            self.orchestrator.pubkey(),
            self.organization,
            intent,
            execution_receipt,
        );
        bench.send(vec![reserve_ix], &[&self.orchestrator]).await;

        let (request_ix, _, _, settlement_job) = settle_ix::request_remote_settlement(
            &bench.program_id,
            self.orchestrator.pubkey(),
            self.organization,
            intent,
            execution_receipt,
            [21u8; 32],
            [22u8; 32],
        );
        bench.send(vec![request_ix], &[&self.orchestrator]).await;
        settlement_job
    }

    pub async fn record_remote_receipt(
        &self,
        bench: &mut TestBench,
        intent: Pubkey,
        settlement_job: Pubkey,
    ) -> Pubkey {
        let (ix, _, remote_receipt) = settle_ix::record_remote_receipt(
            &bench.program_id,
            self.orchestrator.pubkey(),
            self.organization,
            intent,
            settlement_job,
            [31u8; 32],
            [32u8; 32],
            [33u8; 32],
        );
        bench.send(vec![ix], &[&self.orchestrator]).await;
        remote_receipt
    }
}

pub async fn get_organization(bench: &mut TestBench, address: Pubkey) -> Organization {
    bench.get(address).await
}

pub async fn get_role_binding(bench: &mut TestBench, address: Pubkey) -> RoleBinding {
    bench.get(address).await
}

pub async fn get_policy(bench: &mut TestBench, address: Pubkey) -> PolicySet {
    bench.get(address).await
}

pub async fn get_allowlist(bench: &mut TestBench, address: Pubkey) -> DealerAllowlist {
    bench.get(address).await
}

pub async fn get_approval(bench: &mut TestBench, address: Pubkey) -> ApprovalRecord {
    bench.get(address).await
}

pub async fn get_intent(bench: &mut TestBench, address: Pubkey) -> RebalanceIntent {
    bench.get(address).await
}

pub async fn get_quote(bench: &mut TestBench, address: Pubkey) -> QuoteCommitment {
    bench.get(address).await
}

pub async fn get_execution_receipt(bench: &mut TestBench, address: Pubkey) -> ExecutionReceipt {
    bench.get(address).await
}

pub async fn get_vault(bench: &mut TestBench, address: Pubkey) -> TreasuryVault {
    bench.get(address).await
}

pub async fn get_settlement_job(bench: &mut TestBench, address: Pubkey) -> SettlementJob {
    bench.get(address).await
}

pub async fn get_remote_receipt(bench: &mut TestBench, address: Pubkey) -> RemoteSettlementReceipt {
    bench.get(address).await
}
