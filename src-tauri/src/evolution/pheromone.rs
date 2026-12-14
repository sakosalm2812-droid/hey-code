//! Pheromone Bus - Communication layer for Evolution Engine agents

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PheromoneType {
    Architecture,   // Model structure insights
    Training,       // Data, curriculum, loss patterns
    Inference,      // Quantization, kernels, speed
    Memory,         // Retrieval, consolidation, context
    Agents,         // Tool use, planning, delegation
    Safety,         // Alignment, robustness
    Performance,    // Latency, throughput, memory
    Stagnation,     // No progress detected
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pheromone {
    pub pheromone_type: PheromoneType,
    pub source_agent: String,
    pub target_area: String,
    pub strength: f32,
    pub confidence: f32,
    pub evidence: Vec<Evidence>,
    pub created_at: i64,
    pub expires_at: i64,
}

impl Pheromone {
    pub fn is_expired(&self) -> bool {
        Utc::now().timestamp() > self.expires_at
    }

    pub fn effective_strength(&self) -> f32 {
        if self.is_expired() { 0.0 } else { self.strength * self.confidence }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub kind: EvidenceKind,
    pub reference: String,
    pub weight: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceKind {
    ExperimentResult,
    BenchmarkScore,
    LogPattern,
    UserFeedback,
    CrashReport,
    TheoreticalAnalysis,
}

#[derive(Default, Debug, Clone)]
pub struct PheromoneGradient {
    pub map: HashMap<PheromoneType, f32>,
}

impl PheromoneGradient {
    pub fn add(&mut self, ptype: PheromoneType, strength: f32) {
        *self.map.entry(ptype).or_insert(0.0) += strength;
    }
}

pub struct PheromoneBus {
    pheromones: Arc<RwLock<HashMap<PheromoneType, Vec<Pheromone>>>>,
    evaporation_rate: f32,
    max_age_hours: i64,
}

impl PheromoneBus {
    pub fn new() -> Self {
        Self {
            pheromones: Arc::new(RwLock::new(HashMap::new())),
            evaporation_rate: 0.1,
            max_age_hours: 168,
        }
    }

    pub async fn deposit(&self, pheromone: Pheromone) {
        let mut map = self.pheromones.write().await;
        let list = map.entry(pheromone.pheromone_type).or_default();
        list.push(pheromone);
    }

    pub async fn query(&self, pheromone_type: PheromoneType, area: &str, min_strength: f32) -> Vec<Pheromone> {
        let map = self.pheromones.read().await;
        map.get(&pheromone_type)
            .map(|list| list.iter()
                .filter(|p| p.target_area.contains(area) && p.effective_strength() >= min_strength)
                .cloned()
                .collect())
            .unwrap_or_default()
    }

    pub async fn gradient(&self, area: &str) -> PheromoneGradient {
        let mut gradient = PheromoneGradient::default();
        let map = self.pheromones.read().await;

        for (ptype, list) in map.iter() {
            for p in list {
                if p.target_area.contains(area) && !p.is_expired() {
                    gradient.add(*ptype, p.effective_strength());
                }
            }
        }
        gradient
    }

    pub async fn evaporate(&self) {
        let mut map = self.pheromones.write().await;
        let now = Utc::now().timestamp();

        for list in map.values_mut() {
            list.retain(|p| p.expires_at > now);
            for p in list.iter_mut() {
                p.strength *= 1.0 - self.evaporation_rate;
            }
        }
    }

    pub async fn get_all_active(&self) -> Vec<Pheromone> {
        let map = self.pheromones.read().await;
        let now = Utc::now().timestamp();
        map.values()
            .flat_map(|list| list.iter().filter(|p| p.expires_at > now).cloned())
            .collect()
    }
}

impl Default for PheromoneBus {
    fn default() -> Self {
        Self::new()
    }
}