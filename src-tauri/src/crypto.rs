use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::rngs::OsRng;
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{AppError, AppResult};

/// 1Password-style alphabet: uppercase letters and digits without 0, 1, I, L, O, U.
pub const SECRET_KEY_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTVWXYZ";
pub const SECRET_KEY_VERSION: &str = "A3";
pub const VAULT_KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;
const VERIFIER_PLAINTEXT: &[u8] = b"STRONGBOX-VERIFIER-v1";

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct KdfParams {
    pub algorithm: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

/// Lowest memory accepted from a vault header, including older 19 MiB vaults and tests.
pub const KDF_MIN_MEMORY_KIB: u32 = 8_192;
/// Upper bound so a tampered header cannot ask Argon2 to allocate unbounded memory.
pub const KDF_MAX_MEMORY_KIB: u32 = 1_048_576; // 1 GiB
pub const KDF_MIN_ITERATIONS: u32 = 1;
pub const KDF_MAX_ITERATIONS: u32 = 16;
pub const KDF_MIN_PARALLELISM: u32 = 1;
pub const KDF_MAX_PARALLELISM: u32 = 8;

impl KdfParams {
    pub fn production() -> Self {
        Self {
            algorithm: "argon2id".into(),
            memory_kib: 65_536,
            iterations: 3,
            parallelism: 1,
        }
    }

    pub fn for_tests() -> Self {
        Self {
            algorithm: "argon2id".into(),
            memory_kib: 8_192,
            iterations: 1,
            parallelism: 1,
        }
    }

    pub fn legacy_minimum() -> Self {
        Self {
            algorithm: "argon2id".into(),
            memory_kib: 19_456,
            iterations: 2,
            parallelism: 1,
        }
    }

    pub fn validate(&self) -> AppResult<()> {
        if !self.algorithm.eq_ignore_ascii_case("argon2id") {
            return Err(AppError::msg("Vault header KDF algorithm is not supported"));
        }
        if self.memory_kib < KDF_MIN_MEMORY_KIB || self.memory_kib > KDF_MAX_MEMORY_KIB {
            return Err(AppError::msg("Vault header KDF memory is outside the allowed range"));
        }
        if self.iterations < KDF_MIN_ITERATIONS || self.iterations > KDF_MAX_ITERATIONS {
            return Err(AppError::msg("Vault header KDF iterations are outside the allowed range"));
        }
        if self.parallelism < KDF_MIN_PARALLELISM || self.parallelism > KDF_MAX_PARALLELISM {
            return Err(AppError::msg("Vault header KDF parallelism is outside the allowed range"));
        }
        Ok(())
    }

    pub fn meets_production_floor(&self) -> bool {
        self.memory_kib >= 65_536 && self.iterations >= 3
    }
}

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SecretBytes(pub Vec<u8>);

impl SecretBytes {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct VaultKey(pub [u8; VAULT_KEY_LEN]);

impl VaultKey {
    pub fn generate() -> Self {
        let mut key = [0u8; VAULT_KEY_LEN];
        rand::thread_rng().fill_bytes(&mut key);
        Self(key)
    }

    pub fn from_slice(bytes: &[u8]) -> AppResult<Self> {
        if bytes.len() != VAULT_KEY_LEN {
            return Err(AppError::msg("Invalid vault key length"));
        }
        let mut key = [0u8; VAULT_KEY_LEN];
        key.copy_from_slice(bytes);
        Ok(Self(key))
    }
}

pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    rand::thread_rng().fill_bytes(&mut buf);
    buf
}

pub fn generate_secret_key() -> String {
    let mut raw = String::from(SECRET_KEY_VERSION);
    for _ in 0..32 {
        let idx = OsRng.gen_range(0..SECRET_KEY_ALPHABET.len());
        raw.push(SECRET_KEY_ALPHABET[idx] as char);
    }
    format_secret_key(&raw)
}

pub fn normalize_secret_key(input: &str) -> AppResult<String> {
    let filtered: String = input
        .to_uppercase()
        .chars()
        .filter(|c| SECRET_KEY_ALPHABET.contains(&(*c as u8)))
        .collect();
    if !filtered.starts_with(SECRET_KEY_VERSION) || filtered.len() != 34 {
        return Err(AppError::msg(
            "Secret Key must look like A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX-XXXXX",
        ));
    }
    Ok(filtered)
}

pub fn format_secret_key(normalized: &str) -> String {
    let s = normalized;
    if s.len() != 34 {
        return s.to_string();
    }
    format!(
        "{}-{}-{}-{}-{}-{}-{}",
        &s[0..2],
        &s[2..8],
        &s[8..14],
        &s[14..19],
        &s[19..24],
        &s[24..29],
        &s[29..34]
    )
}

pub fn vault_id_from_secret_key(normalized: &str) -> String {
    if normalized.len() >= 8 {
        format!("{}-{}", &normalized[0..2], &normalized[2..8])
    } else {
        normalized.to_string()
    }
}

pub fn derive_kek(master_password: &str, secret_key: &str, salt: &[u8], params: &KdfParams) -> AppResult<VaultKey> {
    let normalized = normalize_secret_key(secret_key)?;
    let mut ikm = Vec::with_capacity(master_password.len() + normalized.len() + 1);
    ikm.extend_from_slice(master_password.as_bytes());
    ikm.push(0x1f);
    ikm.extend_from_slice(normalized.as_bytes());

    params.validate()?;
    let argon_params = Params::new(params.memory_kib, params.iterations, params.parallelism, Some(VAULT_KEY_LEN))
        .map_err(|_| AppError::msg("Invalid Argon2 parameters"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut out = [0u8; VAULT_KEY_LEN];
    argon2
        .hash_password_into(&ikm, salt, &mut out)
        .map_err(|e| AppError::msg(format!("Key derivation failed: {e}")))?;
    ikm.zeroize();
    Ok(VaultKey(out))
}

pub fn encrypt(key: &VaultKey, plaintext: &[u8], aad: &[u8]) -> AppResult<(Vec<u8>, Vec<u8>)> {
    let cipher = Aes256Gcm::new_from_slice(&key.0).map_err(|_| AppError::msg("Invalid AES key"))?;
    let nonce_bytes = random_bytes(NONCE_LEN);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| AppError::msg("Encryption failed"))?;
    Ok((nonce_bytes, ciphertext))
}

pub fn decrypt(key: &VaultKey, nonce: &[u8], ciphertext: &[u8], aad: &[u8]) -> AppResult<Vec<u8>> {
    if nonce.len() != NONCE_LEN {
        return Err(AppError::Tampered);
    }
    let cipher = Aes256Gcm::new_from_slice(&key.0).map_err(|_| AppError::msg("Invalid AES key"))?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| AppError::Tampered)
}

/// Wrap the random 256-bit DEK with the Argon2id-derived KEK.
pub fn wrap_dek(kek: &VaultKey, dek: &VaultKey) -> AppResult<(Vec<u8>, Vec<u8>)> {
    encrypt(kek, &dek.0, b"strongbox-wrap-dek-v1")
}

pub fn unwrap_dek(kek: &VaultKey, nonce: &[u8], wrapped: &[u8]) -> AppResult<VaultKey> {
    let mut plain = decrypt(kek, nonce, wrapped, b"strongbox-wrap-dek-v1").map_err(|_| AppError::AuthFailed)?;
    let key = VaultKey::from_slice(&plain)?;
    plain.zeroize();
    Ok(key)
}

pub fn wrap_vault_key(kek: &VaultKey, vault_key: &VaultKey) -> AppResult<(Vec<u8>, Vec<u8>)> {
    wrap_dek(kek, vault_key)
}

pub fn unwrap_vault_key(kek: &VaultKey, nonce: &[u8], wrapped: &[u8]) -> AppResult<VaultKey> {
    unwrap_dek(kek, nonce, wrapped)
}

pub fn make_verifier(dek: &VaultKey) -> AppResult<(Vec<u8>, Vec<u8>)> {
    encrypt(dek, VERIFIER_PLAINTEXT, b"strongbox-verifier-v1")
}

pub fn check_verifier(dek: &VaultKey, nonce: &[u8], ciphertext: &[u8]) -> AppResult<()> {
    let mut plain = decrypt(dek, nonce, ciphertext, b"strongbox-verifier-v1").map_err(|_| AppError::AuthFailed)?;
    let ok = plain == VERIFIER_PLAINTEXT;
    plain.zeroize();
    if ok {
        Ok(())
    } else {
        Err(AppError::AuthFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_key_format_matches_1password_style() {
        let key = generate_secret_key();
        assert!(key.starts_with("A3-"));
        let parts: Vec<&str> = key.split('-').collect();
        assert_eq!(parts.len(), 7);
        assert_eq!(parts[0], "A3");
        assert_eq!(parts[1].len(), 6);
        assert_eq!(parts[2].len(), 6);
        assert_eq!(parts[3].len(), 5);
        let normalized = normalize_secret_key(&key).unwrap();
        assert_eq!(normalized.len(), 34);
        assert_eq!(format_secret_key(&normalized), key);
    }

    #[test]
    fn encrypt_decrypt_round_trip() {
        let key = VaultKey::generate();
        let (nonce, ct) = encrypt(&key, b"hello vault", b"aad").unwrap();
        let pt = decrypt(&key, &nonce, &ct, b"aad").unwrap();
        assert_eq!(pt, b"hello vault");
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let key = VaultKey::generate();
        let (nonce, mut ct) = encrypt(&key, b"secret", b"aad").unwrap();
        let last = ct.len() - 1;
        ct[last] ^= 0x01;
        assert!(decrypt(&key, &nonce, &ct, b"aad").is_err());
    }
}
