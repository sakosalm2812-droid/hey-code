//! Evolution Engine - 24-hour cycle and agent orchestration

use std::sync::Arc;
use tokio::sync::RwLock;
use tokio_cron_scheduler::{Job, JobScheduler};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use crate::evolution::{PheromoneBus, EvolutionConfig};
use crate::evolution::agents::*;
use crate::evolution::vault::VaultManager;

pub struct EvolutionEngine {
    scheduler: JobScheduler,
    director: Director,
    researchers: Vec<Researcher>,
    verifier: Verifier,
    flaw_hunter: FlawHunter,
    solution_twin: SolutionTwin,
    architect: Architect,
    boss: Boss,
    vault: VaultManager,
    pheromone_bus: Arc<PheromoneBus>,
    state: Arc<RwLock<EngineState>>,
    config: EvolutionConfig,
}

impl EvolutionEngine {
    pub async fn new(config: EvolutionConfig) -> Result<Self, anyhow::Error> {
        let pheromone_bus = Arc::new(PheromoneBus::new());

        let director = Director::new(pheromone_bus.clone());
        let researchers = (0..6).map(|i| Researcher::new(i, pheromone_bus.clone())).collect();
        let verifier = Verifier::new(pheromone_bus.clone());
        let flaw_hunter = FlawHunter::new(pheromone_bus.clone());
        let solution_twin = SolutionTwin::new();
        let architect = Architect::new(pheromone_bus.clone());
        let boss = Boss::new(pheromone_bus.clone());

        let vault = VaultManager::new(config.vault.database_path.clone()).await?;

        let scheduler = JobScheduler::new().await?;

        let engine = Self {
            scheduler,
            director,
            researchers,
            verifier,
            flaw_hunter,
            solution_twin,
            architect,
            boss,
            vault,
            pheromone_bus,
            state: Arc::new(RwLock::new(EngineState::default())),
            config,
        };

        engine.schedule_jobs().await?;

        Ok(engine)
    }

    async fn schedule_jobs(&self) -> Result<(), anyhow::Error> {
        // Main cycle daily at midnight
        let engine = self.clone_for_scheduler();
        let job = Job::new_async("0 0 0 * * *", move |_uuid, _l| {
            let e = engine.clone();
            Box::pin(async move { e.run_24h_cycle().await })
        })?;
        self.scheduler.add(job).await?;

        // Silent research every 4 hours
        let engine = self.clone_for_scheduler();
        let job = Job::new_async("0 0 */4 * * *", move |_uuid, _l| {
            let e = engine.clone();
            Box::pin(async move { e.run_silent_research().await })
        })?;
        self.scheduler.add(job).await?;

        // Evaporation hourly
        let bus = self.pheromone_bus.clone();
        let job = Job::new_async("0 0 * * * *", move |_uuid, _l| {
            let b = bus.clone();
            Box::pin(async move { b.evaporate().await })
        })?;
        self.scheduler.add(job).await?;

        self.scheduler.start().await?;
        Ok(())
    }

    fn clone_for_scheduler(&self) -> Self {
        // In production, this would use Arc<EvolutionEngine> for shared ownership
        let scheduler = JobScheduler::new().await.unwrap_or_else(|_| JobScheduler::new().await.unwrap());
        Self {
            scheduler,
            director: self.director.clone(),
            researchers: self.researchers.clone(),
            verifier: self.verifier.clone(),
            flaw_hunter: self.flaw_hunter.clone(),
            solution_twin: self.solution_twin.clone(),
            architect: self.architect.clone(),
            boss: self.boss.clone(),
            vault: self.vault.clone(),
            pheromone_bus: self.pheromone_bus.clone(),
            state: self.state.clone(),
            config: self.config.clone(),
        }
    }

    pub async fn run_24h_cycle(&self) {
        let cycle_id = Uuid::new_v4();

        // Phase 1: Director sets focus
        {
            let mut state = self.state.write().await;
            state.status = EngineStatus::Running;
            state.current_cycle = Some(cycle_id);
            state.current_phase = Some(CyclePhase::DirectorPlanning);
            state.started_at = Some(Utc::now());
        }
        let focus = self.director.plan_cycle().await;

        // Phase 2: Researchers explore in parallel
        {
            let mut state = self.state.write().await;
            state.current_phase = Some(CyclePhase::ResearcherExploration);
        }
        let proposals = self.run_researchers_parallel(&focus, &cycle_id).await;

        // Phase 3: Verifier adversarially tests
        {
            let mut state = self.state.write().await;
            state.current_phase = Some(CyclePhase::Verification);
        }
        let verified = self.verifier.verify_all(proposals).await;

        // Phase 4: Flaw Hunter mines for issues
        {
            let mut state = self.state.write().await;
            state.current_phase = Some(CyclePhase::FlawHunting);
        }
        let flaws = self.flaw_hunter.hunt().await;

        // Phase 5: Solution Twin validates
        {
            let mut state = self.state.write().await;
            state.current_phase = Some(CyclePhase::SolutionTwin);
        }
        let validations = self.solution_twin.validate_all(&verified).await;

        // Phase 6: Architect integrates
        {
            let mut state = self.state.write().await;
            state.current_phase = Some(CyclePhase::Integration);
        }
        let package = self.architect.integrate(validations, &flaws).await;

        // Phase 7: Boss approves
        {
            let mut state = self.state.write().await;
            state.current_phase = Some(CyclePhase::BossReview);
        }
        let approval = self.boss.review(&package).await.unwrap_or_else(|e| {
            BossDecision {
                approved: false,
                signature: None,
                reasons: vec![format!("Boss review error: {}", e)]
            }
        });

        // Phase 8: Deploy if approved
        if approval.approved {
            {
                let mut state = self.state.write().await;
                state.current_phase = Some(CyclePhase::Deployment);
            }
            if let Some(sig) = approval.signature {
                self.deploy_package(&package, &sig).await;
            }
        }

        // Phase 9: Archive and learn
        {
            let mut state = self.state.write().await;
            state.current_phase = Some(CyclePhase::Archival);
        }
        let _ = self.vault.archive_cycle(&package, &approval).await;

        *self.state.write().await = EngineState::default();
        self.emit_cycle_event(CycleEvent::Completed { cycle_id, success: approval.approved });
    }

    pub async fn run_silent_research(&self) {
        let topics = self.director.get_silent_topics().await;

        for researcher in &self.researchers {
            if let Some(topic) = researcher.select_silent_topic(&topics).await {
                let finding = researcher.explore_silent(topic).await;
                if finding.significance > 0.7 {
                    self.pheromone_bus.deposit(Pheromone {
                        pheromone_type: finding.pheromone_type,
                        source_agent: finding.researcher_id,
                        target_area: finding.area,
                        strength: finding.significance,
                        confidence: 0.8,
                        evidence: vec![],
                        created_at: Utc::now().timestamp(),
                        expires_at: Utc::now().timestamp() + 86400,
                    }).await;
                }
            }
        }
    }

    async fn run_researchers_parallel(&self, focus: &CycleFocus, cycle_id: &Uuid) -> Vec<VerifiedProposal> {
        let mut all_proposals: Vec<VerifiedProposal> = Vec::new();

        for researcher in &self.researchers {
            let proposal = researcher.explore(focus).await;
            // Store experiment in vault
            let _ = self.vault.store_experiment(&proposal.proposal.experiment(cycle_id.clone())).await;
            all_proposals.push(proposal);
        }

        all_proposals
    }

    async fn deploy_package(&self, _package: &IntegrationPackage, _sig: &DeploymentSignature) {
        // Deployment logic: git commit, PR generation, tagging
        println!("Deploying evolution package...");
    }

    fn emit_cycle_event(&self, _event: CycleEvent) {
        // Event emission for downstream systems
    }
}

// Manual Clone implementations needed for types that don't derive Clone
impl Clone for Director {
    fn clone(&self) -> Self { Self { pheromone_bus: self.pheromone_bus.clone() } }
}
impl Clone for Researcher {
    fn clone(&self) -> Self { Self { id: self.id, specialty: self.specialty, pheromone_bus: self.pheromone_bus.clone() } }
}
impl Clone for Verifier {
    fn clone(&self) -> Self { Self { pheromone_bus: self.pheromone_bus.clone() } }
}
impl Clone for FlawHunter {
    fn clone(&self) -> Self { Self { pheromone_bus: self.pheromone_bus.clone() } }
}
impl Clone for SolutionTwin {
    fn clone(&self) -> Self { Self }
}
impl Clone for Architect {
    fn clone(&self) -> Self { Self { pheromone_bus: self.pheromone_bus.clone() } }
}
impl Clone for Boss {
    fn clone(&self) -> Self { Self { pheromone_bus: self.pheromone_bus.clone(), signing_key: self.signing_key.clone() } }
}
impl Clone for VaultManager {
    fn clone(&self) -> Self { Self { pool: self.pool.clone(), config: self.config.clone() } }
}

// Add Clone for EngineState
impl Clone for EngineState {
    fn clone(&self) -> Self { Self { status: self.status, current_cycle: self.current_cycle, current_phase: self.current_phase, started_at: self.started_at } }
}

// For CyclePhase and EngineStatus
impl Clone for CyclePhase {
    fn clone(&self) -> Self { *self }
}
impl Clone for EngineStatus {
    fn clone(&self) -> Self { *self }
}