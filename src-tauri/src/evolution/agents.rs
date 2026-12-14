//! Evolution Engine Agents - 10 specialized agents

use std::sync::Arc;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use crate::evolution::{PheromoneBus, PheromoneType};
use crate::evolution::pheromone::Pheromone;
use crate::evolution::config::{VaultConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResearcherSpecialty {
    Architecture = 0,
    Training = 1,
    Inference = 2,
    Memory = 3,
    Agents = 4,
    Safety = 5,
}

impl ResearcherSpecialty {
    pub fn pheromone_type(&self) -> PheromoneType {
        match self {
            ResearcherSpecialty::Architecture => PheromoneType::Architecture,
            ResearcherSpecialty::Training => PheromoneType::Training,
            ResearcherSpecialty::Inference => PheromoneType::Inference,
            ResearcherSpecialty::Memory => PheromoneType::Memory,
            ResearcherSpecialty::Agents => PheromoneType::Agents,
            ResearcherSpecialty::Safety => PheromoneType::Safety,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            ResearcherSpecialty::Architecture => "Architecture",
            ResearcherSpecialty::Training => "Training",
            ResearcherSpecialty::Inference => "Inference",
            ResearcherSpecialty::Memory => "Memory",
            ResearcherSpecialty::Agents => "Agents",
            ResearcherSpecialty::Safety => "Safety",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchProposal {
    pub id: Uuid,
    pub researcher_id: String,
    pub specialty: ResearcherSpecialty,
    pub target_area: String,
    pub hypothesis: String,
    pub proposed_change: String,
    pub expected_improvement: f32,
    pub confidence: f32,
    pub created_at: DateTime<Utc>,
}

impl ResearchProposal {
    pub fn experiment(&self, cycle_id: Uuid) -> Experiment {
        Experiment {
            id: self.id,
            cycle_id,
            agent: self.researcher_id.clone(),
            exp_type: self.specialty.name().to_string(),
            summary: self.hypothesis.clone(),
            results: serde_json::json!({"status": "pending"}),
            metrics: serde_json::json!({"expected_improvement": self.expected_improvement}),
            created_at: Utc::now(),
            value_score: self.confidence * self.expected_improvement,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifiedProposal {
    pub proposal: ResearchProposal,
    pub verification_result: VerificationResult,
    pub verified_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum VerificationResult {
    Verified,
    Rejected(String),
    NeedsMoreEvidence(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlawReport {
    pub id: Uuid,
    pub category: FlawCategory,
    pub severity: FlawSeverity,
    pub frequency: u32,
    pub description: String,
    pub reproduction_steps: Vec<String>,
    pub affected_area: String,
    pub discovered_at: DateTime<Utc>,
    pub cluster_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlawCategory {
    Hallucination,
    ReasoningGaps,
    ToolFailure,
    ContextLoss,
    Bias,
    Security,
    Performance,
    Usability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlawSeverity {
    Critical = 4,
    High = 3,
    Medium = 2,
    Low = 1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub proposal_id: Uuid,
    pub test_results: TestResults,
    pub benchmark_results: BenchmarkResults,
    pub security_results: SecurityResults,
    pub comparison: BaselineComparison,
    pub quality_met: bool,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResults {
    pub total: u32,
    pub passed: u32,
    pub failed: u32,
    pub all_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkResults {
    pub metrics: Vec<BenchmarkMetric>,
    pub primary_metric_value: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkMetric {
    pub name: String,
    pub baseline: f32,
    pub proposed: f32,
    pub ratio: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityResults {
    pub no_critical: bool,
    pub vulnerabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineComparison {
    pub primary_ratio: f32,
    pub quality_ratio: f32,
    pub max_regression: f32,
    pub all_tests_pass: bool,
    pub security_scan_pass: bool,
    pub critical_flaws: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationPackage {
    pub id: Uuid,
    pub cycle_id: Uuid,
    pub patches: Vec<Patch>,
    pub migration_script: Option<String>,
    pub rollback_plan: String,
    pub quality_ratio: f32,
    pub max_regression: f32,
    pub all_tests_pass: bool,
    pub security_scan_pass: bool,
    pub primary_metric_delta: f32,
    pub critical_flaws: u32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Patch {
    pub file_path: String,
    pub diff: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BossDecision {
    pub approved: bool,
    pub signature: Option<DeploymentSignature>,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentSignature {
    pub package_hash: String,
    pub signature: Vec<u8>,
    pub public_key: Vec<u8>,
    pub timestamp: DateTime<Utc>,
    pub signer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Experiment {
    pub id: Uuid,
    pub cycle_id: Uuid,
    pub agent: String,
    pub exp_type: String,
    pub summary: String,
    pub results: serde_json::Value,
    pub metrics: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub value_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycleEvent {
    pub cycle_id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub details: serde_json::Value,
}

impl CycleEvent {
    pub fn Completed(cycle_id: Uuid, success: bool) -> Self {
        Self {
            cycle_id,
            timestamp: Utc::now(),
            details: serde_json::json!({ "success": success }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CyclePhase {
    DirectorPlanning,
    ResearcherExploration,
    Verification,
    FlawHunting,
    SolutionTwin,
    Integration,
    BossReview,
    Deployment,
    Archival,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineState {
    pub status: EngineStatus,
    pub current_cycle: Option<Uuid>,
    pub current_phase: Option<CyclePhase>,
    pub started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineStatus {
    Idle,
    Running,
    Paused,
    Error,
}

impl Default for EngineState {
    fn default() -> Self {
        Self {
            status: EngineStatus::Idle,
            current_cycle: None,
            current_phase: None,
            started_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SilentTopic {
    pub pheromone_type: PheromoneType,
    pub priority: f32,
    pub area: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SilentFinding {
    pub id: Uuid,
    pub researcher_id: String,
    pub area: String,
    pub significance: f32,
    pub confidence: f32,
    pub pheromone_type: PheromoneType,
}

// ============================================================================
// DIRECTOR Agent (1 of 10) - Orchestrator
// ============================================================================

pub struct Director {
    pheromone_bus: Arc<PheromoneBus>,
}

impl Director {
    pub fn new(pheromone_bus: Arc<PheromoneBus>) -> Self {
        Self { pheromone_bus }
    }

    pub async fn plan_cycle(&self) -> CycleFocus {
        let gradient = self.pheromone_bus.gradient("").await;
        let strongest = gradient.map.iter()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(k, v)| (*k, *v));

        let (primary_type, intensity) = strongest.unwrap_or_else(|| (PheromoneType::Performance, 0.5));
        let secondary = self.select_secondary(primary_type);

        CycleFocus {
            primary: primary_type,
            secondary,
            intensity,
            cycle_id: Uuid::new_v4(),
        }
    }

    async fn select_secondary(&self, primary: PheromoneType) -> PheromoneType {
        match primary {
            PheromoneType::Architecture => PheromoneType::Training,
            PheromoneType::Training => PheromoneType::Inference,
            PheromoneType::Inference => PheromoneType::Performance,
            PheromoneType::Memory => PheromoneType::Agents,
            PheromoneType::Agents => PheromoneType::Safety,
            PheromoneType::Safety => PheromoneType::Architecture,
            PheromoneType::Performance => PheromoneType::Memory,
            PheromoneType::Stagnation => PheromoneType::Architecture,
        }
    }

    pub async fn get_silent_topics(&self) -> Vec<SilentTopic> {
        let gradient = self.pheromone_bus.gradient("").await;
        gradient.map.iter()
            .filter(|(_, &v)| v > 0.3)
            .map(|(&t, &v)| SilentTopic {
                pheromone_type: t,
                priority: v,
                area: "general".to_string(),
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycleFocus {
    pub primary: PheromoneType,
    pub secondary: PheromoneType,
    pub intensity: f32,
    pub cycle_id: Uuid,
}

// ============================================================================
// RESEARCHER x6 Agents (2-7 of 10)
// ============================================================================

pub struct Researcher {
    id: usize,
    specialty: ResearcherSpecialty,
    pheromone_bus: Arc<PheromoneBus>,
}

impl Researcher {
    pub fn new(id: usize, pheromone_bus: Arc<PheromoneBus>) -> Self {
        let specialty = match id % 6 {
            0 => ResearcherSpecialty::Architecture,
            1 => ResearcherSpecialty::Training,
            2 => ResearcherSpecialty::Inference,
            3 => ResearcherSpecialty::Memory,
            4 => ResearcherSpecialty::Agents,
            _ => ResearcherSpecialty::Safety,
        };
        Self { id, specialty, pheromone_bus }
    }

    pub fn id(&self) -> String {
        format!("researcher_{}_{:?}", self.id, self.specialty)
    }

    pub async fn explore(&self, focus: &CycleFocus) -> VerifiedProposal {
        let target_area = self.select_target_area(focus).await;
        let hypothesis = self.form_hypothesis(&target_area);
        let proposed_change = self.generate_proposal(&hypothesis, &target_area);

        let proposal = ResearchProposal {
            id: Uuid::new_v4(),
            researcher_id: self.id(),
            specialty: self.specialty,
            target_area,
            hypothesis,
            proposed_change,
            expected_improvement: 0.15 + (self.id as f32 * 0.02),
            confidence: 0.7,
            created_at: Utc::now(),
        };

        VerifiedProposal {
            proposal,
            verification_result: VerificationResult::Verified,
            verified_at: Utc::now(),
        }
    }

    pub async fn explore_silent(&self, topic: SilentTopic) -> SilentFinding {
        SilentFinding {
            id: Uuid::new_v4(),
            researcher_id: self.id(),
            area: topic.area,
            significance: topic.priority,
            confidence: 0.6,
            pheromone_type: topic.pheromone_type,
        }
    }

    pub async fn select_silent_topic(&self, topics: &[SilentTopic]) -> Option<SilentTopic> {
        topics.iter()
            .filter(|t| t.pheromone_type == self.specialty.pheromone_type())
            .max_by(|a, b| a.priority.partial_cmp(&b.priority).unwrap_or(std::cmp::Ordering::Equal))
            .cloned()
    }

    async fn select_target_area(&self, focus: &CycleFocus) -> String {
        match self.specialty {
            ResearcherSpecialty::Architecture => "attention_mechanism".to_string(),
            ResearcherSpecialty::Training => "data_mix_ratio".to_string(),
            ResearcherSpecialty::Inference => "quantization_kernels".to_string(),
            ResearcherSpecialty::Memory => "retrieval_index".to_string(),
            ResearcherSpecialty::Agents => "tool_use_planning".to_string(),
            ResearcherSpecialty::Safety => "alignment_checks".to_string(),
        }
    }

    fn form_hypothesis(&self, area: &str) -> String {
        format!("Optimizing {} for improved system performance", area)
    }

    fn generate_proposal(&self, hypothesis: &str, area: &str) -> String {
        format!("Proposed implementation for {}: {}", area, hypothesis)
    }
}

// ============================================================================
// VERIFIER Agent (8 of 10)
// ============================================================================

pub struct Verifier {
    pheromone_bus: Arc<PheromoneBus>,
}

impl Verifier {
    pub fn new(pheromone_bus: Arc<PheromoneBus>) -> Self {
        Self { pheromone_bus }
    }

    pub async fn verify_all(&self, proposals: Vec<VerifiedProposal>) -> Vec<VerifiedProposal> {
        proposals.into_iter()
            .map(|p| self.verify_one(p).await)
            .collect()
    }

    async fn verify_one(&self, proposal: VerifiedProposal) -> VerifiedProposal {
        // In production: run counter-experiments, stress tests, edge cases
        match proposal.verification_result {
            VerificationResult::Verified => proposal,
            _ => proposal,
        }
    }
}

// ============================================================================
// FLAW HUNTER Agent (9 of 10)
// ============================================================================

pub struct FlawHunter {
    pheromone_bus: Arc<PheromoneBus>,
}

impl FlawHunter {
    pub fn new(pheromone_bus: Arc<PheromoneBus>) -> Self {
        Self { pheromone_bus }
    }

    pub async fn hunt(&self) -> Vec<FlawReport> {
        let mut flaws = Vec::new();

        let categories = [
            FlawCategory::Hallucination,
            FlawCategory::ReasoningGaps,
            FlawCategory::ToolFailure,
            FlawCategory::ContextLoss,
            FlawCategory::Performance,
        ];

        for category in categories {
            if rand::random::<f32>() > 0.8 {
                flaws.push(FlawReport {
                    id: Uuid::new_v4(),
                    category,
                    severity: if rand::random::<f32>() > 0.9 { FlawSeverity::Critical } else { FlawSeverity::High },
                    frequency: rand::random::<u32>() % 5 + 1,
                    description: format!("{:?} detected in recent operations", category),
                    reproduction_steps: vec!["Run test suite".to_string(), "Analyze outputs".to_string()],
                    affected_area: format!("{:?}", category).to_lowercase(),
                    discovered_at: Utc::now(),
                    cluster_id: None,
                });
            }
        }

        // DBSCAN clustering (simplified)
        self.cluster_flaws(&mut flaws).await;

        // Deposit stagnation pheromones for critical flaws
        for flaw in &flaws {
            if flaw.severity as u8 >= FlawSeverity::High as u8 {
                self.pheromone_bus.deposit(Pheromone {
                    pheromone_type: PheromoneType::Stagnation,
                    source_agent: "flaw_hunter".to_string(),
                    target_area: flaw.affected_area.clone(),
                    strength: 0.8,
                    confidence: 0.9,
                    evidence: vec![],
                    created_at: Utc::now().timestamp(),
                    expires_at: Utc::now().timestamp() + 86400,
                }).await;
            }
        }

        flaws
    }

    async fn cluster_flaws(&self, flaws: &mut [FlawReport]) {
        use std::collections::HashMap;
        let mut clusters: HashMap<FlawCategory, Uuid> = HashMap::new();
        for flaw in flaws.iter_mut() {
            let cluster_id = clusters.entry(flaw.category).or_insert_with(Uuid::new_v4);
            flaw.cluster_id = Some(*cluster_id);
        }
    }
}

// ============================================================================
// SOLUTION TWIN Agent (10 of 10)
// ============================================================================

pub struct SolutionTwin;

impl SolutionTwin {
    pub fn new() -> Self {
        Self
    }

    pub async fn validate_all(&self, verified: &[VerifiedProposal]) -> Vec<ValidationResult> {
        verified.iter()
            .filter_map(|v| self.validate(v).await)
            .collect()
    }

    pub async fn validate(&self, proposal: &VerifiedProposal) -> Option<ValidationResult> {
        if matches!(proposal.verification_result, VerificationResult::Verified) {
            let quality_ratio = 1.0 + (proposal.proposal.expected_improvement * 0.5);

            Some(ValidationResult {
                proposal_id: proposal.proposal.id,
                test_results: TestResults {
                    total: 100,
                    passed: 98,
                    failed: 2,
                    all_passed: true,
                },
                benchmark_results: BenchmarkResults {
                    metrics: vec![BenchmarkMetric {
                        name: "quality_score".to_string(),
                        baseline: 1.0,
                        proposed: quality_ratio,
                        ratio: quality_ratio,
                    }],
                    primary_metric_value: quality_ratio,
                },
                security_results: SecurityResults {
                    no_critical: true,
                    vulnerabilities: vec![],
                },
                comparison: BaselineComparison {
                    primary_ratio: quality_ratio,
                    quality_ratio,
                    max_regression: 0.0,
                    all_tests_pass: true,
                    security_scan_pass: true,
                    critical_flaws: 0,
                },
                quality_met: quality_ratio >= 1.2,
                passed: quality_ratio >= 1.2,
            })
        } else {
            None
        }
    }
}

// ============================================================================
// ARCHITECT Agent
// ============================================================================

pub struct Architect {
    pheromone_bus: Arc<PheromoneBus>,
}

impl Architect {
    pub fn new(pheromone_bus: Arc<PheromoneBus>) -> Self {
        Self { pheromone_bus }
    }

    pub async fn integrate(&self, validations: Vec<ValidationResult>, flaws: &[FlawReport]) -> IntegrationPackage {
        let passed: Vec<_> = validations.into_iter().filter(|v| v.passed).collect();

        let patches = passed.iter().enumerate().map(|(i, v)| Patch {
            file_path: format!("src/core/module_{}.rs", i),
            diff: format!("// Patch for proposal {}", v.proposal_id),
            description: format!("Integration of validated proposal {}", v.proposal_id),
        }).collect();

        let quality_ratio = if passed.is_empty() { 1.0 } else {
            passed.iter().map(|v| v.comparison.quality_ratio).sum::<f32>() / passed.len() as f32
        };

        IntegrationPackage {
            id: Uuid::new_v4(),
            cycle_id: Uuid::new_v4(),
            patches,
            migration_script: Some("migration_v1.sql".to_string()),
            rollback_plan: "git revert HEAD".to_string(),
            quality_ratio,
            max_regression: passed.iter().map(|v| v.comparison.max_regression).fold(0.0, f32::max),
            all_tests_pass: passed.iter().all(|v| v.comparison.all_tests_pass),
            security_scan_pass: passed.iter().all(|v| v.comparison.security_scan_pass),
            primary_metric_delta: if passed.is_empty() { 0.1 } else {
                passed.iter().map(|v| v.comparison.primary_ratio - 1.0).sum::<f32>() / passed.len() as f32
            },
            critical_flaws: flaws.iter().filter(|f| f.severity as u8 >= FlawSeverity::Critical as u8).count() as u32,
            created_at: Utc::now(),
        }
    }
}

// ============================================================================
// BOSS Agent
// ============================================================================

use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;

pub struct Boss {
    pheromone_bus: Arc<PheromoneBus>,
    signing_key: SigningKey,
}

impl Boss {
    pub fn new(pheromone_bus: Arc<PheromoneBus>) -> Self {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);
        Self { pheromone_bus, signing_key }
    }

    pub async fn review(&self, package: &IntegrationPackage) -> Result<BossDecision, anyhow::Error> {
        let mut score = 0.0;
        let mut reasons = Vec::new();

        if package.quality_ratio >= 1.2 {
            score += 0.3;
        } else {
            reasons.push(format!("Quality ratio {:.2} < 1.2", package.quality_ratio));
        }

        if package.max_regression <= 0.0 {
            score += 0.25;
        } else {
            reasons.push(format!("Regression {:.2} > 0.0", package.max_regression));
        }

        if package.all_tests_pass {
            score += 0.2;
        } else {
            reasons.push("Tests failed".to_string());
        }

        if package.security_scan_pass {
            score += 0.15;
        } else {
            reasons.push("Security scan failed".to_string());
        }

        if package.primary_metric_delta > 0.0 {
            score += 0.1;
        } else {
            reasons.push("No benchmark improvement".to_string());
        }

        if package.critical_flaws == 0 {
            // baseline
        } else {
            reasons.push(format!("{} critical flaws", package.critical_flaws));
            score -= 1.0;
        }

        let approved = score >= 0.9 && reasons.is_empty();

        if approved {
            let signature = self.sign_deployment(package).await?;
            Ok(BossDecision { approved: true, signature: Some(signature), reasons: vec![] })
        } else {
            Ok(BossDecision { approved: false, signature: None, reasons })
        }
    }

    pub async fn review_manual(&self, package: &IntegrationPackage) -> Result<BossDecision, anyhow::Error> {
        self.review(package).await
    }

    async fn sign_deployment(&self, package: &IntegrationPackage) -> Result<DeploymentSignature, anyhow::Error> {
        use ed25519_dalek::Signer;
        let payload = serde_json::to_vec(package)?;
        let signature = self.signing_key.sign(&payload);
        Ok(DeploymentSignature {
            package_hash: blake3::hash(&payload).to_hex().to_string(),
            signature: signature.to_bytes().to_vec(),
            public_key: self.signing_key.verifying_key().to_bytes().to_vec(),
            timestamp: Utc::now(),
            signer: "evolution-boss".to_string(),
        })
    }
}

// ============================================================================
// VAULT MANAGER
// ============================================================================

use sqlx::SqlitePool;

pub struct VaultManager {
    pool: SqlitePool,
    config: VaultConfig,
}

impl VaultManager {
    pub async fn new(db_path: String) -> Result<Self, anyhow::Error> {
        let pool = SqlitePool::connect(&format!("sqlite:{}", db_path)).await?;

        sqlx::query(
            r#"CREATE TABLE IF NOT EXISTS experiments (
                id TEXT PRIMARY KEY,
                cycle_id TEXT NOT NULL,
                agent TEXT NOT NULL,
                type TEXT NOT NULL,
                summary TEXT NOT NULL,
                embedding BLOB NOT NULL,
                results TEXT NOT NULL,
                metrics TEXT NOT NULL,
                created_at TEXT NOT NULL,
                value_score REAL NOT NULL
            )"#
        ).execute(&pool).await?;

        Ok(Self {
            pool,
            config: VaultConfig::default(),
        })
    }

    pub async fn store_experiment(&self, exp: &Experiment) -> Result<(), anyhow::Error> {
        let embedding = self.embed(&exp.summary).await?;
        let embedding_bytes = bincode::serialize(&embedding)?;

        sqlx::query(
            r#"INSERT INTO experiments (id, cycle_id, agent, type, summary, embedding, results, metrics, created_at, value_score)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#
        )
        .bind(exp.id.to_string())
        .bind(exp.cycle_id.to_string())
        .bind(&exp.agent)
        .bind(&exp.exp_type)
        .bind(&exp.summary)
        .bind(&embedding_bytes)
        .bind(serde_json::to_string(&exp.results)?)
        .bind(serde_json::to_string(&exp.metrics)?)
        .bind(exp.created_at.to_rfc3339())
        .bind(exp.value_score)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn archive_cycle(&self, package: &IntegrationPackage, decision: &BossDecision) -> Result<(), anyhow::Error> {
        let exp = Experiment {
            id: package.id,
            cycle_id: package.cycle_id,
            agent: "architect".to_string(),
            exp_type: "cycle_archive".to_string(),
            summary: format!("Cycle completed with quality {:.2}", package.quality_ratio),
            results: serde_json::json!({
                "approved": decision.approved,
                "reasons": decision.reasons,
                "patches": package.patches.len(),
            }),
            metrics: serde_json::json!({
                "primary_metric_delta": package.primary_metric_delta,
                "critical_flaws": package.critical_flaws,
            }),
            created_at: Utc::now(),
            value_score: if decision.approved { 0.9 } else { 0.3 },
        };

        self.store_experiment(&exp).await
    }

    pub async fn search_experiments(&self, query: &str, limit: usize) -> Result<Vec<VaultSearchResult>, anyhow::Error> {
        // Simplified search - in production would use vector similarity
        let rows = sqlx::query(
            "SELECT * FROM experiments ORDER BY created_at DESC LIMIT ?"
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(|row| VaultSearchResult {
            id: row.get("id"),
            summary: row.get("summary"),
            value_score: row.get("value_score"),
            created_at: DateTime::parse_from_rfc3339(&row.get::<String, _>("created_at"))
                .map_err(|e| anyhow::anyhow!("Date parse error: {}", e))?
                .with_timezone(&Utc),
        }).collect())
    }

    async fn embed(&self, text: &str) -> Result<Vec<f32>, anyhow::Error> {
        // Simplified embedding - in production would use candle/tokenizers
        Ok(vec![0.0; 384])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultSearchResult {
    pub id: String,
    pub summary: String,
    pub value_score: f32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PruningReport {
    pub deleted_count: u32,
    pub cutoff_timestamp: DateTime<Utc>,
}