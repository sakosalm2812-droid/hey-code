// src-tauri/src/vault/breach.rs
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
use reqwest::Client;
use sha1::{Sha1, Digest};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreachInfo {
    pub entry_id: String, pub label: String, pub breach_name: String,
    pub breach_date: u64, pub data_exposed: Vec<String>, pub pwned_count: u32,
}

pub struct BreachMonitor {
    client: Client,
    cache: Arc<Mutex<HashMap<String, BreachCacheEntry>>>,
    enabled: bool,
}

#[derive(Debug, Clone)]
struct BreachCacheEntry {
    breaches: Vec<BreachInfo>,
    checked_at: u64,
}

impl BreachMonitor {
    pub fn new() -> Self {
        Self { client: Client::new(), cache: Arc::new(Mutex::new(HashMap::new())), enabled: true }
    }

    pub fn set_enabled(&mut self, enabled: bool) { self.enabled = enabled; }

    pub async fn check_password(&self, password: &str) -> Result<u32, BreachError> {
        if !self.enabled { return Ok(0); }
        let hash = {
            let mut hasher = Sha1::new(); hasher.update(password.as_bytes());
            format!("{:X}", hasher.finalize())
        };
        let prefix = &hash[..5];
        let suffix = &hash[5..];
        let cache_key = format!("pws:{}", prefix);
        if let Some(cached) = self.get_cached(&cache_key) { return Ok(cached.count); }
        let url = format!("https://api.pwnedpasswords.com/range/{}", prefix);
        let response = self.client.get(&url).header("User-Agent", "HEY-Vault/1.0")
            .send().await.map_err(|e| BreachError::RequestFailed(e.to_string()))?;
        if !response.status().is_success() {
            return Err(BreachError::ApiError(format!("HIBP API error: {}", response.status())));
        }
        let body = response.text().await.map_err(|e| BreachError::RequestFailed(e.to_string()))?;
        let mut found_count = 0;
        for line in body.lines() {
            if let Some((suf, count_str)) = line.split_once(':') {
                if suf == suffix { found_count = count_str.parse().unwrap_or(0); break; }
            }
        }
        Ok(found_count)
    }

    fn get_cached(&self, key: &str) -> Option<BreachCacheEntry> {
        let cache = self.cache.lock().unwrap();
        if let Some(entry) = cache.get(key) {
            if current_timestamp() - entry.checked_at < 24 * 3600 * 1000 { return Some(entry.clone()); }
        }
        None
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BreachError {
    #[error("Network request failed: {0}")]
    RequestFailed(String),
    #[error("API error: {0}")]
    ApiError(String),
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}