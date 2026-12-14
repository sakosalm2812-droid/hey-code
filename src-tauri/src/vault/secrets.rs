// src-tauri/src/vault/secrets.rs
// Secret detection and password strength checking

use std::collections::HashMap;
use regex::Regex;

#[derive(Debug, Clone)]
pub struct SecretDetector {
    patterns: HashMap<SecretType, Regex>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretType {
    AWSAccessKeyId,
    AWSSecretKey,
    GitHubPAT,
    GitHubOAuth,
    OpenAIAPIKey,
    OpenAIOrgID,
    GoogleAPIKey,
    GoogleOAuth2,
    GenericPassword,
    SSHPrivateKey,
    SSHPublicKey,
    PEMPrivateKey,
    PEMPublicKey,
    TLSCertificate,
}

#[derive(Debug, Clone)]
pub struct SecretMatch {
    pub secret_type: SecretType,
    pub pattern_name: String,
    pub matched: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordStrength {
    VeryWeak,   // 0-20 bits of entropy
    Weak,       // 21-35 bits
    Fair,       // 36-50 bits
    Good,       // 51-65 bits
    Strong,     // 66-80 bits
    VeryStrong, // 81+ bits
}

#[derive(Debug, Clone)]
pub struct PasswordStrengthResult {
    pub score: u8,
    pub entropy_bits: f64,
    pub strength: PasswordStrength,
    pub feedback: Vec<String>,
    pub issues: Vec<String>,
}

impl SecretDetector {
    pub fn new() -> Self {
        let mut patterns = HashMap::new();

        patterns.insert(
            SecretType::AWSAccessKeyId,
            Regex::new(r"(?i)^AKIA[0-9A-Z]{16}$").unwrap(),
        );

        patterns.insert(
            SecretType::AWSSecretKey,
            Regex::new(r"(?i)^(?!(?:aws)|(?:0psted)|[0-9a-f]{4})[0-9a-zA-Z/+/=]{40}$").unwrap(),
        );

        patterns.insert(
            SecretType::GitHubPAT,
            Regex::new(r"(?i)^ghp_[a-zA-Z0-9]{36}$").unwrap(),
        );

        patterns.insert(
            SecretType::GitHubOAuth,
            Regex::new(r"(?i)^1hab[a-z0-9]{22}$").unwrap(),
        );

        patterns.insert(
            SecretType::OpenAIAPIKey,
            Regex::new(r"(?i)^sk-[a-zA-Z0-9]{20,}$").unwrap(),
        );

        patterns.insert(
            SecretType::OpenAIOrgID,
            Regex::new(r"(?i)^org-[a-zA-Z0-9]{24}$").unwrap(),
        );

        patterns.insert(
            SecretType::GoogleAPIKey,
            Regex::new(r"(?i)^AIza[A-Za-z0-9_-]{35}$").unwrap(),
        );

        patterns.insert(
            SecretType::GoogleOAuth2,
            Regex::new(r"(?i)^[0-9a-f]{32}-[0-9a-f]{32}$").unwrap(),
        );

        patterns.insert(
            SecretType::SSHPrivateKey,
            Regex::new(r"(?i)-----BEGIN (?:OPENSSH|RSA|DSA|ECDSA|ED25519) PRIVATE KEY-----").unwrap(),
        );

        patterns.insert(
            SecretType::SSHPublicKey,
            Regex::new(r"(?i)^ssh-(?:rsa|dsa|ecdsa|ed25519) [a-z0-9+/=]+").unwrap(),
        );

        patterns.insert(
            SecretType::PEMPrivateKey,
            Regex::new(r"(?i)-----BEGIN (?:RSA|DSA|EC|OPENSSH|ENCRYPTED) PRIVATE KEY-----").unwrap(),
        );

        patterns.insert(
            SecretType::PEMPublicKey,
            Regex::new(r"(?i)-----BEGIN PUBLIC KEY-----").unwrap(),
        );

        patterns.insert(
            SecretType::TLSCertificate,
            Regex::new(r"(?i)-----BEGIN CERTIFICATE-----").unwrap(),
        );

        Self { patterns }
    }

    pub fn detect(&self, data: &str, field_name: &str) -> Vec<SecretMatch> {
        let mut matches = Vec::new();
        let field_lower = field_name.to_lowercase();

        // Check for sensitive field names
        let sensitive_fields = ["password", "secret", "key", "token", "api_key", "private_key", "credential"];
        let is_sensitive_field = sensitive_fields.iter().any(|f| field_lower.contains(f));

        for (secret_type, pattern) in &self.patterns {
            if pattern.is_match(data) {
                matches.push(SecretMatch {
                    secret_type: *secret_type,
                    pattern_name: format!("{:?}", secret_type),
                    matched: true,
                });
            }
        }

        // If data looks like it could be a secret but didn't match any pattern
        if is_sensitive_field && data.len() > 8 {
            let is_likely_secret = data.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '/' || c == '=')
                && data.len() >= 20;

            if is_likely_secret && !matches.iter().any(|m| m.secret_type == SecretType::GenericPassword) {
                matches.push(SecretMatch {
                    secret_type: SecretType::GenericPassword,
                    pattern_name: "Sensitive field value".to_string(),
                    matched: true,
                });
            }
        }

        matches
    }

    pub fn is_likely_secret(data: &str) -> bool {
        if data.len() < 8 {
            return false;
        }

        let sensitive_patterns = [
            (r"(?i)-----BEGIN (?:PRIVATE|RSA|OPENSSH) KEY-----", "private_key"),
            (r"(?i)-----BEGIN CERTIFICATE-----", "certificate"),
            (r"(?i)^AKIA[0-9A-Z]{16}", "aws_access_key"),
            (r"(?i)^ghp_[a-zA-Z0-9]{36}", "github_token"),
            (r"(?i)^sk-[a-zA-Z0-9]{20,}", "openai_key"),
            (r"(?i)^AIza[a-zA-Z0-9_-]{35}", "google_api_key"),
        ];

        for (pattern, _) in &sensitive_patterns {
            if Regex::new(pattern).map(|p| p.is_match(data)).unwrap_or(false) {
                return true;
            }
        }

        false
    }
}

impl Default for SecretDetector {
    fn default() -> Self {
        Self::new()
    }
}

pub struct PasswordStrengthChecker;

impl PasswordStrengthChecker {
    pub fn check(password: &str) -> PasswordStrengthResult {
        let entropy = Self::calculate_entropy(password);
        let strength = Self::classify_strength(entropy);
        let feedback = Self::generate_feedback(password);
        let issues = Self::find_issues(password);

        let score = match strength {
            PasswordStrength::VeryWeak => 0,
            PasswordStrength::Weak => 1,
            PasswordStrength::Fair => 2,
            PasswordStrength::Good => 3,
            PasswordStrength::Strong => 4,
            PasswordStrength::VeryStrong => 5,
        };

        PasswordStrengthResult {
            score,
            entropy_bits: entropy,
            strength,
            feedback,
            issues,
        }
    }

    fn calculate_entropy(password: &str) -> f64 {
        if password.is_empty() {
            return 0.0;
        }

        let passphrase_mode = password.contains('-') && password.split('-').count() > 2;

        if passphrase_mode {
            // For passphrases, entropy is based on word count
            let word_count = password.split('-').count();
            return word_count as f64 * 11.0; // Assuming ~11 bits per word from EFF wordlist
        }

        let mut charset_size: u32 = 0;

        // Check character types
        let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
        let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
        let has_digit = password.chars().any(|c| c.is_ascii_digit());
        let has_symbol = password.chars().any(|c| "!@#$%^&*()_+-=[]{}|;':\",./<>?`~".contains(c));

        if has_lower {
            charset_size += 26;
        }
        if has_upper {
            charset_size += 26;
        }
        if has_digit {
            charset_size += 10;
        }
        if has_symbol {
            charset_size += 32; // Approximate symbol count
        }

        if charset_size == 0 {
            charset_size = 26; // Default to lowercase
        }

        (password.len() as f64) * (charset_size as f64).log2()
    }

    fn classify_strength(entropy: f64) -> PasswordStrength {
        if entropy < 20.0 {
            PasswordStrength::VeryWeak
        } else if entropy < 35.0 {
            PasswordStrength::Weak
        } else if entropy < 50.0 {
            PasswordStrength::Fair
        } else if entropy < 65.0 {
            PasswordStrength::Good
        } else if entropy < 80.0 {
            PasswordStrength::Strong
        } else {
            PasswordStrength::VeryStrong
        }
    }

    fn generate_feedback(password: &str) -> Vec<String> {
        let mut feedback = Vec::new();

        if password.len() < 8 {
            feedback.push("Password is too short. Minimum 8 characters recommended.".to_string());
        }

        let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
        let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
        let has_digit = password.chars().any(|c| c.is_ascii_digit());
        let has_symbol = password.chars().any(|c| "!@#$%^&*()_+-=[]{}|;':\",./<>?`~".contains(c));

        if !has_lower {
            feedback.push("Add lowercase letters for more entropy.".to_string());
        }
        if !has_upper {
            feedback.push("Add uppercase letters for more entropy.".to_string());
        }
        if !has_digit {
            feedback.push("Add numbers for more entropy.".to_string());
        }
        if !has_symbol {
            feedback.push("Add symbols for more entropy.".to_string());
        }

        if password.len() >= 8 && password.len() < 12 {
            feedback.push("Consider a longer password for better security.".to_string());
        }

        feedback
    }

    fn find_issues(password: &str) -> Vec<String> {
        let mut issues = Vec::new();

        // Check for common patterns
        let common_passwords = ["password", "123456", "qwerty", "abc123", "letmein"];
        let lower_password = password.to_lowercase();
        for common in &common_passwords {
            if lower_password.contains(common) {
                issues.push(format!("Contains common password: {}", common));
            }
        }

        // Check for sequential characters
        let sequences = ["abcdefghijklmnopqrstuvwxyz", "0123456789", "qwertyuiop", "asdfghjkl", "zxcvbnm"];
        for seq in &sequences {
            for i in 0..password.len().saturating_sub(seq.len()) {
                let window = &password[i..i + seq.len()];
                if window.to_lowercase() == *seq {
                    issues.push("Contains sequential characters".to_string());
                    break;
                }
            }
        }

        // Check for repeated characters
        let mut prev_char = '\0';
        let mut repeat_count = 0;
        for c in password.chars() {
            if c == prev_char {
                repeat_count += 1;
                if repeat_count >= 3 {
                    issues.push("Contains repeated characters".to_string());
                    break;
                }
            } else {
                repeat_count = 0;
            }
            prev_char = c;
        }

        issues
    }
}