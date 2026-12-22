use aes_gcm::{
    aead::{Aead, KeyInit, OsRng, rand_core::RngCore},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use zeroize::Zeroizing;

use super::{data_dir, PasswordEntry};

const KEYRING_SERVICE: &str = "ixo-browser";
const KEYRING_USER: &str = "password-vault-master-key";

#[derive(Debug, Serialize, Deserialize)]
pub struct EncryptedVaultFile {
    pub version: u32,
    pub cipher: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

pub fn fill_os_random(buf: &mut [u8]) {
    OsRng.fill_bytes(buf);
}

fn keyfile_path() -> PathBuf {
    data_dir().join("vault.key")
}

fn decode_key_b64(encoded: &str) -> Result<Zeroizing<[u8; 32]>, String> {
    let raw = B64
        .decode(encoded.trim())
        .map_err(|e| format!("invalid base64 vault key: {e}"))?;
    if raw.len() != 32 {
        return Err(format!("unexpected vault key length: {} bytes", raw.len()));
    }
    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&raw);
    Ok(key)
}

#[cfg(windows)]
fn restrict_keyfile_to_current_user(path: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(user) = std::env::var("USERNAME") else {
        return;
    };
    let _ = std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("{user}:F"))
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn load_or_create_local_keyfile() -> Result<Zeroizing<[u8; 32]>, String> {
    let path = keyfile_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(key) = decode_key_b64(&content) {
            #[cfg(windows)]
            restrict_keyfile_to_current_user(&path);
            return Ok(key);
        }
    }
    let mut key = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *key);
    let encoded = Zeroizing::new(B64.encode(&*key));
    fs::write(&path, encoded.as_bytes()).map_err(|e| format!("failed to write vault.key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(windows)]
    restrict_keyfile_to_current_user(&path);
    Ok(key)
}

/// Loads or initializes the 256-bit AES-GCM vault master key via the native OS Keyring
/// (Secret Service/KWallet on Linux, Credential Manager on Windows, Keychain on macOS),
/// falling back cleanly to a `0600` keyfile when no keyring daemon is available.
pub fn load_or_create_vault_key() -> Result<Zeroizing<[u8; 32]>, String> {
    let keyring_res = std::thread::spawn(|| -> Option<Zeroizing<[u8; 32]>> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()?;
        match entry.get_password() {
            Ok(secret) => decode_key_b64(&secret).ok(),
            Err(keyring::Error::NoEntry) => {
                let mut key = Zeroizing::new([0u8; 32]);
                OsRng.fill_bytes(&mut *key);
                let encoded = Zeroizing::new(B64.encode(&*key));
                if entry.set_password(&encoded).is_ok() {
                    Some(key)
                } else {
                    None
                }
            }
            Err(_) => None,
        }
    })
    .join()
    .ok()
    .flatten();

    if let Some(key) = keyring_res {
        return Ok(key);
    }
    eprintln!("[Vault] OS Keyring unavailable; using 0600 local keyfile");
    load_or_create_local_keyfile()
}

pub fn encrypt_entries(
    key: &[u8; 32],
    entries: &[PasswordEntry],
) -> Result<EncryptedVaultFile, String> {
    let plaintext = Zeroizing::new(
        serde_json::to_vec(entries).map_err(|e| format!("failed to serialize credentials: {e}"))?,
    );
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("failed to initialize AES-256-GCM: {e}"))?;
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_ref())
        .map_err(|e| format!("vault encryption failed: {e}"))?;
    Ok(EncryptedVaultFile {
        version: 1,
        cipher: "aes-256-gcm".to_string(),
        nonce_b64: B64.encode(nonce_bytes),
        ciphertext_b64: B64.encode(ciphertext),
    })
}

pub fn decrypt_entries(
    key: &[u8; 32],
    vault: &EncryptedVaultFile,
) -> Result<Vec<PasswordEntry>, String> {
    if vault.version != 1 || vault.cipher != "aes-256-gcm" {
        return Err(format!(
            "unsupported vault format: v{} ({})",
            vault.version, vault.cipher
        ));
    }
    let nonce_bytes = B64
        .decode(vault.nonce_b64.trim())
        .map_err(|e| format!("invalid vault nonce: {e}"))?;
    if nonce_bytes.len() != 12 {
        return Err(format!("invalid AES-GCM nonce length: {}", nonce_bytes.len()));
    }
    let ciphertext = B64
        .decode(vault.ciphertext_b64.trim())
        .map_err(|e| format!("invalid vault ciphertext: {e}"))?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("failed to initialize AES-256-GCM: {e}"))?;
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_ref())
            .map_err(|e| format!("vault decryption failed: {e}"))?,
    );
    serde_json::from_slice(&plaintext).map_err(|e| format!("corrupt vault payload: {e}"))
}

pub fn hash_primary_password_argon2(pass: &str) -> String {
    if pass.is_empty() {
        return String::new();
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pass.as_bytes(), &salt)
        .map(|h| h.to_string())
        .unwrap_or_default()
}

pub fn verify_primary_password_argon2(pass: &str, stored: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored) else {
        return false;
    };
    Argon2::default()
        .verify_password(pass.as_bytes(), &parsed)
        .is_ok()
}

/// Encrypt an arbitrary UTF-8 secret string using AES-256-GCM with the vault master key.
pub fn encrypt_secret_string(key: &[u8; 32], secret: &str) -> Result<EncryptedVaultFile, String> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("failed to initialize AES-256-GCM: {e}"))?;
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, secret.as_bytes())
        .map_err(|e| format!("secret encryption failed: {e}"))?;
    Ok(EncryptedVaultFile {
        version: 1,
        cipher: "aes-256-gcm".to_string(),
        nonce_b64: B64.encode(nonce_bytes),
        ciphertext_b64: B64.encode(ciphertext),
    })
}

/// Decrypt an AES-256-GCM encrypted secret string.
pub fn decrypt_secret_string(
    key: &[u8; 32],
    vault: &EncryptedVaultFile,
) -> Result<Zeroizing<String>, String> {
    if vault.version != 1 || vault.cipher != "aes-256-gcm" {
        return Err(format!(
            "unsupported secret vault format: v{} ({})",
            vault.version, vault.cipher
        ));
    }
    let nonce_bytes = B64
        .decode(vault.nonce_b64.trim())
        .map_err(|e| format!("invalid vault nonce: {e}"))?;
    if nonce_bytes.len() != 12 {
        return Err(format!("invalid AES-GCM nonce length: {}", nonce_bytes.len()));
    }
    let ciphertext = B64
        .decode(vault.ciphertext_b64.trim())
        .map_err(|e| format!("invalid vault ciphertext: {e}"))?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("failed to initialize AES-256-GCM: {e}"))?;
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_ref())
            .map_err(|e| format!("secret decryption failed: {e}"))?,
    );
    let text = String::from_utf8(plaintext.to_vec())
        .map_err(|e| format!("corrupt UTF-8 secret payload: {e}"))?;
    Ok(Zeroizing::new(text))
}

fn ai_key_file_path() -> PathBuf {
    data_dir().join("ai_key.enc")
}

/// Save the user's AI provider API key encrypted in `ai_key.enc` via the AES-256-GCM vault key.
/// Passing an empty/whitespace string clears the stored key.
pub fn save_ai_api_key(secret: &str) -> Result<(), String> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        clear_ai_api_key();
        return Ok(());
    }
    let key = load_or_create_vault_key()?;
    let enc = encrypt_secret_string(&key, trimmed)?;
    let json = serde_json::to_string_pretty(&enc)
        .map_err(|e| format!("failed to serialize encrypted AI key: {e}"))?;
    let path = ai_key_file_path();
    let _ = fs::create_dir_all(data_dir());
    super::atomic_write(&path, json.as_bytes())
        .map_err(|e| format!("failed to write encrypted AI key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Load and decrypt the stored AI API key, if present.
pub fn load_ai_api_key() -> Option<Zeroizing<String>> {
    let raw = fs::read_to_string(ai_key_file_path()).ok()?;
    let enc: EncryptedVaultFile = serde_json::from_str(&raw).ok()?;
    let key = load_or_create_vault_key().ok()?;
    decrypt_secret_string(&key, &enc).ok().filter(|s| !s.is_empty())
}

/// Fast check without decrypting whether an encrypted AI key file exists on disk.
pub fn has_ai_api_key() -> bool {
    ai_key_file_path().is_file()
}

/// Delete the stored encrypted AI API key from disk.
pub fn clear_ai_api_key() {
    let _ = fs::remove_file(ai_key_file_path());
}

fn gcal_auth_file_path() -> PathBuf {
    data_dir().join("gcal_auth.enc")
}

/// Save serialized Google Calendar OAuth credentials & tokens encrypted in `gcal_auth.enc`.
pub fn save_gcal_auth_json(json_payload: &str) -> Result<(), String> {
    let trimmed = json_payload.trim();
    if trimmed.is_empty() {
        clear_gcal_auth();
        return Ok(());
    }
    let key = load_or_create_vault_key()?;
    let enc = encrypt_secret_string(&key, trimmed)?;
    let json = serde_json::to_string_pretty(&enc)
        .map_err(|e| format!("failed to serialize encrypted Google Calendar auth: {e}"))?;
    let path = gcal_auth_file_path();
    let _ = fs::create_dir_all(data_dir());
    super::atomic_write(&path, json.as_bytes())
        .map_err(|e| format!("failed to write encrypted Google Calendar auth: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Load and decrypt the stored Google Calendar OAuth JSON payload, if present.
pub fn load_gcal_auth_json() -> Option<Zeroizing<String>> {
    let raw = fs::read_to_string(gcal_auth_file_path()).ok()?;
    let enc: EncryptedVaultFile = serde_json::from_str(&raw).ok()?;
    let key = load_or_create_vault_key().ok()?;
    decrypt_secret_string(&key, &enc).ok().filter(|s| !s.is_empty())
}

/// Fast check without decrypting whether Google Calendar OAuth state exists on disk.
pub fn has_gcal_auth() -> bool {
    gcal_auth_file_path().is_file()
}

/// Delete the stored encrypted Google Calendar OAuth file from disk.
pub fn clear_gcal_auth() {
    let _ = fs::remove_file(gcal_auth_file_path());
}
