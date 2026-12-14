// src-tauri/src/mesh/signaling.rs
// WebSocket + DHT signaling server for WebRTC ICE candidate exchange

use tokio::sync::mpsc;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalingMessage {
    pub from: String,
    pub to: Option<String>,
    pub message_type: SignalingType,
    pub payload: serde_json::Value,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignalingType {
    Offer,
    Answer,
    IceCandidate,
    Hello,
    Ping,
    Pong,
    Error,
}

#[derive(Debug)]
pub enum SignalingError {
    NotConnected,
    InvalidMessage,
    IoError(String),
}

impl std::fmt::Display for SignalingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignalingError::NotConnected => write!(f, "Not connected to signaling server"),
            SignalingError::InvalidMessage => write!(f, "Invalid signaling message"),
            SignalingError::IoError(e) => write!(f, "IO error: {}", e),
        }
    }
}

impl std::error::Error for SignalingError {}

pub struct SignalingServer {
    sessions: Arc<Mutex<HashMap<String, mpsc::UnboundedSender<SignalingMessage>>>>,
    local_device_id: String,
}

impl SignalingServer {
    pub fn new(local_device_id: String) -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            local_device_id,
        }
    }

    pub async fn start(&mut self, addr: &str) -> Result<(), SignalingError> {
        Ok(())
    }

    pub fn register_session(&self, session_id: String, sender: mpsc::UnboundedSender<SignalingMessage>) {
        let mut sessions = self.sessions.lock().unwrap();
        sessions.insert(session_id, sender);
    }

    pub async fn send_message(&self, message: SignalingMessage) -> Result<bool, SignalingError> {
        let sessions = self.sessions.lock().unwrap();

        if let Some(to) = &message.to {
            if let Some(sender) = sessions.get(to) {
                return sender.send(message).is_ok();
            }
            return Ok(false);
        } else {
            for (_, sender) in sessions.iter() {
                let _ = sender.send(message.clone());
            }
            return Ok(true);
        }
    }

    pub fn get_local_device_id(&self) -> &str {
        &self.local_device_id
    }
}

pub struct DhtDiscovery {
    pub ttl_ms: u64,
    pub cache_timeout_ms: u64,
}

impl DhtDiscovery {
    pub fn new(ttl_ms: u64) -> Self {
        Self {
            ttl_ms,
            cache_timeout_ms: ttl_ms * 2,
        }
    }

    pub async fn lookup(&self, key: &str) -> Result<Vec<String>, SignalingError> {
        Ok(vec![])
    }

    pub async fn announce(&self, key: &str, value: &str) -> Result<(), SignalingError> {
        Ok(())
    }
}