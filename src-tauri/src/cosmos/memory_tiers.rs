//! Memory tier management for Cosmos
//!
//! Implements Hot/Warm/Cold tier architecture with automatic promotion/demotion

use serde::{Deserialize, Serialize};

/// Memory tier enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MemoryTier {
    Hot = 0,      // In-memory, instant access
    Warm = 1,     // SSD, fast access
    Cold = 2,     // Archived, slower access
}

impl From<u8> for MemoryTier {
    fn from(value: u8) -> Self {
        match value {
            0 => MemoryTier::Hot,
            1 => MemoryTier::Warm,
            2 => MemoryTier::Cold,
            _ => MemoryTier::Cold,
        }
    }
}

impl std::fmt::Display for MemoryTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MemoryTier::Hot => write!(f, "Hot"),
            MemoryTier::Warm => write!(f, "Warm"),
            MemoryTier::Cold => write!(f, "Cold"),
        }
    }
}

/// Tier configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierConfig {
    pub hot_limit: usize,
    pub warm_limit: usize,
    pub hot_ttl_ms: u64,
    pub warm_ttl_ms: u64,
    pub promotion_threshold: u64,
    pub demotion_threshold: u64,
}

impl Default for TierConfig {
    fn default() -> Self {
        Self {
            hot_limit: 50,
            warm_limit: 1000,
            hot_ttl_ms: 300_000,      // 5 minutes
            warm_ttl_ms: 3_600_000,   // 1 hour
            promotion_threshold: 3,
            demotion_threshold: 1,
        }
    }
}

/// Trust levels
pub mod trust {
    pub const INFERRED: u8 = 1;
    pub const IMPORTED: u8 = 2;
    pub const VERIFIED: u8 = 3;
    pub const EXPLICIT: u8 = 4;
}

/// Provenance sources
pub mod provenance {
    pub const USER_INPUT: &str = "user_input";
    pub const SYSTEM_AGENT: &str = "system_agent";
    pub const WEB_SCRAPE: &str = "web_scrape";
    pub const FILE_UPLOAD: &str = "file_upload";
    pub const AGENT_SYNTHESIS: &str = "agent_synthesis";
    pub const CONVERSATION: &str = "conversation";
}

/// Scope constants
pub mod scope {
    pub const GLOBAL: &str = "global";
    pub const PROJECT: &str = "project";
    pub const CONVERSATION: &str = "conversation";
    pub const AGENT: &str = "agent";
    pub const TEMPORARY: &str = "temporary";
}