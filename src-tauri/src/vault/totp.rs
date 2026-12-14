// src-tauri/src/vault/totp.rs
// TOTP (Time-based One-Time Password) implementation per RFC 6238

use base32;
use rand;
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct TotpManager {
    default_digits: u32,
    default_period: u64,
    default_algorithm: TotpAlgorithm,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TotpAlgorithm { SHA1, SHA256, SHA512 }

impl TotpManager {
    pub fn new() -> Self { Self { default_digits: 6, default_period: 30, default_algorithm: TotpAlgorithm::SHA1 } }

    pub fn generate(&self, secret: &str) -> Result<String, String> {
        self.generate_with_options(secret, self.default_digits, self.default_period, self.default_algorithm)
    }

    pub fn generate_with_options(&self, secret: &str, digits: u32, period: u64, algorithm: TotpAlgorithm) -> Result<String, String> {
        let key = base32::decode(base32::Alphabet::RFC4648 { padding: false }, secret)
            .ok_or("Invalid base32 secret")?;
        let counter = self.get_counter(period)?;
        let hmac_result = self.hmac(&key, &counter.to_be_bytes(), algorithm)?;
        let code = self.truncate(&hmac_result, digits)?;
        Ok(format!("{:0width$}", code, width = digits as usize))
    }

    pub fn verify(&self, secret: &str, code: &str, window: u32) -> Result<bool, String> {
        let current_counter = self.get_counter(self.default_period)?;
        for i in 0..=window {
            let counter = current_counter.saturating_sub(i as u64);
            let expected = self.generate_at_counter(secret, counter)?;
            if expected == code { return Ok(true); }
            if i > 0 {
                let counter = current_counter + i as u64;
                let expected = self.generate_at_counter(secret, counter)?;
                if expected == code { return Ok(true); }
            }
        }
        Ok(false)
    }

    pub fn generate_batch(&self, secret: &str, count: usize) -> Result<Vec<TotpCode>, String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| format!("Time error: {}", e))?.as_secs();
        let current_period = now / self.default_period;
        (0..count).map(|i| {
            let ts = (current_period + i as u64) * self.default_period;
            let code = self.generate_at_counter(secret, ts / self.default_period)?;
            Ok(TotpCode { code, timestamp: ts, remaining_secs: self.default_period - (now % self.default_period) })
        }).collect()
    }

    pub fn generate_qr_ascii(&self, secret: &str, account: &str, issuer: &str, algorithm: TotpAlgorithm, digits: u32, period: u64) -> String {
        let uri = self.get_provisioning_uri(secret, account, issuer, algorithm, digits, period);
        format!("TOTP URI: {}\n\nUse any authenticator app to scan:", uri)
    }

    fn get_counter(&self, period: u64) -> Result<u64, String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| format!("Time error: {}", e))?;
        Ok(now.as_secs() / period)
    }

    fn hmac(&self, key: &[u8], data: &[u8], algorithm: TotpAlgorithm) -> Result<Vec<u8>, String> {
        match algorithm {
            TotpAlgorithm::SHA1 => {
                let mut mac = Hmac::<Sha1>::new_from_slice(key).map_err(|e| format!("HMAC init failed: {}", e))?;
                mac.update(data); Ok(mac.finalize().into_bytes().to_vec())
            }
            TotpAlgorithm::SHA256 => {
                let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|e| format!("HMAC init failed: {}", e))?;
                mac.update(data); Ok(mac.finalize().into_bytes().to_vec())
            }
            TotpAlgorithm::SHA512 => {
                let mut mac = Hmac::<Sha512>::new_from_slice(key).map_err(|e| format!("HMAC init failed: {}", e))?;
                mac.update(data); Ok(mac.finalize().into_bytes().to_vec())
            }
        }
    }

    fn truncate(&self, hmac_result: &[u8], digits: u32) -> Result<u32, String> {
        let offset = (hmac_result[hmac_result.len() - 1] & 0x0f) as usize;
        if offset + 4 > hmac_result.len() { return Err("HMAC result too short".to_string()); }
        let binary = ((hmac_result[offset] & 0x7f) as u32) << 24
            | (hmac_result[offset + 1] as u32) << 16
            | (hmac_result[offset + 2] as u32) << 8
            | (hmac_result[offset + 3] as u32);
        Ok(binary % 10_u32.pow(digits))
    }

    pub fn generate_secret(&self, length: usize) -> String {
        let mut rng = rand::thread_rng();
        let bytes: Vec<u8> = (0..length).map(|_| rng.gen()).collect();
        base32::encode(base32::Alphabet::RFC4648 { padding: false }, &bytes)
    }

    pub fn get_provisioning_uri(&self, secret: &str, account: &str, issuer: &str, algorithm: TotpAlgorithm, digits: u32, period: u64) -> String {
        let algo_str = match algorithm { TotpAlgorithm::SHA1 => "SHA1", TotpAlgorithm::SHA256 => "SHA256", TotpAlgorithm::SHA512 => "SHA512" };
        format!("otpauth://totp/{}:{}?secret={}&issuer={}&algorithm={}&digits={}&period={}",
            urlencoding::encode(issuer), urlencoding::encode(account), secret,
            urlencoding::encode(issuer), algo_str, digits, period)
    }

    fn generate_at_counter(&self, secret: &str, counter: u64) -> Result<String, String> {
        let key = base32::decode(base32::Alphabet::RFC4648 { padding: false }, secret)
            .ok_or("Invalid base32 secret")?;
        let hmac_result = self.hmac(&key, &counter.to_be_bytes(), self.default_algorithm)?;
        let code = self.truncate(&hmac_result, self.default_digits)?;
        Ok(format!("{:0width$}", code, width = self.default_digits as usize))
    }
}

impl Default for TotpManager { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone)]
pub struct TotpCode { pub code: String, pub timestamp: u64, pub remaining_secs: u64 }

#[derive(Debug, Clone)]
pub struct TotpConfig { pub secret: String, pub period: u64, pub digits: u32, pub algorithm: TotpAlgorithm, pub issuer: Option<String>, pub account: String }
