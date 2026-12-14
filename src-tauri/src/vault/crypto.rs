// src-tauri/src/vault/crypto.rs
// Vault cryptography: Argon2id key derivation, ChaCha20-Poly1305 encryption, HKDF

use argon2::{Argon2, Algorithm, Version, Params};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, aead::Aead};
use hkdf::Hkdf;
use sha2::Sha256;
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};
use bincode;

const ARGON2_MEMORY_KIB: u32 = 65536;
const ARGON2_ITERATIONS: u32 = 3;
const ARGON2_PARALLELISM: u32 = 4;
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const SALT_LEN: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedData {
    pub ciphertext: Vec<u8>,
    pub nonce: [u8; NONCE_LEN],
    pub salt: [u8; SALT_LEN],
    pub version: u32,
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct MasterKey(pub [u8; KEY_LEN]);

impl MasterKey {
    pub fn derive(password: &[u8], salt: &[u8; SALT_LEN]) -> Result<Self, VaultError> {
        let params = Params::new(ARGON2_MEMORY_KIB, ARGON2_ITERATIONS, ARGON2_PARALLELISM, Some(KEY_LEN))
            .map_err(|_| VaultError::InvalidParams)?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut key = [0u8; KEY_LEN];
        argon2.hash_password_into(password, salt, &mut key).map_err(|_| VaultError::KeyDerivationFailed)?;
        Ok(MasterKey(key))
    }

    pub fn derive_entry_key(&self, entry_id: &str, context: &[u8]) -> [u8; KEY_LEN] {
        let hkdf = Hkdf::<Sha256>::new(None, &self.0);
        let mut okm = [0u8; KEY_LEN];
        let info = [entry_id.as_bytes(), context].concat();
        hkdf.expand(&info, &mut okm).unwrap();
        okm
    }
}

pub struct VaultCrypto {
    argon2: Argon2<'static>,
}

impl VaultCrypto {
    pub fn new() -> Self {
        let params = Params::new(ARGON2_MEMORY_KIB, ARGON2_ITERATIONS, ARGON2_PARALLELISM, Some(KEY_LEN)).unwrap();
        Self { argon2: Argon2::new(Algorithm::Argon2id, Version::V0x13, params) }
    }

    pub async fn derive_key(&self, password: &str, vault_id: &str) -> Result<[u8; KEY_LEN], String> {
        let mut salt = [0u8; SALT_LEN];
        OsRng.fill_bytes(&mut salt);
        let context = format!("{}:{}", vault_id, password);
        let mut key = [0u8; KEY_LEN];
        self.argon2.hash_password_into(context.as_bytes(), &salt, &mut key)
            .map_err(|e| format!("Key derivation failed: {}", e))?;
        Ok(key)
    }

    pub async fn derive_key_with_salt(&self, password: &str, vault_id: &str, salt: &[u8; SALT_LEN]) -> Result<[u8; KEY_LEN], String> {
        let context = format!("{}:{}", vault_id, password);
        let mut key = [0u8; KEY_LEN];
        self.argon2.hash_password_into(context.as_bytes(), salt, &mut key)
            .map_err(|e| format!("Key derivation failed: {}", e))?;
        Ok(key)
    }

    pub fn encrypt_data(&self, data: &crate::vault::VaultEntryData, master_key: &[u8; KEY_LEN], entry_id: &str) -> Result<Vec<u8>, String> {
        let plaintext = serde_json::to_vec(data).map_err(|e| format!("Serialization failed: {}", e))?;
        let entry_key = MasterKey(*master_key).derive_entry_key(entry_id, b"encrypt");
        let mut nonce = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce);
        let cipher = ChaCha20Poly1305::new(&entry_key.into());
        let ciphertext = cipher.encrypt(Nonce::from_slice(&nonce), plaintext.as_ref())
            .map_err(|e| format!("Encryption failed: {}", e))?;
        let encrypted = EncryptedData { ciphertext, nonce, salt: [0u8; SALT_LEN], version: 1 };
        bincode::serialize(&encrypted).map_err(|e| format!("Serialization failed: {}", e))
    }

    pub fn decrypt_data(&self, encrypted_data: &[u8], master_key: &[u8; KEY_LEN], entry_id: &str) -> Result<crate::vault::VaultEntryData, String> {
        let encrypted: EncryptedData = bincode::deserialize(encrypted_data)
            .map_err(|e| format!("Deserialization failed: {}", e))?;
        let entry_key = MasterKey(*master_key).derive_entry_key(entry_id, b"encrypt");
        let cipher = ChaCha20Poly1305::new(&entry_key.into());
        let plaintext = cipher.decrypt(Nonce::from_slice(&encrypted.nonce), encrypted.ciphertext.as_ref())
            .map_err(|e| format!("Decryption failed: {}", e))?;
        serde_json::from_slice(&plaintext).map_err(|e| format!("Data deserialization failed: {}", e))
    }

    pub fn hash_data(&self, data: &[u8]) -> [u8; 32] {
        blake3::hash(data).into()
    }

    pub fn hmac(&self, key: &[u8], data: &[u8]) -> [u8; 32] {
        use blake3::Hasher;
        let mut hasher = Hasher::new_keyed(key);
        hasher.update(data);
        hasher.finalize().into()
    }
}

impl Default for VaultCrypto {
    fn default() -> Self { Self::new() }
}

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("Invalid Argon2 parameters")]
    InvalidParams,
    #[error("Key derivation failed")]
    KeyDerivationFailed,
    #[error("Encryption failed")]
    EncryptionFailed,
    #[error("Decryption failed")]
    DecryptionFailed,
}