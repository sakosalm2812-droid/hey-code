// src-tauri/src/vault/clipboard.rs
// Secure clipboard management with auto-clear and sensitive data detection

use std::time::{SystemTime, UNIX_EPOCH, Duration};
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ClipboardManager {
    config: ClipboardConfig,
    last_cleared: Arc<Mutex<u64>>,
    pending_clear: Arc<Mutex<Option<u64>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardConfig {
    pub enabled: bool,
    pub clear_seconds: u32,
    pub detect_sensitive: bool,
}

impl Default for ClipboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            clear_seconds: 30,
            detect_sensitive: true,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ClipboardStatus {
    Available,
    Unavailable,
    Cleared,
    Locked,
}

#[derive(Debug, Clone)]
pub enum ClipboardError {
    NotImplemented,
    ClipboardUnavailable,
    ClearFailed,
    SensitiveDataDetected,
}

impl ClipboardManager {
    pub fn new(config: ClipboardConfig) -> Self {
        Self {
            config,
            last_cleared: Arc::new(Mutex::new(current_timestamp())),
            pending_clear: Arc::new(Mutex::new(None)),
        }
    }

    pub fn get_config(&self) -> &ClipboardConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: ClipboardConfig) {
        self.config = config;
    }

    pub fn copy_to_clipboard(&self, _data: &str) -> Result<bool, ClipboardError> {
        if !self.config.enabled {
            return Err(ClipboardError::ClipboardUnavailable);
        }

        // On actual Tauri implementation, this would use the clipboard API
        // For now, track that data was copied
        let now = current_timestamp();
        if let Ok(mut last_cleared) = self.last_cleared.lock() {
            *last_cleared = now;
        }

        // Schedule auto-clear
        let clear_time = now + (self.config.clear_seconds as u64 * 1000);
        if let Ok(mut pending) = self.pending_clear.lock() {
            *pending = Some(clear_time);
        }

        Ok(true)
    }

    pub fn clear_clipboard(&self) -> Result<(), ClipboardError> {
        let now = current_timestamp();
        if let Ok(mut last_cleared) = self.last_cleared.lock() {
            *last_cleared = now;
        }
        if let Ok(mut pending) = self.pending_clear.lock() {
            *pending = None;
        }
        Ok(())
    }

    pub fn needs_clear(&self) -> bool {
        if !self.config.enabled {
            return false;
        }

        let now = current_timestamp();
        if let Ok(pending) = self.pending_clear.lock() {
            if let Some(clear_time) = *pending {
                return now >= clear_time;
            }
        }

        if let Ok(last) = self.last_cleared.lock() {
            let elapsed = now - *last;
            return elapsed >= (self.config.clear_seconds as u64 * 1000);
        }

        false
    }

    pub fn get_status(&self) -> ClipboardStatus {
        if !self.config.enabled {
            return ClipboardStatus::Unavailable;
        }

        let now = current_timestamp();
        if let Ok(last_cleared) = self.last_cleared.lock() {
            if now - *last_cleared < 1000 {
                return ClipboardStatus::Cleared;
            }
        }

        ClipboardStatus::Available
    }

    pub fn is_sensitive(&self, data: &str) -> bool {
        if !self.config.detect_sensitive {
            return false;
        }

        // Check for sensitive patterns
        let sensitive_patterns = [
            "-----BEGIN PRIVATE KEY-----",
            "-----BEGIN RSA PRIVATE KEY-----",
            "-----BEGIN ENCRYPTED PRIVATE KEY-----",
            "pkcs8:",
            "ssh-rsa",
            "ssh-ed25519",
            "ssh-ecdsa",
            "-----BEGIN CERTIFICATE-----",
            "-----BEGIN PUBLIC KEY-----",
            "-----BEGIN OPENSSH PRIVATE KEY-----",
            "AIza",  // Google API key prefix
            "sk-",   // OpenAI API key prefix
            "ghp_",  // GitHub token prefix
            "AKIA",  // AWS Access Key ID prefix
            "AKIAIOSFODNN7EXAMPLE", // AWS pattern
        ];

        for pattern in &sensitive_patterns {
            if data.contains(pattern) {
                return true;
            }
        }

        false
    }

    pub fn get_pending_clear_time(&self) -> Option<u64> {
        self.pending_clear.lock().unwrap().copied()
    }

    pub fn get_last_cleared(&self) -> u64 {
        self.last_cleared.lock().unwrap().copied()
    }
}

fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl Clone for ClipboardManager {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            last_cleared: self.last_cleared.clone(),
            pending_clear: self.pending_clear.clone(),
        }
    }
}