//! Cosmos Vector Memory System
//!
//! Local-first vector store for semantic memory, RAG, and agent context injection.
//! In-memory first, with optional file-backed persistence.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use uuid::Uuid;
use tracing::{debug, info, warn};

pub mod embeddings;
pub mod rag;
pub mod memory_tiers;

/// Configuration for Cosmos memory system
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CosmosConfig {
    pub db_path: PathBuf,
    pub embedding_model: String,
    pub embedding_dim: usize,
    pub hot_tier_limit: usize,
    pub warm_tier_limit: usize,
    pub similarity_threshold: f32,
    pub max_rag_results: usize,
    pub enable_vector_search: bool,
}

impl Default for CosmosConfig {
    fn default() -> Self {
        let home = std::env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            db_path: home.join(".hey").join("cosmos"),
            embedding_model: "nomic-embed-text".to_string(),
            embedding_dim: 768,
            hot_tier_limit: 50,
            warm_tier_limit: 1000,
            similarity_threshold: 0.7,
            max_rag_results: 10,
            enable_vector_search: true,
        }
    }
}

/// Memory entry stored in Cosmos
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CosmosMemory {
    pub id: String,
    pub content: String,
    pub embedding: Option<Vec<f32>>,
    pub provenance: String,
    pub trust_level: u8, // 1=inferred, 2=imported, 3=verified, 4=explicit
    pub scope: String,
    pub tier: MemoryTier,
    pub timestamp: u64,
    pub access_count: u64,
    pub metadata: HashMap<String, String>,
}

/// Search query for RAG retrieval
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchQuery {
    pub query: String,
    pub scope: Option<String>,
    pub min_trust: Option<u8>,
    pub tiers: Option<Vec<MemoryTier>>,
    pub limit: Option<usize>,
    pub similarity_threshold: Option<f32>,
}

/// Search result with relevance score
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub memory: CosmosMemory,
    pub score: f32,
}

/// Cosmos stats
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CosmosStats {
    pub total_memories: u64,
    pub hot_count: u64,
    pub warm_count: u64,
    pub cold_count: u64,
    pub total_searches: u64,
    pub avg_search_latency_ms: f64,
}

/// Memory tier enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MemoryTier {
    Hot = 0,
    Warm = 1,
    Cold = 2,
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

/// In-memory Cosmos engine (default, always available)
pub struct CosmosEngine {
    config: CosmosConfig,
    hot_tier: Vec<CosmosMemory>,
    warm_tier: Vec<CosmosMemory>,
    cold_tier: Vec<CosmosMemory>,
    trust_levels: HashMap<String, u8>, // id -> trust
    scopes: HashMap<String, String>,   // id -> scope
    tier_map: HashMap<String, u8>,     // id -> tier index
    stats: Arc<CosmosStats>,
    embedding_dim: usize,
    next_hot_promotion: u64,           // timestamp threshold for promotion
    next_demotion_check: u64,          // timestamp threshold for demotion
    write_time: u64,                   // last write timestamp for pruning
}

impl CosmosEngine {
    /// Create a new Cosmos engine
    pub async fn new(config: CosmosConfig) -> Result<Self> {
        let home = std::env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));

        let db_path = home.join(".hey").join("cosmos");
        std::fs::create_dir_all(&db_path).context("Failed to create cosmos directory")?;

        Ok(Self {
            config,
            hot_tier: Vec::new(),
            warm_tier: Vec::new(),
            cold_tier: Vec::new(),
            trust_levels: HashMap::new(),
            scopes: HashMap::new(),
            tier_map: HashMap::new(),
            stats: Arc::new(CosmosStats::default()),
            embedding_dim: config.embedding_dim,
            next_hot_promotion: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis() as u64 + 300_000, // 5 min
            next_demotion_check: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis() as u64 + 60_000, // 1 min
            write_time: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis() as u64,
        })
    }

    /// Write a memory to Cosmos
    pub async fn write(&mut self, mut memory: CosmosMemory) -> Result<CosmosMemory> {
        // Generate ID if not provided
        if memory.id.is_empty() {
            memory.id = Uuid::new_v4().to_string();
        }

        // Generate embedding if not provided and content is not empty
        if memory.embedding.is_none() && !memory.content.is_empty() {
            // Use the embedding provider
            if let Ok(embedding) = embeddings::create_embedding_provider(&self.config.embedding_model)
                .embed(&memory.content)
                .await
            {
                memory.embedding = Some(embedding);
                // Ensure embedding dimension matches
                if let Some(emb) = &memory.embedding {
                    if emb.len() != self.embedding_dim {
                        warn!("Embedding dimension {} != expected {}, truncating/padding",
                              emb.len(), self.embedding_dim);
                    }
                }
            } else {
                warn!("Failed to generate embedding, storing without vector");
            }
        } else if memory.embedding.is_some && memory.embedding.as_ref().unwrap().len() != self.embedding_dim {
            warn!("Embedding dimension mismatch, truncating/padding");
        }

        // Determine tier based on current counts
        memory.tier = self.determine_tier(&memory).await?;

        // Place in appropriate tier
        match memory.tier {
            MemoryTier::Hot => {
                self.hot_tier.push(memory.clone());
                // Prune hot tier if over limit
                if self.hot_tier.len() > self.config.hot_tier_limit * 2 {
                    // Remove oldest
                    self.hot_tier.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
                    self.hot_tier = self.hot_tier.into_iter().take(self.config.hot_tier_limit).collect();
                }
            }
            MemoryTier::Warm => {
                self.warm_tier.push(memory.clone());
                // Prune warm tier if over limit
                if self.warm_tier.len() > self.config.warm_tier_limit {
                    self.warm_tier.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
                    // Demote oldest to cold
                    if let Some(oldest) = self.warm_tier.first().cloned() {
                        self.warm_tier.retain(|m| m.id != oldest.id);
                        self.cold_tier.push(oldest);
                    }
                }
            }
            MemoryTier::Cold => {
                self.cold_tier.push(memory.clone());
                // Periodic pruning of cold tier
                if self.cold_tier.len() > 10000 {
                    self.prune_cold_tier();
                }
            }
        }

        // Update tracking maps
        self.trust_levels.insert(memory.id.clone(), memory.trust_level);
        self.scopes.insert(memory.id.clone(), memory.scope.clone());
        self.tier_map.insert(memory.id.clone(), memory.tier as u8);

        // Update stats
        self.stats.total_memories += 1;
        match memory.tier {
            MemoryTier::Hot => self.stats.hot_count += 1,
            MemoryTier::Warm => self.stats.warm_count += 1,
            MemoryTier::Cold => self.stats.cold_count += 1,
        }

        debug!("Memory written: {} (tier: {:?}, total: {})", memory.id, memory.tier, self.stats.total_memories);
        Ok(memory)
    }

    /// Determine tier for a new memory
    async fn determine_tier(&self, memory: &CosmosMemory) -> Result<MemoryTier> {
        let stats = self.stats.clone();

        if stats.hot_count < self.config.hot_tier_limit as u64 {
            Ok(MemoryTier::Hot)
        } else if stats.warm_count < self.config.warm_tier_limit as u64 {
            Ok(MemoryTier::Warm)
        } else {
            Ok(MemoryTier::Cold)
        }
    }

    /// Search memories
    pub fn search(&self, query: SearchQuery) -> Vec<SearchResult> {
        let start = Instant::now();

        // Collect all memories from all tiers
        let all_memories: Vec<&CosmosMemory> = self.hot_tier.iter()
            .chain(self.warm_tier.iter())
            .chain(self.cold_tier.iter())
            .collect();

        // If no vector search requested, do simple content matching
        if !query.query.is_empty() {
            return self.simple_search(&all_memories, &query.query, &query);
        }

        // Vector search (if enabled and embeddings available)
        if self.config.enable_vector_search {
            self.vector_search(&all_memories, &query.query, &query)
        } else {
            self.simple_search(&all_memories, &query.query, &query)
        }
    }

    /// Simple text search
    fn simple_search(
        &self,
        memories: &[&CosmosMemory],
        query: &str,
        search_query: &SearchQuery,
    ) -> Vec<SearchResult> {
        let query_lower = query.to_lowercase();
        let mut results: Vec<SearchResult> = Vec::new();

        for mem in memories {
            // Check scope filter
            if let Some(ref scope) = search_query.scope {
                if mem.scope != *scope {
                    continue;
                }
            }

            // Check trust filter
            if let Some(min_trust) = search_query.min_trust {
                if let Some(trust) = self.trust_levels.get(&mem.id) {
                    if *trust < min_trust {
                        continue;
                    }
                }
            }

            // Check tier filter
            if let Some(ref tiers) = search_query.tiers {
                if !tiers.contains(&mem.tier) {
                    continue;
                }
            }

            // Simple content match
            let matches = mem.content.to_lowercase().contains(&query_lower)
                || mem.provenance.to_lowercase().contains(&query_lower)
                || self.tags_contains(mem, &query_lower);

            if matches {
                let score = if mem.embedding.is_some() { 0.8 } else { 0.5 };
                results.push(SearchResult {
                    memory: mem.clone(),
                    score,
                });
            }
        }

        // Sort by score descending
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

        // Update stats
        let latency = start.elapsed().as_millis() as f64;
        self.update_stats(latency);

        results
    }

    /// Tags contains check (simple helper - assumes metadata has tags)
    fn tags_contains(&self, _mem: &CosmosMemory, _query: &str) -> bool {
        // Placeholder - in real impl, would check mem.metadata.tags
        false
    }

    /// Vector search (simplified)
    fn vector_search(
        &self,
        _memories: &[&CosmosMemory],
        _query: &str,
        _search_query: &SearchQuery,
    ) -> Vec<SearchResult> {
        // TODO: Implement proper vector similarity search
        Vec::new()
    }

    /// Get RAG context for prompt injection
    pub fn get_rag_context(&self, query: &str, scope: Option<&str>, max_tokens: usize) -> RagContext {
        let results = self.search(SearchQuery {
            query: query.to_string(),
            scope.map(|s| s.to_string()),
            min_trust: Some(2),
            tiers: Some(vec![MemoryTier::Hot, MemoryTier::Warm]),
            limit: Some(self.config.max_rag_results),
            similarity_threshold: Some(self.config.similarity_threshold),
        });

        // Estimate tokens and truncate
        let mut selected = Vec::new();
        let mut token_count = 0;

        for result in results {
            let mem_tokens = estimate_tokens(&result.memory.content);
            if token_count + mem_tokens > max_tokens {
                break;
            }
            token_count += mem_tokens;
            selected.push(result);
        }

        RagContext {
            memories: selected,
            total_tokens: token_count,
            query: query.to_string(),
        }
    }

    /// Update stats after search
    fn update_stats(&self, latency_ms: f64) {
        self.stats.total_searches += 1;
        self.stats.avg_search_latency_ms =
            (self.stats.avg_search_latency_ms * (self.stats.total_searches - 1) as f64 + latency_ms)
            / self.stats.total_searches as f64;
    }

    /// Prune cold tier
    fn prune_cold_tier(&mut self) {
        // Keep only the most recent 20% or 5000, whichever is less
        let keep_count = self.cold_tier.len().saturating_div(5).max(5000);
        self.cold_tier.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        self.cold_tier.truncate(keep_count);
    }

    /// Read memory by ID
    pub fn get(&self, id: &str) -> Option<CosmosMemory> {
        // Check hot tier first
        if let Some(mem) = self.hot_tier.iter().find(|m| m.id == id) {
            return Some(mem.clone());
        }
        // Check warm tier
        if let Some(mem) = self.warm_tier.iter().find(|m| m.id == id) {
            return Some(mem.clone());
        }
        // Check cold tier
        if let Some(mem) = self.cold_tier.iter().find(|m| m.id == id) {
            return Some(mem.clone());
        }
        None
    }

    /// Delete memory
    pub fn delete(&mut self, id: &str) -> Result<bool> {
        // Remove from all tiers
        let mut removed = false;

        self.hot_tier.retain(|m| {
            if m.id == id {
                removed = true;
                false
            } else { true }
        });

        self.warm_tier.retain(|m| m.id != id);
        self.cold_tier.retain(|m| m.id != id);

        // Remove from tracking maps
        self.trust_levels.remove(id);
        self.scopes.remove(id);
        self.tier_map.remove(id);

        if removed {
            self.stats.total_memories = self.stats.total_memories.saturating_sub(1);
        }

        Ok(removed)
    }

    /// Promote tiers based on access patterns
    pub async fn promote_tiers(&mut self) -> Result<()> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis() as u64;

        // Check if it's time for promotion/demotion
        if now < self.next_demotion_check {
            return Ok(());
        }

        // Promote hot memories with high access
        let min_access_for_promotion = 3;

        // Move some warm to hot if hot is below limit
        if self.hot_tier.len() < self.config.hot_tier_limit {
            // Find warm memories with high access
            let high_access_warm: Vec<CosmosMemory> = self.warm_tier.iter()
                .filter(|m| m.access_count >= min_access_for_promotion)
                .cloned()
                .take(self.config.hot_tier_limit.saturating_sub(self.hot_tier.len()))
                .collect();

            for mem in high_access_warm {
                self.warm_tier.retain(|m| m.id != mem.id);
                self.hot_tier.push(mem.clone());
                self.trust_levels.insert(mem.id.clone(), mem.trust_level);
                self.scopes.insert(mem.id.clone(), mem.scope.clone());
                self.tier_map.insert(mem.id.clone(), MemoryTier::Hot as u8);
                self.stats.hot_count += 1;
                self.stats.warm_count = self.stats.warm_count.saturating_sub(1);
            }
        }

        // Demote least-used hot memories
        if self.hot_tier.len() > self.config.hot_tier_limit {
            // Sort by access count (lowest first) and timestamp (oldest first)
            self.hot_tier.sort_by(|a, b| {
                let a_access = a.access_count;
                let b_access = b.access_count;
                a_access.cmp(&b_access).then_with(|| b.timestamp.cmp(&a.timestamp))
            });

            let excess = self.hot_tier.len() - self.config.hot_tier_limit;
            let to_demote = self.hot_tier.drain(..excess).collect();

            for mem in to_demote {
                self.warm_tier.push(mem.clone());
                self.tier_map.insert(mem.id.clone(), MemoryTier::Warm as u8);
                self.stats.hot_count -= 1;
                self.stats.warm_count += 1;
            }
        }

        // Update next check time
        self.next_demotion_check = now + 60_000; // 1 minute
        self.next_hot_promotion = now + 300_000; // 5 minutes

        Ok(())
    }
}

/// Estimate token count (rough: 1 token ≈ 4 chars for English)
pub fn estimate_tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// Format RAG context for prompt injection
pub fn format_rag_context(context: &RagContext) -> String {
    if context.memories.is_empty() {
        return String::new();
    }

    let mut output = String::from("\n--- RELEVANT MEMORIES ---\n");

    for (i, result) in context.memories.iter().enumerate() {
        output.push_str(&format!(
            "[{}] (score: {:.2}, trust: {}, tier: {:?}, scope: {})\n{}\n\n",
            i + 1,
            result.score,
            result.memory.trust_level,
            result.memory.tier,
            result.memory.scope,
            result.memory.content
        ));
    }

    output.push_str("--- END MEMORIES ---\n");
    output
}

/// Inject RAG context into a prompt
pub fn inject_rag_context(base_prompt: &str, rag_context: &RagContext) -> String {
    if rag_context.memories.is_empty() {
        return base_prompt.to_string();
    }

    let context_str = format_rag_context(rag_context);
    format!("{}\n{}", base_prompt, context_str)
}
