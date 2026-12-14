// src-tauri/src/mesh/handoff.rs
// Handoff protocol: Prepare → Transfer → Resume → Confirm

use std::time::{SystemTime, UNIX_EPOCH};
use std::sync::{Arc, Mutex};
use serde::{Serialize, Deserialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffState {
    pub task_id: String,
    pub from_device: String,
    pub to_device: String,
    pub progress: f32,
    pub content: Option<serde_json::Value>,
    pub status: HandoffStatus,
    pub started_at: u64,
    pub last_update: u64,
    pub expected_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HandoffStatus {
    Preparing,
    Transferring,
    Resuming,
    Confirming,
    Complete,
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffPrepare {
    pub task_id: String,
    pub from_device: String,
    pub to_device: String,
    pub content_type: String,
    pub estimated_size_kb: u64,
    pub expected_duration_ms: u64,
    pub encryption_key: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffTransfer {
    pub task_id: String,
    pub chunk_index: u32,
    pub total_chunks: u32,
    pub data: Vec<u8>,
    pub is_last: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffResume {
    pub task_id: String,
    pub device_id: String,
    pub content: serde_json::Value,
    pub context: serde_json::Value,
    pub agent_state: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffConfirm {
    pub task_id: String,
    pub device_id: String,
    pub success: bool,
    pub message: Option<String>,
}

pub struct HandoffManager {
    active_handoffs: Arc<Mutex<HashMap<String, HandoffState>>>,
    pending_prepares: Arc<Mutex<HashMap<String, HandoffPrepare>>>,
    chunk_buffers: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl HandoffManager {
    pub fn new() -> Self {
        Self {
            active_handoffs: Arc::new(Mutex::new(HashMap::new())),
            pending_prepares: Arc::new(Mutex::new(HashMap::new())),
            chunk_buffers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn start_handoff(&self, prepare: HandoffPrepare) -> Result<String, String> {
        let task_id = prepare.task_id.clone();

        let state = HandoffState {
            task_id: task_id.clone(),
            from_device: prepare.from_device.clone(),
            to_device: prepare.to_device.clone(),
            progress: 0.0,
            content: None,
            status: HandoffStatus::Preparing,
            started_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
            last_update: 0,
            expected_duration_ms: prepare.expected_duration_ms,
        };

        let mut handoffs = self.active_handoffs.lock().unwrap();
        handoffs.insert(task_id.clone(), state);

        let mut prepares = self.pending_prepares.lock().unwrap();
        prepares.insert(task_id.clone(), prepare);

        Ok(task_id)
    }

    pub fn prepare_transfer(&self, task_id: &str) -> Result<HandoffPrepare, String> {
        let prepares = self.pending_prepares.lock().unwrap();
        prepares.get(task_id)
            .cloned()
            .ok_or_else(|| "Task not found".to_string())
    }

    pub fn update_progress(&self, task_id: &str, progress: f32) -> Result<(), String> {
        let mut handoffs = self.active_handoffs.lock().unwrap();
        if let Some(state) = handoffs.get_mut(task_id) {
            state.progress = progress;
            state.last_update = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
        }
        Ok(())
    }

    pub fn complete_handoff(&self, task_id: &str) -> Result<(), String> {
        let mut handoffs = self.active_handoffs.lock().unwrap();
        if let Some(state) = handoffs.get_mut(task_id) {
            state.status = HandoffStatus::Complete;
            state.progress = 1.0;
            state.last_update = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
        }

        self.pending_prepares.lock().unwrap().remove(task_id);
        self.chunk_buffers.lock().unwrap().remove(task_id);

        Ok(())
    }

    pub fn get_handoff_state(&self, task_id: &str) -> Option<HandoffState> {
        self.active_handoffs.lock().unwrap().get(task_id).cloned()
    }

    pub fn cancel_handoff(&self, task_id: &str) -> Result<(), String> {
        let mut handoffs = self.active_handoffs.lock().unwrap();
        if let Some(state) = handoffs.get_mut(task_id) {
            state.status = HandoffStatus::Cancelled;
        }

        self.pending_prepares.lock().unwrap().remove(task_id);
        self.chunk_buffers.lock().unwrap().remove(task_id);

        Ok(())
    }
}