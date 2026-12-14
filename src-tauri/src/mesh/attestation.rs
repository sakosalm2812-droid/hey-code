// src-tauri/src/mesh/attestation.rs
// Device security attestation and trust verification

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub public_key: Vec<u8>,
    pub certificate: Vec<u8>,
    pub issued_at: u64,
    pub expires_at: u64,
    pub trust_level: TrustLevel,
    pub attestations: Vec<AttestationRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TrustLevel {
    Untrusted,
    Basic,
    Hardware,
    Verified,
    Certified,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttestationRecord {
    pub attestation_id: String,
    pub attester_id: String,
    pub attestation_type: AttestationType,
    pub evidence: Vec<u8>,
    pub policy: Vec<u8>,
    pub timestamp: u64,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AttestationType {
    BootIntegrity,
    RuntimeIntegrity,
    SoftwareInventory,
    Configuration,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustPolicy {
    pub policy_id: String,
    pub name: String,
    pub required_trust_level: TrustLevel,
    pub required_attestations: Vec<AttestationType>,
    pub allowed_platforms: Vec<String>,
    pub max_age_ms: u64,
}

pub struct AttestationManager {
    identities: Arc<Mutex<HashMap<String, DeviceIdentity>>>,
    policies: Arc<Mutex<HashMap<String, TrustPolicy>>>,
    ca_certificates: Arc<Mutex<Vec<Vec<u8>>>>,
    local_identity: Option<DeviceIdentity>,
}

impl AttestationManager {
    pub fn new() -> Self {
        Self {
            identities: Arc::new(Mutex::new(HashMap::new())),
            policies: Arc::new(Mutex::new(HashMap::new())),
            ca_certificates: Arc::new(Mutex::new(Vec::new())),
            local_identity: None,
        }
    }

    pub fn add_ca_certificate(&self, cert: Vec<u8>) {
        self.ca_certificates.lock().unwrap().push(cert);
    }

    pub fn register_identity(&self, identity: DeviceIdentity) {
        let mut identities = self.identities.lock().unwrap();
        identities.insert(identity.device_id.clone(), identity);
    }

    pub fn get_identity(&self, device_id: &str) -> Option<DeviceIdentity> {
        self.identities.lock().unwrap().get(device_id).cloned()
    }

    pub fn verify_trust(&self, device_id: &str, policy_id: &str) -> Result<TrustResult, String> {
        let identity = self.get_identity(device_id)
            .ok_or_else(|| "Device identity not found")?;

        let policies = self.policies.lock().unwrap();
        let policy = policies.get(policy_id)
            .ok_or_else(|| "Policy not found")?;

        let mut result = TrustResult {
            device_id: device_id.to_string(),
            policy_id: policy_id.to_string(),
            trust_level: identity.trust_level.clone(),
            passed: false,
            missing_attestations: Vec::new(),
            expired_attestations: Vec::new(),
            errors: Vec::new(),
        };

        if !trust_level_meets(&identity.trust_level, &policy.required_trust_level) {
            result.errors.push("Trust level insufficient".to_string());
        }

        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        for required in &policy.required_attestations {
            if let Some(attestation) = identity.attestations.iter().find(|a| {
                matches!(&a.attestation_type, required) && a.verified
            }) {
                if now - attestation.timestamp > policy.max_age_ms {
                    result.expired_attestations.push(required.clone());
                }
            } else {
                result.missing_attestations.push(required.clone());
            }
        }

        result.passed = result.missing_attestations.is_empty()
            && result.expired_attestations.is_empty()
            && result.errors.is_empty();

        Ok(result)
    }

    pub fn add_policy(&self, policy: TrustPolicy) {
        let mut policies = self.policies.lock().unwrap();
        policies.insert(policy.policy_id.clone(), policy);
    }

    pub fn set_local_identity(&mut self, identity: DeviceIdentity) {
        self.local_identity = Some(identity);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustResult {
    pub device_id: String,
    pub policy_id: String,
    pub trust_level: TrustLevel,
    pub passed: bool,
    pub missing_attestations: Vec<AttestationType>,
    pub expired_attestations: Vec<AttestationType>,
    pub errors: Vec<String>,
}

fn trust_level_meets(actual: &TrustLevel, required: &TrustLevel) -> bool {
    use TrustLevel::*;
    let actual_val = match actual {
        Untrusted => 0,
        Basic => 1,
        Hardware => 2,
        Verified => 3,
        Certified => 4,
    };
    let required_val = match required {
        Untrusted => 0,
        Basic => 1,
        Hardware => 2,
        Verified => 3,
        Certified => 4,
    };
    actual_val >= required_val
}