//! RAG (Retrieval-Augmented Generation) for Cosmos
//!
//! Provides context retrieval, reranking, and prompt injection

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use super::{CosmosEngine, SearchQuery, SearchResult, RagContext};

/// RAG configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagConfig {
    pub max_results: usize,
    pub similarity_threshold: f32,
    pub rerank_enabled: bool,
    pub max_context_tokens: usize,
    pub diversity_penalty: f32,
    pub trust_boost: f32,
}

impl Default for RagConfig {
    fn default() -> Self {
        Self {
            max_results: 10,
            similarity_threshold: 0.7,
            rerank_enabled: true,
            max_context_tokens: 4000,
            diversity_penalty: 0.1,
            trust_boost: 0.05,
        }
    }
}

/// RAG retriever
pub struct RagRetriever {
    engine: CosmosEngine,
    config: RagConfig,
}

impl RagRetriever {
    pub fn new(engine: CosmosEngine, config: RagConfig) -> Self {
        Self { engine, config }
    }

    /// Retrieve and rerank memories for a query
    pub async fn retrieve(&self, query: &str, scope: Option<&str>) -> Result<Vec<SearchResult>> {
        let search_query = SearchQuery {
            query: query.to_string(),
            scope: scope.map(|s| s.to_string()),
            min_trust: Some(2),
            tiers: Some(vec![
                super::memory_tiers::MemoryTier::Hot,
                super::memory_tiers::MemoryTier::Warm,
            ]),
            limit: Some(self.config.max_results * 2), // Get more for reranking
            similarity_threshold: Some(self.config.similarity_threshold),
        };

        let mut results = self.engine.search(search_query).await?;

        // Apply reranking if enabled
        if self.config.rerank_enabled {
            results = self.rerank(query, results).await?;
        }

        // Apply diversity penalty
        results = self.apply_diversity_penalty(results);

        // Limit to max results
        results.truncate(self.config.max_results);

        Ok(results)
    }

    /// Get RAG context for prompt injection
    pub async fn get_context(&self, query: &str, scope: Option<&str>) -> Result<RagContext> {
        let results = self.retrieve(query, scope).await?;

        // Build context with token budget
        let mut selected = Vec::new();
        let mut token_count = 0;

        for result in results {
            let mem_tokens = estimate_tokens(&result.memory.content);
            if token_count + mem_tokens > self.config.max_context_tokens {
                break;
            }
            token_count += mem_tokens;
            selected.push(result);
        }

        Ok(RagContext {
            memories: selected,
            total_tokens: token_count,
            query: query.to_string(),
        })
    }

    /// Rerank results using cross-encoder or heuristic
    async fn rerank(&self, query: &str, mut results: Vec<SearchResult>) -> Result<Vec<SearchResult>> {
        // Heuristic reranking: boost by trust level and recency
        for result in &mut results {
            let trust_boost = result.memory.trust_level as f32 * self.config.trust_boost;
            let recency_boost = self.recency_score(result.memory.timestamp);
            result.score += trust_boost + recency_boost;
        }

        // Sort by adjusted score
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());

        Ok(results)
    }

    /// Calculate recency boost (0 to 0.1)
    fn recency_score(&self, timestamp: u64) -> f32 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        let age_ms = now.saturating_sub(timestamp);
        let age_hours = age_ms as f32 / 3_600_000.0;

        // Exponential decay: 0.1 at 0 hours, ~0.01 at 24 hours
        (0.1_f32 * (-age_hours / 24.0).exp()).min(0.1)
    }

    /// Apply diversity penalty to avoid redundant results
    fn apply_diversity_penalty(&self, mut results: Vec<SearchResult>) -> Vec<SearchResult> {
        if results.len() <= 1 {
            return results;
        }

        // Simple diversity: penalize similar content
        for i in 1..results.len() {
            for j in 0..i {
                let similarity = self.content_similarity(&results[i].memory.content, &results[j].memory.content);
                if similarity > 0.8 {
                    results[i].score *= 1.0 - self.config.diversity_penalty;
                }
            }
        }

        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        results
    }

    /// Simple content similarity (Jaccard on words)
    fn content_similarity(&self, a: &str, b: &str) -> f32 {
        let words_a: std::collections::HashSet<&str> = a.split_whitespace().collect();
        let words_b: std::collections::HashSet<&str> = b.split_whitespace().collect();

        let intersection = words_a.intersection(&words_b).count();
        let union = words_a.union(&words_b).count();

        if union == 0 {
            0.0
        } else {
            intersection as f32 / union as f32
        }
    }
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

/// Estimate token count (rough: 1 token ≈ 4 chars for English)
pub fn estimate_tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// Inject RAG context into a prompt
pub fn inject_rag_context(base_prompt: &str, rag_context: &RagContext) -> String {
    if rag_context.memories.is_empty() {
        return base_prompt.to_string();
    }

    let context_str = format_rag_context(rag_context);
    format!("{}\n{}", base_prompt, context_str)
}

/// RAG pipeline for agents
pub struct RagPipeline {
    retriever: RagRetriever,
}

impl RagPipeline {
    pub fn new(engine: CosmosEngine) -> Self {
        let config = RagConfig::default();
        let retriever = RagRetriever::new(engine, config);
        Self { retriever }
    }

    /// Retrieve context for an agent query
    pub async fn retrieve_for_agent(&self, agent_query: &str, agent_scope: &str) -> Result<RagContext> {
        self.retriever.get_context(agent_query, Some(agent_scope)).await
    }

    /// Enhance agent prompt with relevant memories
    pub async fn enhance_prompt(&self, base_prompt: &str, agent_query: &str, agent_scope: &str) -> Result<String> {
        let context = self.retrieve_for_agent(agent_query, agent_scope).await?;
        Ok(inject_rag_context(base_prompt, &context))
    }
}