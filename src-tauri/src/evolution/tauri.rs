//! Tauri Commands for Evolution Engine

use tauri::State;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::evolution::{
    EvolutionEngine, EvolutionConfig, EvolutionState, IntegrationPackage, BossDecision,
    PheromoneBus, Pheromone, PheromoneType, EngineState, CyclePhase, EngineStatus,
    VaultSearchResult,
};
use std::sync::Arc;
use tokio::sync::RwLock;

// State type for evolution engine
pub struct EvolutionState {
    pub engine: Arc<RwLock<EvolutionEngine>>,
}

impl EvolutionState {
    pub fn new(engine: EvolutionEngine) -> Self {
        Self {
            engine: Arc::new(RwLock::new(engine))
        }
    }
}

#[tauri::command]
pub async fn evolution_get_stats(state: State<'_, EvolutionState>) -> Result<EvolutionStats, String> {
    let engine = state.engine.read().await;
    Ok(EvolutionStats {
        cycles_completed: 0,
        total_experiments: 0,
        avg_quality_ratio: 0.0,
        current_status: format!("{:?}", engine.state.read().await.status),
    })
}

#[tauri::command]
pub async fn evolution_trigger_cycle(state: State<'_, EvolutionState>) -> Result<CycleResponse, String> {
    let engine = state.engine.read().await;
    engine.run_24h_cycle().await;
    Ok(CycleResponse {
        started: true,
        cycle_id: Uuid::new_v4().to_string(),
        message: "24-hour cycle started".to_string(),
    })
}

#[tauri::command]
pub async fn evolution_get_cycle_history(
    _state: State<'_, EvolutionState>,
    _limit: usize,
) -> Result<Vec<CycleHistoryEntry>, String> {
    Ok(vec![])
}

#[tauri::command]
pub async fn evolution_get_current_cycle(
    state: State<'_, EvolutionState>,
) -> Result<CurrentCycleInfo, String> {
    let engine = state.engine.read().await;
    let state_guard = engine.state.read().await;
    Ok(CurrentCycleInfo {
        cycle_id: state_guard.current_cycle.map(|c| c.to_string()),
        phase: state_guard.current_phase.map(|p| format!("{:?}", p)),
        status: format!("{:?}", state_guard.status),
        started_at: state_guard.started_at.map(|d| d.to_rfc3339()),
    })
}

#[tauri::command]
pub async fn evolution_get_agents(
    _state: State<'_, EvolutionState>,
) -> Result<Vec<AgentInfo>, String> {
    Ok(vec![
        AgentInfo { id: "director".to_string(), name: "Director".to_string(), role: "Orchestrator".to_string() },
        AgentInfo { id: "researcher_0".to_string(), name: "Researcher R1".to_string(), role: "Architecture".to_string() },
        AgentInfo { id: "researcher_1".to_string(), name: "Researcher R2".to_string(), role: "Training".to_string() },
        AgentInfo { id: "researcher_2".to_string(), name: "Researcher R3".to_string(), role: "Inference".to_string() },
        AgentInfo { id: "researcher_3".to_string(), name: "Researcher R4".to_string(), role: "Memory".to_string() },
        AgentInfo { id: "researcher_4".to_string(), name: "Researcher R5".to_string(), role: "Agents".to_string() },
        AgentInfo { id: "researcher_5".to_string(), name: "Researcher R6".to_string(), role: "Safety".to_string() },
        AgentInfo { id: "verifier".to_string(), name: "Verifier".to_string(), role: "Adversarial Testing".to_string() },
        AgentInfo { id: "flaw_hunter".to_string(), name: "Flaw Hunter".to_string(), role: "Systematic Mining".to_string() },
        AgentInfo { id: "solution_twin".to_string(), name: "Solution Twin".to_string(), role: "Shadow Validation".to_string() },
        AgentInfo { id: "architect".to_string(), name: "Architect".to_string(), role: "Integration".to_string() },
        AgentInfo { id: "boss".to_string(), name: "Boss".to_string(), role: "Quality Gate".to_string() },
    ])
}

#[tauri::command]
pub async fn evolution_get_pheromones(
    state: State<'_, EvolutionState>,
    pheromone_type: PheromoneTypeString,
    min_strength: f32,
) -> Result<Vec<PheromoneResponse>, String> {
    let engine = state.engine.read().await;
    let pheromones = engine.pheromone_bus.query(
        pheromone_type.into(),
        "general",
        min_strength
    ).await;

    Ok(pheromones.into_iter().map(|p| PheromoneResponse {
        pheromone_type: format!("{:?}", p.pheromone_type),
        source_agent: p.source_agent,
        target_area: p.target_area,
        strength: p.strength,
        confidence: p.confidence,
        evidence_count: p.evidence.len(),
        created_at: p.created_at,
    }).collect())
}

#[tauri::command]
pub async fn evolution_search_vault(
    state: State<'_, EvolutionState>,
    query: String,
    limit: usize,
) -> Result<Vec<VaultSearchResult>, String> {
    let engine = state.engine.read().await;
    let results = engine.vault.search_experiments(&query, limit).await?;
    Ok(results)
}

#[tauri::command]
pub async fn evolution_approve_deployment(
    state: State<'_, EvolutionState>,
    request: ApprovalRequest,
) -> Result<ApprovalResponse, String> {
    let engine = state.engine.read().await;
    let decision = engine.boss.review_manual(&request.package).await
        .map_err(|e| e.to_string())?;

    if decision.approved {
        Ok(ApprovalResponse {
            approved: true,
            signature: decision.signature.map(|s| s.package_hash)
        })
    } else {
        Err(decision.reasons.join("; "))
    }
}

// Response types
#[derive(Debug, Clone, Serialize)]
pub struct CycleResponse {
    pub started: bool,
    pub cycle_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CycleHistoryEntry {
    pub cycle_id: String,
    pub timestamp: String,
    pub success: bool,
    pub quality_ratio: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct CurrentCycleInfo {
    pub cycle_id: Option<String>,
    pub phase: Option<String>,
    pub status: String,
    pub started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PheromoneResponse {
    pub pheromone_type: String,
    pub source_agent: String,
    pub target_area: String,
    pub strength: f32,
    pub confidence: f32,
    pub evidence_count: usize,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApprovalRequest {
    pub package: IntegrationPackage,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApprovalResponse {
    pub approved: bool,
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvolutionStats {
    pub cycles_completed: u32,
    pub total_experiments: u32,
    pub avg_quality_ratio: f32,
    pub current_status: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PheromoneTypeString(pub String);

impl From<PheromoneTypeString> for PheromoneType {
    fn from(s: PheromoneTypeString) -> Self {
        match s.0.as_str() {
            "Architecture" => PheromoneType::Architecture,
            "Training" => PheromoneType::Training,
            "Inference" => PheromoneType::Inference,
            "Memory" => PheromoneType::Memory,
            "Agents" => PheromoneType::Agents,
            "Safety" => PheromoneType::Safety,
            "Performance" => PheromoneType::Performance,
            "Stagnation" => PheromoneType::Stagnation,
            _ => PheromoneType::Performance,
        }
    }
}