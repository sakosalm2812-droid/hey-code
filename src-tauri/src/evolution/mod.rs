pub mod pheromone;
pub mod config;
pub mod cycle;
pub mod agents;
pub mod vault;
pub mod tauri;
#[cfg(test)]
pub mod tests;

pub use pheromone::{PheromoneBus, Pheromone, PheromoneType};
pub use config::{EvolutionConfig, BossRubric, SolutionTwinConfig, VaultConfig};
pub use cycle::{EvolutionEngine, EvolutionState};
pub use agents::*;
pub use vault::{VaultManager, Experiment, PruningReport};
pub use tauri::*;