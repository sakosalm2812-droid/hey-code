//! Evolution Engine configuration

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionConfig {
    pub cycle_interval_hours: u64,
    pub silent_research_interval_hours: u64,
    pub evaporation_interval_hours: u64,
    pub vault_pruning_interval_hours: u64,
    pub max_cycle_duration_hours: u64,
    pub pheromone_evaporation_rate: f32,
    pub pheromone_max_age_hours: i64,
    pub enable_silent_research: bool,
    pub enable_auto_deploy: bool,
}

impl Default for EvolutionConfig {
    fn default() -> Self {
        Self {
            cycle_interval_hours: 24,
            silent_research_interval_hours: 4,
            evaporation_interval_hours: 1,
            vault_pruning_interval_hours: 24,
            max_cycle_duration_hours: 4,
            pheromone_evaporation_rate: 0.1,
            pheromone_max_age_hours: 168,
            enable_silent_research: true,
            enable_auto_deploy: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BossRubric {
    pub min_quality_ratio: f32,
    pub max_regression_tolerance: f32,
    pub required_tests_pass: bool,
    pub security_scan_pass: bool,
    pub benchmark_improvement: f32,
    pub no_critical_flaws: bool,
}

impl Default for BossRubric {
    fn default() -> Self {
        Self {
            min_quality_ratio: 1.2,
            max_regression_tolerance: 0.0,
            required_tests_pass: true,
            security_scan_pass: true,
            benchmark_improvement: 0.0,
            no_critical_flaws: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolutionTwinConfig {
    pub sandbox_memory_mb: u64,
    pub sandbox_cpu_limit: f32,
    pub benchmark_timeout_secs: u64,
    pub test_timeout_secs: u64,
    pub red_team_enabled: bool,
    pub primary_metric: String,
}

impl Default for SolutionTwinConfig {
    fn default() -> Self {
        Self {
            sandbox_memory_mb: 512,
            sandbox_cpu_limit: 0.5,
            benchmark_timeout_secs: 300,
            test_timeout_secs: 120,
            red_team_enabled: true,
            primary_metric: "quality_score".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultConfig {
    pub database_path: String,
    pub embedding_model: String,
    pub retention_days: u64,
    pub value_score_threshold: f32,
    pub max_entries: usize,
}

impl Default for VaultConfig {
    fn default() -> Self {
        Self {
            database_path: "hey_evolution.db".to_string(),
            embedding_model: "all-MiniLM-L6-v2".to_string(),
            retention_days: 90,
            value_score_threshold: 0.8,
            max_entries: 100000,
        }
    }
}