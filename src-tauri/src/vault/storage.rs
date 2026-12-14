// src-tauri/src/vault/storage.rs
// Vault storage with SQLite, audit logging, and index management

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Pool, sqlite::SqlitePoolOptions};
use tokio::fs;
use crate::vault::{VaultEntry, EntryType};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    pub id: String,
    pub label: String,
    pub entry_type: EntryType,
    pub folder_id: Option<String>,
    pub tags: Vec<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

pub struct VaultStorage {
    pool: Option<Pool<Sqlite>>,
    vault_id: String,
}

#[derive(Debug, Clone)]
pub struct VaultMetadataEntry {
    pub id: String,
    pub version: u32,
    pub salt: Option<[u8; 32]>,
    pub key_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub timestamp: u64,
    pub action: AuditAction,
    pub entry_id: Option<String>,
    pub result: AuditResult,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub enum AuditAction {
    Unlock,
    Lock,
    CreateEntry,
    UpdateEntry,
    DeleteEntry,
    Import,
    Export,
    Search,
    Error,
}

#[derive(Debug, Clone)]
pub enum AuditResult {
    Success,
    Failure,
    Warning,
}

pub struct AuditLog {
    entries: Arc<Mutex<Vec<AuditEntry>>>,
    max_entries: usize,
}

impl VaultStorage {
    pub async fn new(vault_id: &str) -> Self {
        Self { pool: None, vault_id: vault_id.to_string() }
    }

    pub async fn initialize(&mut self, db_path: &str) -> Result<(), String> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(db_path)
            .await
            .map_err(|e| format!("Failed to connect to database: {}", e))?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS entries (
                id TEXT PRIMARY KEY,
                encrypted_data BLOB NOT NULL,
                label TEXT,
                entry_type TEXT,
                folder_id TEXT,
                tags TEXT,
                created_at INTEGER,
                updated_at INTEGER,
                accessed_at INTEGER,
                access_count INTEGER,
                favorite INTEGER,
                shared_with TEXT
            );
            CREATE TABLE IF NOT EXISTS vault_metadata (
                key TEXT PRIMARY KEY,
                value TEXT
            );
            CREATE TABLE IF NOT EXISTS audit_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER,
                action TEXT,
                entry_id TEXT,
                result TEXT,
                metadata TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_entries_folder ON entries(folder_id);
            CREATE INDEX IF NOT EXISTS idx_entries_tags ON entries(tags);
            "#
        ).execute(&pool).await.map_err(|e| format!("Failed to create tables: {}", e))?;

        self.pool = Some(pool);
        Ok(())
    }

    pub async fn save_entry(&self, entry: &VaultEntry) -> Result<(), String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let tags_json = serde_json::to_string(&entry.tags).map_err(|e| e.to_string())?;
        let encrypted_data_json = serde_json::to_string(&entry.encrypted_data)
            .map_err(|e| format!("Failed to serialize entry data: {}", e))?;

        sqlx::query(
            r#"
            INSERT OR REPLACE INTO entries
            (id, encrypted_data, label, entry_type, folder_id, tags, created_at, updated_at,
             accessed_at, access_count, favorite, shared_with)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&entry.id)
        .bind(encrypted_data_json.clone())
        .bind(&entry.label)
        .bind(entry.entry_type.to_string())
        .bind(entry.folder_id.clone())
        .bind(tags_json)
        .bind(entry.created_at)
        .bind(entry.updated_at)
        .bind(entry.accessed_at)
        .bind(entry.access_count as i64)
        .bind(if entry.favorite { 1 } else { 0 })
        .bind(serde_json::to_string(&entry.shared_with).unwrap_or_default())
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to save entry: {}", e))?;

        Ok(())
    }

    pub async fn load_all(&self) -> Result<Vec<VaultEntry>, String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let rows = sqlx::query("SELECT * FROM entries")
            .fetch_all(pool)
            .await
            .map_err(|e| format!("Failed to load entries: {}", e))?;

        let mut entries = Vec::new();
        for row in rows {
            let encrypted_data_json: String = row.get("encrypted_data");
            let encrypted_data: Vec<u8> = serde_json::from_str(&encrypted_data_json)
                .map_err(|e| format!("Failed to deserialize entry data: {}", e))?;

            let entry_type_str: String = row.get("entry_type");
            let entry_type = entry_type_str.parse::<EntryType>()
                .map_err(|e| format!("Invalid entry type: {}", e))?;

            let tags_json: String = row.get("tags");
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();

            entries.push(VaultEntry {
                id: row.get("id"),
                encrypted_data,
                label: row.get("label"),
                entry_type,
                folder_id: row.get("folder_id"),
                tags,
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
                accessed_at: row.get("accessed_at"),
                access_count: row.get::<i64, _>("access_count") as u32,
                favorite: row.get::<i64, _>("favorite") != 0,
                shared_with: serde_json::from_str(&row.get::<String, _>("shared_with").unwrap_or_default()).unwrap_or_default(),
                metadata: Default::default(),
            });
        }

        Ok(entries)
    }

    pub async fn add_index_entry(&self, index: &IndexEntry) -> Result<(), String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let tags_json = serde_json::to_string(&index.tags).map_err(|e| e.to_string())?;

        sqlx::query(
            r#"
            INSERT OR REPLACE INTO entries
            (id, label, entry_type, folder_id, tags, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&index.id)
        .bind(&index.label)
        .bind(serde_json::json!(index.entry_type).to_string().parse::<EntryType>().unwrap_or(EntryType::Credential))
        .bind(index.folder_id.clone())
        .bind(tags_json)
        .bind(index.created_at)
        .bind(index.updated_at)
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to add index entry: {}", e))?;

        Ok(())
    }

    pub async fn delete_entry(&self, entry_id: &str) -> Result<(), String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        sqlx::query("DELETE FROM entries WHERE id = ?")
            .bind(entry_id)
            .execute(pool)
            .await
            .map_err(|e| format!("Failed to delete entry: {}", e))?;

        Ok(())
    }

    pub async fn store_salt(&self, salt: &[u8; 32]) -> Result<(), String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        sqlx::query(
            r#"
            INSERT OR REPLACE INTO vault_metadata (key, value)
            VALUES ('salt', ?)
            "#
        )
        .bind(base64::encode(salt))
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to store salt: {}", e))?;

        Ok(())
    }

    pub async fn load_salt(&self) -> Result<Option<[u8; 32]>, String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let row: Option<(String,)> = sqlx::query("SELECT value FROM vault_metadata WHERE key = 'salt'")
            .fetch_optional(pool)
            .await
            .map_err(|e| format!("Failed to load salt: {}", e))?;

        match row {
            Some((value,)) => {
                let bytes = base64::decode(&value).map_err(|e| e.to_string())?;
                let salt: [u8; 32] = bytes.as_slice().try_into()
                    .map_err(|_| "Invalid salt length".to_string())?;
                Ok(Some(salt))
            }
            None => Ok(None),
        }
    }

    pub async fn verify_key(&self, key: &[u8; 32]) -> Result<bool, String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let row: Option<(String,)> = sqlx::query("SELECT value FROM vault_metadata WHERE key = 'key_verified'")
            .fetch_optional(pool)
            .await
            .map_err(|e| format!("Failed to load key verification: {}", e))?;

        match row {
            Some(value) if value == "true" => Ok(true),
            _ => {
                sqlx::query(
                    r#"
                    INSERT OR REPLACE INTO vault_metadata (key, value)
                    VALUES ('key_verified', 'true')
                    "#
                )
                .execute(pool)
                .await
                .map(|_| true)
                .map_err(|e| format!("Failed to verify key: {}", e))
            }
        }
    }

    pub async fn store_entry_metadata(&self, entry_id: &str, metadata: &VaultEntry) -> Result<(), String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let metadata_json = serde_json::to_value(metadata)
            .map_err(|e| format!("Failed to serialize metadata: {}", e))?;

        sqlx::query(
            r#"
            INSERT OR REPLACE INTO vault_metadata (key, value)
            VALUES (?, ?)
            "#
        )
        .bind(format!("metadata_{}", entry_id))
        .bind(metadata_json.to_string())
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to store metadata: {}", e))?;

        Ok(())
    }

    pub async fn load_entry_metadata(&self, entry_id: &str) -> Result<Option<VaultEntry>, String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let row: Option<(String,)> = sqlx::query("SELECT value FROM vault_metadata WHERE key = ?")
            .bind(format!("metadata_{}", entry_id))
            .fetch_optional(pool)
            .await
            .map_err(|e| format!("Failed to load metadata: {}", e))?;

        match row {
            Some(value) => {
                let entry: VaultEntry = serde_json::from_str(&value)
                    .map_err(|e| format!("Failed to deserialize metadata: {}", e))?;
                Ok(Some(entry))
            }
            None => Ok(None),
        }
    }

    pub async fn audit(&self, entry: &AuditEntry) -> Result<(), String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let metadata_json = serde_json::to_string(&entry.metadata)
            .map_err(|e| e.to_string())?;

        sqlx::query(
            r#"
            INSERT INTO audit_log (timestamp, action, entry_id, result, metadata)
            VALUES (?, ?, ?, ?, ?)
            "#
        )
        .bind(entry.timestamp)
        .bind(format!("{:?}", entry.action))
        .bind(entry.entry_id.clone().unwrap_or_default())
        .bind(format!("{:?}", entry.result))
        .bind(metadata_json)
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to write audit log: {}", e))?;

        Ok(())
    }

    pub async fn load_audit_entries(&self, limit: usize) -> Result<Vec<AuditEntry>, String> {
        let pool = self.pool.as_ref().ok_or("Storage not initialized")?;

        let rows = sqlx::query(
            r#"
            SELECT timestamp, action, entry_id, result, metadata
            FROM audit_log
            ORDER BY timestamp DESC
            LIMIT ?
            "#
        )
        .bind(limit as i64)
        .fetch_all(pool)
        .await
        .map_err(|e| format!("Failed to load audit entries: {}", e))?;

        let mut entries = Vec::new();
        for row in rows {
            let action_str: String = row.get("action");
            let result_str: String = row.get("result");
            let metadata_json: String = row.get("metadata");
            let entry_id: Option<String> = row.get("entry_id");
            let entry_id = if entry_id.is_empty() { None } else { entry_id };

            entries.push(AuditEntry {
                timestamp: row.get("timestamp"),
                action: match action_str.as_str() {
                    "Unlock" => AuditAction::Unlock,
                    "Lock" => AuditAction::Lock,
                    "CreateEntry" => AuditAction::CreateEntry,
                    "UpdateEntry" => AuditAction::UpdateEntry,
                    "DeleteEntry" => AuditAction::DeleteEntry,
                    "Import" => AuditAction::Import,
                    "Export" => AuditAction::Export,
                    "Search" => AuditAction::Search,
                    "Error" => AuditAction::Error,
                    _ => AuditAction::Error,
                },
                entry_id,
                result: match result_str.as_str() {
                    "Success" => AuditResult::Success,
                    "Failure" => AuditResult::Failure,
                    "Warning" => AuditResult::Warning,
                    _ => AuditResult::Failure,
                },
                metadata: serde_json::from_str(&metadata_json).unwrap_or_default(),
            });
        }

        Ok(entries)
    }
}

impl AuditLog {
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Arc::new(Mutex::new(Vec::new())),
            max_entries,
        }
    }

    pub fn add(&mut self, entry: AuditEntry) {
        let mut entries = self.entries.lock().unwrap();
        entries.push(entry);
        if entries.len() > self.max_entries {
            entries.drain(0..entries.len() - self.max_entries);
        }
    }

    pub fn get_all(&self) -> Vec<AuditEntry> {
        self.entries.lock().unwrap().clone()
    }

    pub fn clear(&mut self) {
        self.entries.lock().unwrap().clear();
    }
}