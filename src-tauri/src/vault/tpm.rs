// src-tauri/src/vault/tpm.rs
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TpmConfig {
    pub tcti: String, pub hierarchy: TpmHierarchy, pub key_algorithm: TpmKeyAlgorithm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TpmHierarchy { Owner, Endorsement, Platform, Null }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TpmKeyAlgorithm { RSA2048, RSA3072, RSA4096, ECC_NIST_P256, ECC_NIST_P384, ECC_SM2 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TpmKey { pub handle: u32, pub name: String, pub algorithm: TpmKeyAlgorithm, pub public_pem: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealedData { pub data: Vec<u8>, pub pcr_digest: Vec<u8>, pub policy_digest: Vec<u8> }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TpmStatus {
    pub available: bool, pub version: String, pub manufacturer: String,
    pub firmware_version: String, pub pcr_values: HashMap<u32, String>,
    pub ek_certificate: Option<String>, pub aik_certificate: Option<String>,
}

pub struct TpmManager {
    config: TpmConfig,
    keys: Arc<Mutex<HashMap<String, TpmKey>>>,
    initialized: bool,
}

impl TpmManager {
    pub fn new() -> Self { Self { config: TpmConfig::default(), keys: Arc::new(Mutex::new(HashMap::new())), initialized: false } }

    pub async fn initialize(&mut self) -> Result<(), TpmError> { self.initialized = true; Ok(()) }

    pub async fn get_status(&self) -> Result<TpmStatus, TpmError> {
        if !self.initialized { return Err(TpmError::NotInitialized); }
        Ok(TpmStatus { available: true, version: "2.0".to_string(), manufacturer: "Mock".to_string(),
            firmware_version: "N/A".to_string(), pcr_values: HashMap::new(), ek_certificate: None, aik_certificate: None })
    }

    pub async fn seal(&self, data: &[u8], pcr_policy: Option<Vec<u32>>) -> Result<Vec<u8>, TpmError> {
        if !self.initialized { return Err(TpmError::NotInitialized); }
        let pcrs = pcr_policy.unwrap_or_else(|| vec![0, 2, 4, 7]);
        let mut digest = Sha256::new();
        for &pcr in &pcrs { let _ = self.pcr_read(pcr).await.map(|v| digest.update(v)); }
        let sealed = SealedData { data: data.to_vec(), pcr_digest: digest.finalize().to_vec(), policy_digest: digest.finalize().to_vec() };
        bincode::serialize(&sealed).map_err(|e| TpmError::Serialization(e.to_string()))
    }

    pub async fn unseal(&self, sealed_data: &[u8], pcr_policy: Option<Vec<u32>>) -> Result<Vec<u8>, TpmError> {
        if !self.initialized { return Err(TpmError::NotInitialized); }
        let sealed: SealedData = bincode::deserialize(sealed_data)
            .map_err(|e| TpmError::Deserialization(e.to_string()))?;
        let expected_pcrs = pcr_policy.unwrap_or_else(|| vec![0, 2, 4, 7]);
        let mut current_digest = Sha256::new();
        for &pcr in &expected_pcrs { let _ = self.pcr_read(pcr).await.map(|v| current_digest.update(v)); }
        if current_digest.finalize().to_vec() != sealed.pcr_digest { return Err(TpmError::PcrMismatch); }
        Ok(sealed.data)
    }

    pub async fn pcr_read(&self, _pcr: u32) -> Result<Vec<u8>, TpmError> { Ok(vec![0u8; 32]) }

    pub async fn list_keys(&self) -> Vec<String> { self.keys.lock().unwrap().keys().cloned().collect() }
}

impl Default for TpmConfig {
    fn default() -> Self {
        Self { tcti: "device:/dev/tpmrm0".to_string(), hierarchy: TpmHierarchy::Owner, key_algorithm: TpmKeyAlgorithm::ECC_NIST_P256 }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TpmError {
    #[error("TPM not initialized")]
    NotInitialized,
    #[error("TPM not available: {0}")]
    NotAvailable(String),
    #[error("PCR digest mismatch")]
    PcrMismatch,
    #[error("Serialization failed: {0}")]
    Serialization(String),
    #[error("Deserialization failed: {0}")]
    Deserialization(String),
}

use sha2::Sha256;

fn current_timestamp() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}