// src-tauri/src/mesh/noise.rs
// Noise Protocol implementation for mesh encryption
// Pattern: Noise_XX_25519_ChaChaPoly_BLAKE2s

use snow::{Builder, TransportState};
use snow::params::NoiseParams;
use x25519_dalek::{StaticSecret, PublicKey};
use std::time::{SystemTime, UNIX_EPOCH};

const NOISE_PATTERN: &str = "Noise_XX_25519_ChaChaPoly_BLAKE2s";

#[derive(Debug)]
pub enum NoiseError {
    HandshakeFailed(String),
    EncryptionFailed(String),
    DecryptionFailed(String),
    IoError(String),
}

impl std::fmt::Display for NoiseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoiseError::HandshakeFailed(e) => write!(f, "Handshake failed: {}", e),
            NoiseError::EncryptionFailed(e) => write!(f, "Encryption failed: {}", e),
            NoiseError::DecryptionFailed(e) => write!(f, "Decryption failed: {}", e),
            NoiseError::IoError(e) => write!(f, "IO error: {}", e),
        }
    }
}

impl std::error::Error for NoiseError {}

impl From<snow::Error> for NoiseError {
    fn from(err: snow::Error) -> Self {
        NoiseError::HandshakeFailed(format!("Snow error: {:?}", err))
    }
}

impl From<x25519_dalek::PublicKeyError> for NoiseError {
    fn from(err: x25519_dalek::PublicKeyError) -> Self {
        NoiseError::HandshakeFailed(format!("Public key error: {:?}", err))
    }
}

pub struct NoiseSession {
    pub transport: TransportState,
    pub local_static: StaticSecret,
    pub local_public: PublicKey,
    pub remote_public: Option<PublicKey>,
    pub handshake_complete: bool,
}

impl NoiseSession {
    pub fn new_initiator() -> Result<Self, NoiseError> {
        let local_static = StaticSecret::random_from_rng(rand::rngs::OsRng);
        let local_public = PublicKey::from(&local_static);

        let params: NoiseParams = NOISE_PATTERN.parse().map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?;
        let builder = Builder::new(params);
        let handshake = builder.build_initiator().map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?;

        Ok(Self {
            transport: handshake.into_transport_mode().map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?,
            local_static,
            local_public,
            remote_public: None,
            handshake_complete: false,
        })
    }

    pub fn new_responder() -> Result<Self, NoiseError> {
        let local_static = StaticSecret::random_from_rng(rand::rngs::OsRng);
        let local_public = PublicKey::from(&local_static);

        let params: NoiseParams = NOISE_PATTERN.parse().map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?;
        let builder = Builder::new(params);
        let handshake = builder.build_responder().map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?;

        Ok(Self {
            transport: handshake.into_transport_mode().map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?,
            local_static,
            local_public,
            remote_public: None,
            handshake_complete: false,
        })
    }

    pub fn write_handshake(&mut self, payload: &[u8]) -> Result<Vec<u8>, NoiseError> {
        let mut buf = vec![0u8; 65535];
        let len = self.transport.write_message(payload, &mut buf)
            .map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?;
        buf.truncate(len);
        self.handshake_complete = true;
        Ok(buf)
    }

    pub fn read_handshake(&mut self, message: &[u8]) -> Result<Vec<u8>, NoiseError> {
        let mut buf = vec![0u8; 65535];
        let len = self.transport.read_message(message, &mut buf)
            .map_err(|e| NoiseError::HandshakeFailed(e.to_string()))?;
        buf.truncate(len);
        self.handshake_complete = true;
        Ok(buf)
    }

    pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, NoiseError> {
        let mut buf = vec![0u8; plaintext.len() + 32];
        let len = self.transport.write_message(plaintext, &mut buf)
            .map_err(|e| NoiseError::EncryptionFailed(e.to_string()))?;
        buf.truncate(len);
        Ok(buf)
    }

    pub fn decrypt(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>, NoiseError> {
        let mut buf = vec![0u8; ciphertext.len()];
        let len = self.transport.read_message(ciphertext, &mut buf)
            .map_err(|e| NoiseError::DecryptionFailed(e.to_string()))?;
        buf.truncate(len);
        Ok(buf)
    }

    pub fn get_remote_public(&self) -> Option<[u8; 32]> {
        self.transport.get_remote_static().map(|bytes| {
            <[u8; 32]>::try_from(bytes).unwrap_or([0u8; 32])
        })
    }
}

pub struct NoiseManager {
    sessions: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, NoiseSession>>>,
}

impl NoiseManager {
    pub fn new() -> Self {
        Self {
            sessions: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        }
    }

    pub async fn initialize(&mut self, _device: &crate::mesh::Device) -> Result<(), String> {
        Ok(())
    }

    pub fn create_session(&self, remote_id: String, initiator: bool) -> Result<NoiseSession, String> {
        let session = if initiator {
            NoiseSession::new_initiator().map_err(|e| e.to_string())?
        } else {
            NoiseSession::new_responder().map_err(|e| e.to_string())?
        };
        self.sessions.lock().unwrap().insert(remote_id, session.clone());
        Ok(session)
    }

    pub fn get_session(&self, remote_id: &str) -> Option<NoiseSession> {
        self.sessions.lock().unwrap().get(remote_id).cloned()
    }
}