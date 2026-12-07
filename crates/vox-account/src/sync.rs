//! Client-side AEAD encrypted sync outbox (`OPS-03`).
//!
//! Uses `vox-crypto` (ChaCha20-Poly1305 + BLAKE3) exclusively. Sync is off by default;
//! disabling sync stops outbound delivery immediately with zero network traffic.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use vox_crypto::{SymKey, decrypt_with_aad, encrypt_with_aad, hex_encode, secure_hash};

use crate::error::AccountError;

pub const SYNC_CIPHER_V1: &str = "chacha20poly1305-v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncOutboxEnvelope {
    pub schema_version: u32,
    pub account_id: String,
    pub entry_id: String,
    pub kind: String,
    pub cipher: String,
    pub ciphertext_b64: String,
    pub ciphertext_blake3_hex: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncFlushReport {
    pub delivered: usize,
    pub remaining: usize,
    pub stopped_because_disabled: bool,
}

fn envelope_aad(
    schema_version: u32,
    account_id: &str,
    entry_id: &str,
    kind: &str,
    created_at: &str,
) -> Vec<u8> {
    format!("vox-sync-v1|{schema_version}|{account_id}|{entry_id}|{kind}|{created_at}").into_bytes()
}

/// Seal `plaintext` client-side with ChaCha20-Poly1305 AEAD (bound to envelope metadata AAD) via `vox_crypto::encrypt_with_aad` and compute its BLAKE3 digest.
pub fn seal_sync_envelope(
    account_id: &str,
    kind: &str,
    plaintext: &[u8],
    key: &SymKey,
) -> Result<SyncOutboxEnvelope, AccountError> {
    let trimmed_kind = kind.trim();
    if !matches!(trimmed_kind, "preferences" | "db_snapshot" | "metadata") {
        return Err(AccountError::Serialize(format!(
            "unsupported sync kind '{trimmed_kind}'"
        )));
    }
    let schema_version = 1;
    let entry_id = format!("sync_{}", uuid::Uuid::new_v4().simple());
    let created_at = Utc::now().to_rfc3339();
    let aad = envelope_aad(
        schema_version,
        account_id,
        &entry_id,
        trimmed_kind,
        &created_at,
    );
    let ciphertext = encrypt_with_aad(key, plaintext, &aad)
        .map_err(|e| AccountError::Serialize(format!("client-side sync encryption failed: {e}")))?;
    let digest = secure_hash(&ciphertext);
    Ok(SyncOutboxEnvelope {
        schema_version,
        account_id: account_id.to_string(),
        entry_id,
        kind: trimmed_kind.to_string(),
        cipher: SYNC_CIPHER_V1.to_string(),
        ciphertext_b64: STANDARD.encode(&ciphertext),
        ciphertext_blake3_hex: hex_encode(&digest),
        created_at,
    })
}

/// Verify integrity digest and unseal a client-side encrypted `SyncOutboxEnvelope`.
pub fn unseal_sync_envelope(
    env: &SyncOutboxEnvelope,
    key: &SymKey,
) -> Result<Vec<u8>, AccountError> {
    if env.cipher != SYNC_CIPHER_V1 {
        return Err(AccountError::Serialize(format!(
            "unsupported sync cipher '{}'",
            env.cipher
        )));
    }
    let ciphertext = STANDARD
        .decode(env.ciphertext_b64.as_bytes())
        .map_err(|e| AccountError::Serialize(format!("decode sync base64: {e}")))?;
    let actual_hex = hex_encode(&secure_hash(&ciphertext));
    if actual_hex != env.ciphertext_blake3_hex {
        return Err(AccountError::Serialize(
            "sync ciphertext BLAKE3 digest mismatch".to_string(),
        ));
    }
    let aad = envelope_aad(
        env.schema_version,
        &env.account_id,
        &env.entry_id,
        &env.kind,
        &env.created_at,
    );
    decrypt_with_aad(key, &ciphertext, &aad)
        .map_err(|e| AccountError::Serialize(format!("client-side sync decryption failed: {e}")))
}
