//! Optional BLAKE3 + Ed25519 attestation for `job_result` / `job_fail` A2A deliveries.

use base64::Engine as _;

/// Parse a 32-byte Ed25519 verifying key from **64-char hex** (case-insensitive) or Standard **base64**.
pub(super) fn parse_ed25519_public_key_bytes(raw: &str) -> Result<[u8; 32], String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("empty verify key material".into());
    }
    if t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()) {
        let bytes = data_encoding::HEXLOWER_PERMISSIVE
            .decode(t.as_bytes())
            .map_err(|_| "invalid hex Ed25519 public key".to_string())?;
        if bytes.len() != 32 {
            return Err("hex Ed25519 public key must decode to 32 bytes".into());
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        return Ok(out);
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(t.as_bytes())
        .map_err(|_| "invalid base64 Ed25519 public key".to_string())?;
    if bytes.len() != 32 {
        return Err("base64 Ed25519 public key must decode to 32 bytes".into());
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

fn parse_blake3_hex(h: &str) -> Result<[u8; 32], String> {
    let bytes = data_encoding::HEXLOWER_PERMISSIVE
        .decode(h.as_bytes())
        .map_err(|_| "invalid payload_blake3_hex".to_string())?;
    if bytes.len() != 32 {
        return Err("payload_blake3_hex must represent 32 bytes (64 hex chars)".into());
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Enforce attestation rules for [`super::A2ADeliverRequest`].
///
/// Workers sign the **raw 32-byte BLAKE3 digest** (binary), not the hex string.
pub(super) fn enforce_deliver_attestation(
    message_type: &str,
    payload: &str,
    digest_hex: Option<&str>,
    sig_b64: Option<&str>,
    verify_pk_bytes: Option<&[u8; 32]>,
) -> Result<(), String> {
    let mt = message_type.trim();
    let needs_type = mt.eq_ignore_ascii_case(super::A2A_MESSAGE_JOB_RESULT)
        || mt.eq_ignore_ascii_case(super::A2A_MESSAGE_JOB_FAIL);
    let d = digest_hex.map(str::trim).filter(|s| !s.is_empty());
    let s = sig_b64.map(str::trim).filter(|s| !s.is_empty());
    match (d, s) {
        (None, None) => Ok(()),
        (Some(_), None) | (None, Some(_)) => Err(
            "populi: payload_blake3_hex and worker_ed25519_sig_b64 must both be set or both omitted"
                .into(),
        ),
        (Some(dh), Some(sb)) => {
            if !needs_type {
                return Err(
                    "populi: attestation fields are only allowed for job_result and job_fail".into(),
                );
            }
            let vk_bytes = verify_pk_bytes.ok_or_else(|| {
                "populi: VOX_MESH_WORKER_RESULT_VERIFY_KEY is not configured (required when attestation is present)"
                    .to_string()
            })?;
            let vk = vox_crypto::verifying_key_from_bytes(vk_bytes)
                .map_err(|_| "populi: invalid configured worker verify key".to_string())?;
            let digest = parse_blake3_hex(dh)?;
            let computed = vox_crypto::secure_hash(payload.as_bytes());
            if !super::auth::bearer_token_eq(
                &vox_crypto::hex_encode(&computed),
                &vox_crypto::hex_encode(&digest),
            ) {
                return Err("populi: payload_blake3_hex does not match payload".into());
            }
            let sig_bytes = base64::engine::general_purpose::STANDARD
                .decode(sb.as_bytes())
                .map_err(|_| "populi: invalid worker_ed25519_sig_b64".to_string())?;
            let sig_arr: [u8; 64] = sig_bytes
                .as_slice()
                .try_into()
                .map_err(|_| "populi: Ed25519 signature must be 64 bytes".to_string())?;
            if !vox_crypto::verify(&vk, &digest, &sig_arr) {
                return Err("populi: worker_ed25519_sig_b64 verification failed".to_string());
            }
            Ok(())
        }
    }
}
