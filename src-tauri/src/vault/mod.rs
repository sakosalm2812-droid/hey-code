// src-tauri/src/vault/mod.rs
// Secure Vault: Argon2id key derivation, ChaCha20-Poly1305 encryption, TOTP, breach monitoring, TPM

pub mod crypto;
pub mod storage;
pub mod totp;
pub mod breach;
pub mod tpm;
pub mod import_export;
pub mod clipboard;
pub mod secrets;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultEntry {
    pub id: String,
    pub entry_type: EntryType,
    pub label: String,
    pub encrypted_data: Vec<u8>,
    pub metadata: VaultMetadata,
    pub tags: Vec<String>,
    pub created_at: u64,
    pub updated_at: u64,
    pub accessed_at: u64,
    pub access_count: u32,
    pub favorite: bool,
    pub shared_with: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum EntryType {
    Credential,
    ApiKey,
    SshKey,
    Certificate,
    CryptoWallet,
    SecureNote,
    Document,
    LicenseKey,
    DatabaseConnection,
    ServerCredentials,
}

impl std::fmt::Display for EntryType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EntryType::Credential => write!(f, "credential"),
            EntryType::ApiKey => write!(f, "api_key"),
            EntryType::SshKey => write!(f, "ssh_key"),
            EntryType::Certificate => write!(f, "certificate"),
            EntryType::CryptoWallet => write!(f, "crypto_wallet"),
            EntryType::SecureNote => write!(f, "secure_note"),
            EntryType::Document => write!(f, "document"),
            EntryType::LicenseKey => write!(f, "license_key"),
            EntryType::DatabaseConnection => write!(f, "database_connection"),
            EntryType::ServerCredentials => write!(f, "server_credentials"),
        }
    }
}

impl std::str::FromStr for EntryType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "credential" | "Credential" => Ok(EntryType::Credential),
            "api_key" | "ApiKey" => Ok(EntryType::ApiKey),
            "ssh_key" | "SshKey" => Ok(EntryType::SshKey),
            "certificate" | "Certificate" => Ok(EntryType::Certificate),
            "crypto_wallet" | "CryptoWallet" => Ok(EntryType::CryptoWallet),
            "secure_note" | "SecureNote" => Ok(EntryType::SecureNote),
            "document" | "Document" => Ok(EntryType::Document),
            "license_key" | "LicenseKey" => Ok(EntryType::LicenseKey),
            "database_connection" | "DatabaseConnection" => Ok(EntryType::DatabaseConnection),
            "server_credentials" | "ServerCredentials" => Ok(EntryType::ServerCredentials),
            _ => Err(format!("Unknown entry type: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VaultMetadata {
    pub username: Option<String>,
    pub url: Option<String>,
    pub totp_secret: Option<String>,
    pub custom_fields: HashMap<String, String>,
    pub expiration: Option<u64>,
    pub rotation_policy: Option<RotationPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RotationPolicy {
    Never,
    Days(u32),
    OnBreach,
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultEntryData {
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub public_key: Option<String>,
    pub passphrase: Option<String>,
    pub api_key: Option<String>,
    pub api_secret: Option<String>,
    pub seed_phrase: Option<String>,
    pub derivation_path: Option<String>,
    pub address: Option<String>,
    pub certificate_pem: Option<String>,
    pub private_key_pem: Option<String>,
    pub content: Option<String>,
    pub mime_type: Option<String>,
    pub custom: Option<HashMap<String, String>>,
}

impl Default for VaultEntryData {
    fn default() -> Self {
        Self {
            password: None,
            private_key: None,
            public_key: None,
            passphrase: None,
            api_key: None,
            api_secret: None,
            seed_phrase: None,
            derivation_path: None,
            address: None,
            certificate_pem: None,
            private_key_pem: None,
            content: None,
            mime_type: None,
            custom: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultConfig {
    pub vault_id: String,
    pub auto_lock_minutes: u32,
    pub biometric_enabled: bool,
    pub clipboard_clear_seconds: u32,
    pub password_generator: PasswordGeneratorConfig,
    pub breach_monitoring: bool,
    pub tpm_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordGeneratorConfig {
    pub length: u32,
    pub include_uppercase: bool,
    pub include_lowercase: bool,
    pub include_numbers: bool,
    pub include_symbols: bool,
    pub exclude_ambiguous: bool,
    pub passphrase: bool,
    pub word_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub path: Vec<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

pub struct VaultManager {
    pub config: VaultConfig,
    pub unlocked: bool,
    pub session_token: Option<String>,
    pub master_key: Option<[u8; 32]>,
    pub entries: Arc<Mutex<HashMap<String, VaultEntry>>>,
    pub folders: Arc<Mutex<HashMap<String, Folder>>>,
    pub crypto: crypto::VaultCrypto,
    pub storage: storage::VaultStorage,
    pub totp: totp::TotpManager,
    pub breach: breach::BreachMonitor,
    pub tpm: Option<tpm::TpmManager>,
    pub audit_log: storage::AuditLog,
    pub clipboard: clipboard::ClipboardManager,
    pub db_path: Option<String>,
    failed_attempts: u32,
    last_activity: u64,
}

impl VaultManager {
    pub fn new(config: VaultConfig) -> Self {
        let vault_id = config.vault_id.clone();
        let storage = storage::VaultStorage::new(&vault_id);
        let mut manager = Self {
            config,
            unlocked: false,
            session_token: None,
            master_key: None,
            entries: Arc::new(Mutex::new(HashMap::new())),
            folders: Arc::new(Mutex::new(HashMap::new())),
            crypto: crypto::VaultCrypto::new(),
            storage,
            totp: totp::TotpManager::new(),
            breach: breach::BreachMonitor::new(),
            tpm: None,
            audit_log: storage::AuditLog::new(10000),
            clipboard: clipboard::ClipboardManager::new(clipboard::ClipboardConfig::default()),
            db_path: None,
            failed_attempts: 0,
            last_activity: 0,
        };
        if manager.config.tpm_enabled {
            manager.tpm = Some(tpm::TpmManager::new());
        }
        manager
    }

    pub async fn unlock(&mut self, master_password: &str, use_biometric: bool, use_hardware_key: bool, db_path: &str) -> Result<crate::commands::VaultUnlockResponse, String> {
        let session_token = self.generate_session_token();
        if self.unlocked {
            if let Some(key) = self.master_key {
                return Ok(crate::commands::VaultUnlockResponse {
                    success: true, session_token: Some(session_token), vault_id: Some(self.config.vault_id.clone()),
                    entries_count: self.entries.lock().unwrap().len(), biometric_available: self.is_biometric_available(),
                    hardware_keys: self.get_hardware_keys().await,
                });
            }
        }

        // Initialize storage if needed
        if self.storage.pool.is_none() {
            self.storage.initialize(db_path).await?;
        }
        self.db_path = Some(db_path.to_string());

        let salt_result = self.storage.load_salt().await?;
        let key = if let Some(salt) = salt_result {
            self.crypto.derive_key_with_salt(master_password, &self.config.vault_id, &salt)
                .await.map_err(|e| { self.failed_attempts += 1; e })?
        } else {
            self.failed_attempts += 1;
            return Err("Vault not initialized. Please create vault first.".to_string());
        };

        self.storage.verify_key(&key).await.map_err(|e| { self.failed_attempts += 1; e })?;

        // Load existing entries from storage
        let loaded_entries = self.storage.load_all().await?;
        for entry in loaded_entries {
            self.entries.lock().unwrap().insert(entry.id.clone(), entry);
        }

        self.unlocked = true;
        self.master_key = Some(key);
        self.session_token = Some(session_token);
        self.failed_attempts = 0;
        self.last_activity = current_timestamp();

        // Log unlock
        let audit_entry = storage::AuditEntry {
            timestamp: current_timestamp(),
            action: storage::AuditAction::Unlock,
            entry_id: None,
            result: storage::AuditResult::Success,
            metadata: {
                let mut m = HashMap::new();
                m.insert("biometric".to_string(), use_biometric.to_string());
                m.insert("hardware_key".to_string(), use_hardware_key.to_string());
                m
            },
        };
        let _ = self.storage.audit(&audit_entry).await;

        Ok(crate::commands::VaultUnlockResponse {
            success: true,
            session_token: Some(session_token),
            vault_id: Some(self.config.vault_id.clone()),
            entries_count: self.entries.lock().unwrap().len(),
            biometric_available: self.is_biometric_available(),
            hardware_keys: self.get_hardware_keys().await,
        })
    }

    pub fn initialize_new_vault(&mut self, master_password: &str, db_path: &str) -> Result<crate::commands::VaultUnlockResponse, String> {
        use rand::RngCore;
        use rand::rngs::OsRng;

        let session_token = self.generate_session_token();
        let mut salt = [0u8; 32];
        OsRng.fill_bytes(&mut salt);

        let key = self.crypto.derive_key_with_salt(master_password, &self.config.vault_id, &salt)
            .await.map_err(|e| { self.failed_attempts += 1; e })?;

        // Initialize storage
        if self.storage.pool.is_none() {
            let db_path_owned = db_path.to_string();
            let vault_id = self.config.vault_id.clone();
            let rt = tokio::runtime::Runtime::new()
                .map_err(|e| format!("Failed to create tokio runtime: {}", e))?;
            rt.block_on(async {
                self.storage.initialize(&db_path_owned).await
            }).map_err(|e| format!("Storage initialization failed: {}", e))?;
        }
        self.db_path = Some(db_path.to_string());

        self.storage.store_salt(&salt).await.map_err(|e| { self.failed_attempts += 1; e })?;

        self.unlocked = true;
        self.master_key = Some(key);
        self.session_token = Some(session_token);
        self.failed_attempts = 0;
        self.last_activity = current_timestamp();

        // Log initialization
        let audit_entry = storage::AuditEntry {
            timestamp: current_timestamp(),
            action: storage::AuditAction::Unlock,
            entry_id: None,
            result: storage::AuditResult::Success,
            metadata: {
                let mut m = HashMap::new();
                m.insert("initialized".to_string(), "true".to_string());
                m
            },
        };
        let _ = self.storage.audit(&audit_entry).await;

        Ok(crate::commands::VaultUnlockResponse {
            success: true,
            session_token: Some(session_token),
            vault_id: Some(self.config.vault_id.clone()),
            entries_count: 0,
            biometric_available: self.is_biometric_available(),
            hardware_keys: self.get_hardware_keys().await,
        })
    }

    pub async fn lock(&mut self, wipe_memory: bool) -> Result<(), String> {
        // Log lock
        if let Some(key) = self.master_key {
            let audit_entry = storage::AuditEntry {
                timestamp: current_timestamp(),
                action: storage::AuditAction::Lock,
                entry_id: None,
                result: storage::AuditResult::Success,
                metadata: {
                    let mut m = HashMap::new();
                    m.insert("wipe_memory".to_string(), wipe_memory.to_string());
                    m
                },
            };
            let _ = self.storage.audit(&audit_entry).await;
        }

        self.unlocked = false;
        if wipe_memory {
            if let Some(ref mut key) = self.master_key {
                key.iter_mut().for_each(|b| *b = 0);
            }
            self.master_key = None;
        }
        self.session_token = None;
        self.entries.lock().unwrap().clear();
        Ok(())
    }

    fn verify_session(&self, token: &str) -> bool {
        self.session_token.as_ref() == Some(&token.to_string()) && self.unlocked
    }

    fn is_biometric_available(&self) -> bool {
        cfg!(target_os = "macos") || cfg!(target_os = "ios") || cfg!(target_os = "android")
    }

    async fn get_hardware_keys(&self) -> Vec<String> {
        if let Some(tpm) = &self.tpm {
            tpm.list_keys().await.unwrap_or_default()
        } else { vec![] }
    }

    fn generate_session_token(&self) -> String {
        format!("vault_{}", uuid::Uuid::new_v4())
    }
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}
