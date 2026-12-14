//! Embedding providers for Cosmos memory

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use serde_json::Value;

/// Trait for embedding providers
#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    async fn embed(&self, text: &str) -> Result<Vec<f32>>;
    fn dimension(&self) -> usize;
    fn model_name(&self) -> &str;
}

/// Ollama embedding provider (local)
pub struct OllamaEmbedder {
    client: reqwest::Client,
    base_url: String,
    model: String,
    dimension: usize,
}

impl OllamaEmbedder {
    pub async fn new(model: &str) -> Result<Self> {
        let client = reqwest::Client::new();
        let base_url = std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://localhost:11434".to_string());

        // Verify Ollama is available
        let health: Value = client
            .get(&format!("{}/api/tags", base_url))
            .send()
            .await?
            .json()
            .await?;

        if health.get("models").is_none() {
            return Err(anyhow!("Ollama not available at {}", base_url));
        }

        // Determine dimension from model
        let dimension = match model {
            "nomic-embed-text" => 768,
            "mxbai-embed-large" => 1024,
            "all-minilm" => 384,
            _ => 768,
        };

        Ok(Self {
            client,
            base_url,
            model: model.to_string(),
            dimension,
        })
    }
}

#[async_trait]
impl EmbeddingProvider for OllamaEmbedder {
    async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let url = format!("{}/api/embeddings", self.base_url);
        let request = serde_json::json!({
            "model": self.model,
            "prompt": text,
        });

        let response = self.client
            .post(&url)
            .json(&request)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to send embedding request: {}", e))?;

        if !response.status().is_success() {
            return Err(anyhow!("Embedding request failed: {}", response.status()));
        }

        let result: Value = response.json().await.map_err(|e| anyhow!("Failed to parse embedding response: {}", e))?;

        let embedding: Vec<f32> = result["embedding"]
            .as_array()
            .ok_or_else(|| anyhow!("No embedding in response"))?
            .iter()
            .map(|v| {
                v.as_f64()
                    .unwrap_or(0.0) as f32
            })
            .collect();

        if embedding.len() != self.dimension {
            return Err(anyhow!(
                "Embedding dimension mismatch: expected {}, got {}",
                self.dimension,
                embedding.len()
            ));
        }

        Ok(embedding)
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    fn model_name(&self) -> &str {
        &self.model
    }
}

/// Embedding provider with lazy initialization
pub struct LazyEmbeddingProvider {
    model: String,
    instance: std::sync::Arc<tokio::sync::Mutex<Option<Box<dyn EmbeddingProvider>>>>,
}

impl LazyEmbeddingProvider {
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_string(),
            instance: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
        }
    }

    fn init(&self) -> Result<std::sync::Arc<tokio::sync::Mutex<Option<Box<dyn EmbeddingProvider>>>>> {
        Ok(self.instance.clone())
    }
}

#[async_trait]
impl EmbeddingProvider for LazyEmbeddingProvider {
    async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let mut instance = self.instance.lock().await;

        if instance.is_none() {
            let provider = OllamaEmbedder::new(&self.model).await?;
            *instance = Some(Box::new(provider));
        }

        if let Some(ref provider) = *instance {
            provider.embed(text).await
        } else {
            Err(anyhow!("Failed to initialize embedding provider"))
        }
    }

    fn dimension(&self) -> usize {
        // Default dimension for most models
        768
    }

    fn model_name(&self) -> &str {
        &self.model
    }
}

/// Create the best available embedding provider
pub fn create_embedding_provider(model: &str) -> Box<dyn EmbeddingProvider> {
    Box::new(LazyEmbeddingProvider::new(model))
}