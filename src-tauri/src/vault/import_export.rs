// src-tauri/src/vault/import_export.rs
// Import/Export functionality for various password manager formats

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use crate::vault::{VaultEntry, EntryType, VaultMetadata, VaultEntryData, VaultConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportFormat {
    Bitwarden,
    OnePassword,
    KeePass,
    CSV,
    JSON,
    HEY,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormat {
    Bitwarden,
    OnePassword,
    KeePass,
    CSV,
    JSON,
    HEY,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub data: String,
    pub entries_count: usize,
}

// Bitwarden JSON export format
#[derive(Debug, Deserialize)]
struct BitwardenExport {
    items: Vec<BitwardenItem>,
}

#[derive(Debug, Deserialize)]
struct BitwardenItem {
    id: String,
    #[serde(rename = "type")]
    item_type: u32,
    name: String,
    notes: Option<String>,
    favorite: bool,
    login: Option<BitwardenLogin>,
    card: Option<BitwardenCard>,
    identity: Option<BitwardenIdentity>,
    secure_note: Option<BitwardenSecureNote>,
    fields: Option<Vec<BitwardenField>>,
    reprompt: Option<u32>,
    collection_ids: Option<Vec<String>>,
    organization_id: Option<String>,
    folder_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenLogin {
    uris: Option<Vec<BitwardenUri>>,
    username: Option<String>,
    password: Option<String>,
    totp: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenUri {
    uri: String,
    #[serde(rename = "match")]
    match_type: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct BitwardenCard {
    cardholder_name: Option<String>,
    brand: Option<String>,
    number: Option<String>,
    exp_month: Option<String>,
    exp_year: Option<String>,
    code: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenIdentity {
    title: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    address1: Option<String>,
    address2: Option<String>,
    city: Option<String>,
    state: Option<String>,
    postal_code: Option<String>,
    country: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenSecureNote {
    #[serde(rename = "type")]
    note_type: u32,
}

#[derive(Debug, Deserialize)]
struct BitwardenField {
    name: String,
    value: String,
    #[serde(rename = "type")]
    field_type: u32,
}

// 1Password format
#[derive(Debug, Deserialize)]
struct OnePasswordExport {
    items: Vec<OnePasswordItem>,
}

#[derive(Debug, Deserialize)]
struct OnePasswordItem {
    uuid: String,
    category: String,
    title: String,
    notes: Option<String>,
    favorite: bool,
    tags: Option<Vec<String>>,
    created_at: String,
    updated_at: String,
    fields: Vec<OnePasswordField>,
}

#[derive(Debug, Deserialize)]
struct OnePasswordField {
    id: String,
    label: String,
    value: serde_json::Value,
    #[serde(rename = "type")]
    field_type: String,
}

// KeePass format (simplified)
#[derive(Debug, Deserialize)]
struct KeePassExport {
    groups: Vec<KeePassGroup>,
}

#[derive(Debug, Deserialize)]
struct KeePassGroup {
    name: String,
    entries: Vec<KeePassEntry>,
}

#[derive(Debug, Deserialize)]
struct KeePassEntry {
    uuid: String,
    title: String,
    username: Option<String>,
    password: Option<String>,
    url: Option<String>,
    notes: Option<String>,
    creation_time: String,
    last_modification_time: String,
    tags: Option<Vec<String>>,
}

// CSV import
#[derive(Debug, Deserialize)]
struct CsvRecord {
    #[serde(rename = "folder")]
    folder: Option<String>,
    #[serde(rename = "type")]
    entry_type: Option<String>,
    name: Option<String>,
    notes: Option<String>,
    fields: Option<String>,
}

pub async fn import_from_format(
    format: ImportFormat,
    data: &str,
    vault_config: &VaultConfig,
) -> Result<ImportResult, String> {
    match format {
        ImportFormat::Bitwarden => import_bitwarden(data).await,
        ImportFormat::OnePassword => import_1password(data).await,
        ImportFormat::KeePass => import_keepass(data).await,
        ImportFormat::CSV => import_csv(data).await,
        ImportFormat::JSON => import_json(data).await,
        ImportFormat::HEY => import_hey(data).await,
    }
}

async fn import_bitwarden(data: &str) -> Result<ImportResult, String> {
    let export: BitwardenExport = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse Bitwarden JSON: {}", e))?;

    let mut result = ImportResult {
        imported: 0,
        skipped: 0,
        errors: Vec::new(),
    };

    for item in export.items {
        match convert_bitwarden_item(item) {
            Ok(_) => result.imported += 1,
            Err(e) => {
                result.errors.push(e);
                result.skipped += 1;
            }
        }
    }

    Ok(result)
}

fn convert_bitwarden_item(item: BitwardenItem) -> Result<VaultEntry, String> {
    let entry_type = match item.item_type {
        1 => EntryType::Credential,
        2 => EntryType::SecureNote,
        3 => EntryType::Credential,
        _ => EntryType::Credential,
    };

    let mut metadata = VaultMetadata::default();
    let mut custom_fields = HashMap::new();

    if let Some(login) = item.login {
        if let Some(username) = login.username {
            metadata.username = Some(username);
        }
        if let Some(uris) = login.uris {
            if let Some(first) = uris.first() {
                metadata.url = Some(first.uri.clone());
            }
        }
        if let Some(totp) = login.totp {
            metadata.totp_secret = Some(totp);
        }
    }

    if let Some(fields) = item.fields {
        for field in fields {
            custom_fields.insert(field.name, field.value);
        }
    }

    let entry_data = VaultEntryData {
        password: item.login.and_then(|l| l.password),
        content: item.notes,
        custom: Some(custom_fields),
        ..Default::default()
    };

    let now = current_timestamp();
    Ok(VaultEntry {
        id: item.id,
        entry_type,
        label: item.name,
        encrypted_data: serde_json::to_vec(&entry_data).unwrap_or_default(),
        metadata,
        tags: item.collection_ids.unwrap_or_default(),
        created_at: now,
        updated_at: now,
        accessed_at: now,
        access_count: 0,
        favorite: item.favorite,
        shared_with: Vec::new(),
    })
}

async fn import_1password(data: &str) -> Result<ImportResult, String> {
    let export: OnePasswordExport = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse 1Password JSON: {}", e))?;

    let mut result = ImportResult {
        imported: 0,
        skipped: 0,
        errors: Vec::new(),
    };

    for item in export.items {
        match convert_1password_item(item) {
            Ok(_) => result.imported += 1,
            Err(e) => {
                result.errors.push(e);
                result.skipped += 1;
            }
        }
    }

    Ok(result)
}

fn convert_1password_item(item: OnePasswordItem) -> Result<VaultEntry, String> {
    let entry_type = match item.category.as_str() {
        "login" => EntryType::Credential,
        "note" => EntryType::SecureNote,
        "password" => EntryType::Credential,
        _ => EntryType::Credential,
    };

    let mut metadata = VaultMetadata::default();
    let mut custom_fields = HashMap::new();

    for field in item.fields {
        match field.label.to_lowercase().as_str() {
            "username" | "email" => {
                metadata.username = Some(field.value.as_str().unwrap_or_default().to_string());
            }
            "url" | "website" => {
                metadata.url = Some(field.value.as_str().unwrap_or_default().to_string());
            }
            "totp" | "otp" => {
                metadata.totp_secret = Some(field.value.as_str().unwrap_or_default().to_string());
            }
            _ => {
                custom_fields.insert(field.label, field.value.as_str().unwrap_or_default().to_string());
            }
        }
    }

    let entry_data = VaultEntryData {
        password: item.fields.iter()
            .find(|f| f.label.to_lowercase() == "password")
            .and_then(|f| f.value.as_str().map(|s| s.to_string())),
        content: item.notes,
        custom: Some(custom_fields),
        ..Default::default()
    };

    let now = current_timestamp();
    Ok(VaultEntry {
        id: item.uuid,
        entry_type,
        label: item.title,
        encrypted_data: serde_json::to_vec(&entry_data).unwrap_or_default(),
        metadata,
        tags: item.tags.unwrap_or_default(),
        created_at: now,
        updated_at: now,
        accessed_at: now,
        access_count: 0,
        favorite: item.favorite,
        shared_with: Vec::new(),
    })
}

async fn import_keepass(data: &str) -> Result<ImportResult, String> {
    let export: KeePassExport = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse KeePass JSON: {}", e))?;

    let mut result = ImportResult {
        imported: 0,
        skipped: 0,
        errors: Vec::new(),
    };

    for group in export.groups {
        for entry in group.entries {
            match convert_keepass_entry(entry, &group.name) {
                Ok(_) => result.imported += 1,
                Err(e) => {
                    result.errors.push(e);
                    result.skipped += 1;
                }
            }
        }
    }

    Ok(result)
}

fn convert_keepass_entry(entry: KeePassEntry, group_name: &str) -> Result<VaultEntry, String> {
    let mut metadata = VaultMetadata::default();
    let mut custom_fields = HashMap::new();
    let mut tags = Vec::new();

    if let Some(url) = entry.url {
        metadata.url = Some(url);
    }

    if let Some(entry_tags) = entry.tags {
        tags.extend(entry_tags);
    }
    tags.push(group_name.to_string());

    let entry_data = VaultEntryData {
        username: entry.username,
        password: entry.password,
        content: entry.notes,
        custom: Some(custom_fields),
        ..Default::default()
    };

    let now = current_timestamp();
    Ok(VaultEntry {
        id: entry.uuid,
        entry_type: EntryType::Credential,
        label: entry.title,
        encrypted_data: serde_json::to_vec(&entry_data).unwrap_or_default(),
        metadata,
        tags,
        created_at: now,
        updated_at: now,
        accessed_at: now,
        access_count: 0,
        favorite: false,
        shared_with: Vec::new(),
    })
}

async fn import_csv(data: &str) -> Result<ImportResult, String> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(data.as_bytes());

    let mut result = ImportResult {
        imported: 0,
        skipped: 0,
        errors: Vec::new(),
    };

    for record in reader.deserialize() {
        let record: CsvRecord = match record {
            Ok(r) => r,
            Err(e) => {
                result.errors.push(format!("CSV parse error: {}", e));
                result.skipped += 1;
                continue;
            }
        };

        match convert_csv_record(record) {
            Ok(_) => result.imported += 1,
            Err(e) => {
                result.errors.push(e);
                result.skipped += 1;
            }
        }
    }

    Ok(result)
}

fn convert_csv_record(record: CsvRecord) -> Result<VaultEntry, String> {
    let mut metadata = VaultMetadata::default();
    let mut custom_fields = HashMap::new();
    let mut tags = Vec::new();

    if let Some(folder) = record.folder {
        if !folder.is_empty() {
            tags.push(folder);
        }
    }

    if let Some(fields_str) = record.fields {
        for line in fields_str.lines() {
            if let Some((key, value)) = line.split_once(':') {
                custom_fields.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }

    let entry_type = record.entry_type
        .and_then(|t| t.parse::<EntryType>().ok())
        .unwrap_or(EntryType::Credential);

    let entry_data = VaultEntryData {
        password: custom_fields.get("password").cloned(),
        content: record.notes,
        custom: Some(custom_fields),
        ..Default::default()
    };

    let now = current_timestamp();
    Ok(VaultEntry {
        id: uuid::Uuid::new_v4().to_string(),
        entry_type,
        label: record.name.unwrap_or_else(|| "Imported Entry".to_string()),
        encrypted_data: serde_json::to_vec(&entry_data).unwrap_or_default(),
        metadata,
        tags,
        created_at: now,
        updated_at: now,
        accessed_at: now,
        access_count: 0,
        favorite: false,
        shared_with: Vec::new(),
    })
}

async fn import_json(data: &str) -> Result<ImportResult, String> {
    let entries: Vec<VaultEntry> = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse JSON: {}", e))?;

    Ok(ImportResult {
        imported: entries.len(),
        skipped: 0,
        errors: Vec::new(),
    })
}

async fn import_hey(data: &str) -> Result<ImportResult, String> {
    // HEY native format - encrypted entries
    let entries: Vec<VaultEntry> = serde_json::from_str(data)
        .map_err(|e| format!("Failed to parse HEY JSON: {}", e))?;

    Ok(ImportResult {
        imported: entries.len(),
        skipped: 0,
        errors: Vec::new(),
    })
}

pub async fn export_to_format(
    format: ExportFormat,
    entries: &[VaultEntry],
    vault_config: &VaultConfig,
) -> Result<ExportResult, String> {
    match format {
        ExportFormat::Bitwarden => export_bitwarden(entries).await,
        ExportFormat::OnePassword => export_1password(entries).await,
        ExportFormat::KeePass => export_keepass(entries).await,
        ExportFormat::CSV => export_csv(entries).await,
        ExportFormat::JSON => export_json(entries).await,
        ExportFormat::HEY => export_hey(entries).await,
    }
}

async fn export_bitwarden(entries: &[VaultEntry]) -> Result<ExportResult, String> {
    let mut bw_items = Vec::new();

    for entry in entries {
        let bw_item = BitwardenExportItem {
            id: entry.id.clone(),
            item_type: match entry.entry_type {
                EntryType::Credential => 1,
                EntryType::SecureNote => 2,
                _ => 1,
            },
            name: entry.label.clone(),
            notes: entry.metadata.custom_fields.get("content").cloned(),
            favorite: entry.favorite,
            login: Some(BitwardenExportLogin {
                uris: entry.metadata.url.as_ref().map(|u| vec![BitwardenExportUri { uri: u.clone(), match_type: None }]),
                username: entry.metadata.username.clone(),
                password: None, // Not exported in plain text
                totp: entry.metadata.totp_secret.clone(),
            }),
            folder_id: entry.tags.first().cloned(),
        };
        bw_items.push(bw_item);
    }

    let export = BitwardenExportFull { items: bw_items };
    let data = serde_json::to_string_pretty(&export)
        .map_err(|e| format!("Failed to serialize Bitwarden export: {}", e))?;

    Ok(ExportResult {
        data,
        entries_count: entries.len(),
    })
}

// Simplified export types
#[derive(Serialize)]
struct BitwardenExportFull {
    items: Vec<BitwardenExportItem>,
}

#[derive(Serialize)]
struct BitwardenExportItem {
    id: String,
    #[serde(rename = "type")]
    item_type: u32,
    name: String,
    notes: Option<String>,
    favorite: bool,
    login: Option<BitwardenExportLogin>,
    folder_id: Option<String>,
}

#[derive(Serialize)]
struct BitwardenExportLogin {
    uris: Option<Vec<BitwardenExportUri>>,
    username: Option<String>,
    password: Option<String>,
    totp: Option<String>,
}

#[derive(Serialize)]
struct BitwardenExportUri {
    uri: String,
    #[serde(rename = "match")]
    match_type: Option<u32>,
}

async fn export_1password(entries: &[VaultEntry]) -> Result<ExportResult, String> {
    let mut op_items = Vec::new();

    for entry in entries {
        let mut fields = Vec::new();

        if let Some(username) = &entry.metadata.username {
            fields.push(OnePasswordExportField {
                id: uuid::Uuid::new_v4().to_string(),
                label: "username".to_string(),
                value: serde_json::Value::String(username.clone()),
                field_type: "string".to_string(),
            });
        }
        if let Some(url) = &entry.metadata.url {
            fields.push(OnePasswordExportField {
                id: uuid::Uuid::new_v4().to_string(),
                label: "url".to_string(),
                value: serde_json::Value::String(url.clone()),
                field_type: "string".to_string(),
            });
        }
        if let Some(totp) = &entry.metadata.totp_secret {
            fields.push(OnePasswordExportField {
                id: uuid::Uuid::new_v4().to_string(),
                label: "totp".to_string(),
                value: serde_json::Value::String(totp.clone()),
                field_type: "string".to_string(),
            });
        }

        let op_item = OnePasswordExportItem {
            uuid: entry.id.clone(),
            category: match entry.entry_type {
                EntryType::Credential => "login".to_string(),
                EntryType::SecureNote => "note".to_string(),
                _ => "login".to_string(),
            },
            title: entry.label.clone(),
            notes: entry.metadata.custom_fields.get("content").cloned(),
            favorite: entry.favorite,
            tags: Some(entry.tags.clone()),
            created_at: entry.created_at.to_string(),
            updated_at: entry.updated_at.to_string(),
            fields,
        };
        op_items.push(op_item);
    }

    let export = OnePasswordExportFull { items: op_items };
    let data = serde_json::to_string_pretty(&export)
        .map_err(|e| format!("Failed to serialize 1Password export: {}", e))?;

    Ok(ExportResult {
        data,
        entries_count: entries.len(),
    })
}

#[derive(Serialize)]
struct OnePasswordExportFull {
    items: Vec<OnePasswordExportItem>,
}

#[derive(Serialize)]
struct OnePasswordExportItem {
    uuid: String,
    category: String,
    title: String,
    notes: Option<String>,
    favorite: bool,
    tags: Option<Vec<String>>,
    created_at: String,
    updated_at: String,
    fields: Vec<OnePasswordExportField>,
}

#[derive(Serialize)]
struct OnePasswordExportField {
    id: String,
    label: String,
    value: serde_json::Value,
    #[serde(rename = "type")]
    field_type: String,
}

async fn export_keepass(entries: &[VaultEntry]) -> Result<ExportResult, String> {
    let mut groups = HashMap::new();

    for entry in entries {
        let group_name = entry.tags.first().cloned().unwrap_or_else(|| "General".to_string());
        let group = groups.entry(group_name.clone()).or_insert_with(|| KeePassExportGroup {
            name: group_name.clone(),
            entries: Vec::new(),
        });

        group.entries.push(KeePassExportEntry {
            uuid: entry.id.clone(),
            title: entry.label.clone(),
            username: entry.metadata.username.clone(),
            password: None, // Not exported in plain text
            url: entry.metadata.url.clone(),
            notes: entry.metadata.custom_fields.get("content").cloned(),
            creation_time: entry.created_at.to_string(),
            last_modification_time: entry.updated_at.to_string(),
            tags: Some(entry.tags.clone()),
        });
    }

    let export = KeePassExportFull {
        groups: groups.into_values().collect(),
    };

    let data = serde_json::to_string_pretty(&export)
        .map_err(|e| format!("Failed to serialize KeePass export: {}", e))?;

    Ok(ExportResult {
        data,
        entries_count: entries.len(),
    })
}

#[derive(Serialize)]
struct KeePassExportFull {
    groups: Vec<KeePassExportGroup>,
}

#[derive(Serialize)]
struct KeePassExportGroup {
    name: String,
    entries: Vec<KeePassExportEntry>,
}

#[derive(Serialize)]
struct KeePassExportEntry {
    uuid: String,
    title: String,
    username: Option<String>,
    password: Option<String>,
    url: Option<String>,
    notes: Option<String>,
    creation_time: String,
    last_modification_time: String,
    tags: Option<Vec<String>>,
}

async fn export_csv(entries: &[VaultEntry]) -> Result<ExportResult, String> {
    let mut wtr = csv::WriterBuilder::new().from_writer(vec![]);

    wtr.write_record(&["folder", "type", "name", "notes", "fields"]).map_err(|e| e.to_string())?;

    for entry in entries {
        let mut fields_str = String::new();
        for (k, v) in &entry.metadata.custom_fields {
            fields_str.push_str(&format!("{}: {}\n", k, v));
        }
        if let Some(username) = &entry.metadata.username {
            fields_str.push_str(&format!("username: {}\n", username));
        }
        if let Some(url) = &entry.metadata.url {
            fields_str.push_str(&format!("url: {}\n", url));
        }

        wtr.write_record(&[
            entry.tags.first().unwrap_or(&String::new()),
            &entry.entry_type.to_string(),
            &entry.label,
            entry.metadata.custom_fields.get("content").unwrap_or(&String::new()),
            &fields_str,
        ]).map_err(|e| e.to_string())?;
    }

    wtr.flush().map_err(|e| e.to_string())?;
    let data = String::from_utf8(wtr.into_inner().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    Ok(ExportResult {
        data,
        entries_count: entries.len(),
    })
}

async fn export_json(entries: &[VaultEntry]) -> Result<ExportResult, String> {
    let data = serde_json::to_string_pretty(entries)
        .map_err(|e| format!("Failed to serialize JSON: {}", e))?;

    Ok(ExportResult {
        data,
        entries_count: entries.len(),
    })
}

async fn export_hey(entries: &[VaultEntry]) -> Result<ExportResult, String> {
    // HEY native encrypted format - export entries with encryption metadata
    let export_data = HeyExport {
        version: 1,
        exported_at: current_timestamp(),
        vault_id: "hey_vault_primary".to_string(),
        entries: entries.to_vec(),
    };

    let data = serde_json::to_string_pretty(&export_data)
        .map_err(|e| format!("Failed to serialize HEY export: {}", e))?;

    Ok(ExportResult {
        data,
        entries_count: entries.len(),
    })
}

#[derive(Serialize)]
struct HeyExport {
    version: u32,
    exported_at: u64,
    vault_id: String,
    entries: Vec<VaultEntry>,
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}