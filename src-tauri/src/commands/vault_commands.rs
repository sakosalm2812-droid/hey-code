// src-tauri/src/commands/vault_commands.rs
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::State;

type VaultManagerRef = Arc<Mutex<crate::vault::VaultManager>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultState {
    pub vault_manager: VaultManagerRef,
    pub db_path: String,
}

#[derive(Debug, Deserialize)]
pub struct VaultUnlockRequest {
    pub master_password: String,
    pub biometric: Option<bool>,
    pub hardware_key: Option<bool>
}

#[derive(Debug, Serialize)]
pub struct VaultUnlockResponse {
    pub success: bool,
    pub session_token: Option<String>,
    pub vault_id: Option<String>,
    pub entries_count: usize,
    pub biometric_available: bool,
    pub hardware_keys: Vec<String>,
}

#[tauri::command]
pub async fn vault_unlock(request: VaultUnlockRequest, state: State<'_, VaultState>) -> Result<VaultUnlockResponse, String> {
    let mut manager = state.vault_manager.lock().unwrap();
    let result = manager.unlock(
        &request.master_password,
        request.biometric.unwrap_or(false),
        request.hardware_key.unwrap_or(false),
        &state.db_path,
    ).await?;
    Ok(result)
}

#[tauri::command]
pub async fn vault_lock(session_token: String, state: State<'_, VaultState>) -> Result<(), String> {
    let mut manager = state.vault_manager.lock().unwrap();
    manager.lock(true)
}

#[tauri::command]
pub async fn vault_get_status(state: State<'_, VaultState>) -> Result<serde_json::Value, String> {
    let manager = state.vault_manager.lock().unwrap();
    let entries = manager.entries.lock().unwrap();
    let total_size: u64 = entries.values().map(|e| e.encrypted_data.len() as u64).sum();
    Ok(serde_json::json!({
        "locked": !manager.unlocked,
        "entries_count": entries.len(),
        "total_size_bytes": total_size,
        "auto_lock_minutes": manager.config.auto_lock_minutes,
        "biometric_enabled": manager.config.biometric_enabled,
    }))
}

#[tauri::command]
pub async fn vault_generate_password(
    length: Option<u32>, include_uppercase: Option<bool>, include_lowercase: Option<bool>,
    include_numbers: Option<bool>, include_symbols: Option<bool>, exclude_ambiguous: Option<bool>,
    passphrase: Option<bool>, word_count: Option<u32>,
) -> Result<serde_json::Value, String> {
    let length = length.unwrap_or(16) as usize;
    let use_passphrase = passphrase.unwrap_or(false);

    let password = if use_passphrase {
        generate_passphrase(word_count.unwrap_or(4) as usize)
    } else {
        generate_random_password(length, include_uppercase.unwrap_or(true), include_lowercase.unwrap_or(true),
            include_numbers.unwrap_or(true), include_symbols.unwrap_or(true), exclude_ambiguous.unwrap_or(true))
    };
    let entropy = calculate_entropy(&password, use_passphrase);
    Ok(serde_json::json!({ "password": password, "entropy_bits": entropy }))
}

fn generate_random_password(length: usize, upper: bool, lower: bool, numbers: bool, symbols: bool, exclude_ambiguous: bool) -> String {
    let mut charset = String::new();
    let upper_chars = if exclude_ambiguous { "ABCDEFGHJKLMNPQRSTUVWXYZ" } else { "ABCDEFGHIJKLMNOPQRSTUVWXYZ" };
    let lower_chars = if exclude_ambiguous { "abcdefghijkmnpqrstuvwxyz" } else { "abcdefghijklmnopqrstuvwxyz" };
    let num_chars = if exclude_ambiguous { "23456789" } else { "0123456789" };
    let sym_chars = "!@#$%^&*";
    if upper { charset.push_str(upper_chars); }
    if lower { charset.push_str(lower_chars); }
    if numbers { charset.push_str(num_chars); }
    if symbols { charset.push_str(sym_chars); }
    if charset.is_empty() { charset = "abcdefghijklmnopqrstuvwxyz".to_string(); }
    let chars: Vec<char> = charset.chars().collect();
    (0..length).map(|_| chars[rand::random::<usize>() % chars.len()]).collect()
}

fn generate_passphrase(word_count: usize) -> String {
    const WORDS: &[&str] = &[
        "correct", "horse", "battery", "staple", "apple", "banana", "cherry", "delta",
        "echo", "foxtrot", "golf", "hotel", "india", "juliet", "kilo", "lima",
        "mike", "november", "oscar", "papa", "quebec", "romeo", "sierra", "tango",
        "uniform", "victor", "whiskey", "xray", "yankee", "zulu",
    ];
    (0..word_count).map(|_| WORDS[rand::random::<usize>() % WORDS.len()]).collect::<Vec<_>>().join("-")
}

fn calculate_entropy(password: &str, passphrase: bool) -> f64 {
    if passphrase { (password.split('-').count() as f64) * 11.0 }
    else {
        let mut charset_size = 0u32;
        if password.chars().any(|c| c.is_uppercase()) { charset_size += 26; }
        if password.chars().any(|c| c.is_lowercase()) { charset_size += 26; }
        if password.chars().any(|c| c.is_numeric()) { charset_size += 10; }
        if password.chars().any(|c| "!@#$%^&*".contains(c)) { charset_size += 8; }
        password.len() as f64 * (charset_size as f64).log2()
    }
}