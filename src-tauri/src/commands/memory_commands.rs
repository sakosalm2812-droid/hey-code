// src-tauri/src/commands/memory_commands.rs
// Tauri commands for HEY System Tray memory operations

use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryAddRequest {
    pub key: String,
    pub value: serde_json::Value,
    pub tags: Vec<String>,
    pub ttl_ms: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryAddResponse {
    pub success: bool,
    pub key: String,
    pub stored_at: u64,
    pub ttl_ms: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGetRequest {
    pub key: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGetResponse {
    pub success: bool,
    pub key: String,
    pub value: serde_json::Value,
    pub stored_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySearchRequest {
    pub pattern: String,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySearchResponse {
    pub success: bool,
    pub results: Vec<MemorySearchResult>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySearchResult {
    pub key: String,
    pub value: serde_json::Value,
    pub stored_at: u64,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDeleteRequest {
    pub key: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDeleteResponse {
    pub success: bool,
    pub key: String,
    pub deleted: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryClearRequest {
    pub confirm: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryClearResponse {
    pub success: bool,
    pub cleared: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStatsRequest {}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStatsResponse {
    pub success: bool,
    pub total_entries: u64,
    pub memory_usage_bytes: u64,
    pub storage_available_bytes: u64,
    pub storage_total_bytes: u64,
}

#[tauri::command]
pub async fn memory_add(
    state: tauri::State<'_, tauri::Mutex<std::collections::HashMap<String, serde_json::Value>>>,
    request: MemoryAddRequest,
) -> Result<MemoryAddResponse, String> {
    let mut store = state.lock().unwrap();

    let stored_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;

    let _ttl = request.ttl_ms.map(|ttl| stored_at + ttl);

    store.insert(request.key.clone(), request.value.clone());

    Ok(MemoryAddResponse {
        success: true,
        key: request.key,
        stored_at,
        ttl_ms: request.ttl_ms,
    })
}

#[tauri::command]
pub async fn memory_get(
    state: tauri::State<'_, tauri::Mutex<std::collections::HashMap<String, serde_json::Value>>>,
    request: MemoryGetRequest,
) -> Result<MemoryGetResponse, String> {
    let store = state.lock().unwrap();

    let value = store.get(&request.key).cloned().unwrap_or(serde_json::Value::Null);

    Ok(MemoryGetResponse {
        success: true,
        key: request.key,
        value,
        stored_at: 0,
    })
}

#[tauri::command]
pub async fn memory_search(
    state: tauri::State<'_, tauri::Mutex<std::collections::HashMap<String, serde_json::Value>>>,
    request: MemorySearchRequest,
) -> Result<MemorySearchResponse, String> {
    let store = state.lock().unwrap();

    let mut results = Vec::new();

    for (key, value) in &*store {
        let json_str = serde_json::to_string(value).unwrap_or_default();
        if json_str.contains(&request.pattern) {
            results.push(MemorySearchResult {
                key: key.clone(),
                value: value.clone(),
                stored_at: 0,
                tags: vec![],
            });
        }
    }

    Ok(MemorySearchResponse { success: true, results })
}

#[tauri::command]
pub async fn memory_delete(
    state: tauri::State<'_, tauri::Mutex<std::collections::HashMap<String, serde_json::Value>>>,
    request: MemoryDeleteRequest,
) -> Result<MemoryDeleteResponse, String> {
    let mut store = state.lock().unwrap();

    let deleted = store.remove(&request.key).is_some();

    Ok(MemoryDeleteResponse {
        success: true,
        key: request.key,
        deleted,
    })
}

#[tauri::command]
pub async fn memory_clear(
    state: tauri::State<'_, tauri::Mutex<std::collections::HashMap<String, serde_json::Value>>>,
    request: MemoryClearRequest,
) -> Result<MemoryClearResponse, String> {
    let mut store = state.lock().unwrap();

    let count = store.len() as u64;
    store.clear();

    Ok(MemoryClearResponse {
        success: true,
        cleared: count,
    })
}

#[tauri::command]
pub async fn memory_stats(
    state: tauri::State<'_, tauri::Mutex<std::collections::HashMap<String, serde_json::Value>>>,
    _request: MemoryStatsRequest,
) -> Result<MemoryStatsResponse, String> {
    let store = state.lock().unwrap();

    let memory_usage: u64 = store
        .values()
        .map(|v| serde_json::to_string(v).map(|s| s.len() as u64).unwrap_or(0))
        .sum();

    Ok(MemoryStatsResponse {
        success: true,
        total_entries: store.len() as u64,
        memory_usage_bytes: memory_usage,
        storage_available_bytes: 1024 * 1024 * 1024,
        storage_total_bytes: 1024 * 1024 * 1024,
    })
}