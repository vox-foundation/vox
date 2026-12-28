//! Tauri commands for the Settings → "Mesh & peers" surface.
//!
//! READ side: the live peer/node list is fetched by the frontend through the
//! existing `vox_mesh_nodes` MCP tool (control-plane-preferred, local-registry
//! fallback) — the same source the Mesh surface uses, so the data is coherent
//! with the one shared orchestrator. We do NOT duplicate that here.
//!
//! WRITE side (peer trust): trust is a REAL, local concept backed by
//! [`vox_identity::TrustedNodeRegistry`] (`~/.vox/trusted_nodes.json`), the same
//! store the `vox auth trust` / `vox auth untrust` CLI commands write. A peer is
//! "trusted" when its node_id is present in that registry. These commands expose
//! list / trust / untrust so the GUI "manage" button performs a real mutation.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::command;
use vox_identity::TrustedNodeRegistry;

/// In-file representation of a trusted endpoint in `~/.vox/mesh_trust.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct MeshTrustRow {
    endpoint_id: String,
    #[serde(default)]
    label: Option<String>,
    level: String,
    #[serde(default)]
    addrs: Vec<String>,
}

fn mesh_trust_path_from_dir(dot_vox_dir: &Path) -> PathBuf {
    dot_vox_dir.join("mesh_trust.json")
}

fn mesh_trust_path() -> PathBuf {
    mesh_trust_path_from_dir(&vox_config::paths::dot_vox_user_dir())
}

fn trusted_nodes_registry() -> TrustedNodeRegistry {
    TrustedNodeRegistry::at(vox_config::paths::dot_vox_user_dir().join("trusted_nodes.json"))
}

fn validate_identifier(field: &str, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("{field} must not be empty"));
    }
    if trimmed.len() > 128 {
        return Err(format!("{field} must be at most 128 characters"));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c == '/' || c == '\\')
    {
        return Err(format!(
            "{field} must not contain control characters or path separators"
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_socket_addrs(addrs: Option<&[String]>) -> Result<Option<Vec<String>>, String> {
    let Some(list) = addrs else {
        return Ok(None);
    };
    let mut validated = Vec::new();
    for raw in list {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        trimmed
            .parse::<std::net::SocketAddr>()
            .map_err(|_| format!("invalid socket address '{trimmed}': expected IP:port"))?;
        validated.push(trimmed.to_string());
    }
    if validated.is_empty() {
        Ok(None)
    } else {
        Ok(Some(validated))
    }
}

fn write_private_json_atomic(path: &Path, json: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create mesh trust dir: {e}"))?;
    }
    let nonce = vox_crypto::hex_encode(&vox_crypto::random_bytes_32());
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("mesh_trust.json");
    let tmp = path.with_file_name(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        &nonce[..12]
    ));
    let write_res: std::io::Result<()> = (|| {
        #[cfg(unix)]
        {
            use std::io::Write as _;
            use std::os::unix::fs::OpenOptionsExt as _;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp)?;
            f.write_all(json.as_bytes())?;
            f.sync_all()?;
        }
        #[cfg(not(unix))]
        {
            use std::io::Write as _;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            f.write_all(json.as_bytes())?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("failed to commit mesh trust store: {e}"));
    }
    Ok(())
}

fn bytes_to_lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn normalize_pubkey_hex(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(
            "pubkey_hex must not be empty (expected 64-char hex or 32-byte base64 Ed25519 public key)"
                .to_string(),
        );
    }
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(trimmed.to_ascii_lowercase());
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(trimmed))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed))
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(trimmed))
        .map_err(|_| {
            "invalid public key: expected 64-char hex or 32-byte base64 Ed25519 public key"
                .to_string()
        })?;
    if decoded.len() != 32 {
        return Err(format!(
            "invalid public key length: decoded {} bytes, expected 32",
            decoded.len()
        ));
    }
    Ok(bytes_to_lower_hex(&decoded))
}

fn sync_mesh_trust_add(
    node_id: &str,
    pubkey_hex: &str,
    label: Option<&str>,
    addrs: Option<&[String]>,
) -> Result<(), String> {
    sync_mesh_trust_add_at(&mesh_trust_path(), node_id, pubkey_hex, label, addrs)
}

fn sync_mesh_trust_add_at(
    path: &Path,
    node_id: &str,
    pubkey_hex: &str,
    label: Option<&str>,
    addrs: Option<&[String]>,
) -> Result<(), String> {
    let endpoint_id = normalize_pubkey_hex(pubkey_hex)?;
    let safe_node_id = validate_identifier("node_id", node_id)?;
    let safe_label = match label {
        Some(l) if !l.trim().is_empty() => validate_identifier("label", l)?,
        _ => safe_node_id.clone(),
    };
    let incoming_addrs = validate_socket_addrs(addrs)?;

    let mut rows: Vec<MeshTrustRow> = match std::fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(&s)
            .map_err(|e| format!("mesh_trust.json is corrupt; refusing to overwrite: {e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("failed to read mesh_trust.json: {e}")),
    };

    if let Some(row) = rows
        .iter_mut()
        .find(|r| r.endpoint_id == endpoint_id || r.label.as_deref() == Some(safe_node_id.as_str()))
    {
        // Trust belongs to the key: a label-only match must not carry `native` over.
        let same_key = row.endpoint_id.eq_ignore_ascii_case(&endpoint_id);
        row.endpoint_id = endpoint_id;
        row.label = Some(safe_label);
        if !same_key || row.level != "native" {
            row.level = "sandboxed".to_string();
        }
        if let Some(new_addrs) = incoming_addrs {
            row.addrs = new_addrs;
        }
    } else {
        rows.push(MeshTrustRow {
            endpoint_id,
            label: Some(safe_label),
            level: "sandboxed".to_string(),
            addrs: incoming_addrs.unwrap_or_default(),
        });
    }

    let json = serde_json::to_string_pretty(&rows)
        .map_err(|e| format!("failed to serialize mesh trust store: {e}"))?;
    write_private_json_atomic(path, &json)
}

fn sync_mesh_trust_remove(node_id: &str, pubkey_hex: Option<&str>) {
    sync_mesh_trust_remove_at(&mesh_trust_path(), node_id, pubkey_hex);
}

fn sync_mesh_trust_remove_at(path: &Path, node_id: &str, pubkey_hex: Option<&str>) {
    let mut rows: Vec<MeshTrustRow> = match std::fs::read_to_string(path) {
        Ok(s) => match serde_json::from_str(&s) {
            Ok(parsed) => parsed,
            Err(_) => return,
        },
        Err(_) => return,
    };

    let needle = node_id.trim();
    let pubkey_norm = pubkey_hex
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let initial_len = rows.len();
    rows.retain(|r| {
        let ep_lower = r.endpoint_id.to_ascii_lowercase();
        let match_pubkey = pubkey_norm.as_deref().is_some_and(|pk| ep_lower == pk);
        !match_pubkey && r.endpoint_id != needle && r.label.as_deref() != Some(needle)
    });

    if rows.len() != initial_len
        && let Ok(json) = serde_json::to_string_pretty(&rows)
    {
        let _ = write_private_json_atomic(path, &json);
    }
}

/// One locally-trusted peer. Mirrors [`vox_identity::TrustedNode`]; all fields
/// are public (the trust store holds public keys only, never secrets).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedNodeDto {
    pub node_id: String,
    pub pubkey_hex: String,
    pub label: Option<String>,
    pub added_at: String,
}

impl From<vox_identity::TrustedNode> for TrustedNodeDto {
    fn from(n: vox_identity::TrustedNode) -> Self {
        Self {
            node_id: n.node_id,
            pubkey_hex: n.pubkey_hex,
            label: n.label,
            added_at: n.added_at,
        }
    }
}

/// List every locally-trusted peer (the trust binding for mesh nodes).
#[command]
pub fn list_trusted_nodes() -> Result<Vec<TrustedNodeDto>, String> {
    trusted_nodes_registry()
        .list()
        .map(|v| v.into_iter().map(TrustedNodeDto::from).collect())
        .map_err(|e| e.to_string())
}

/// Trust a mesh peer by adding its node_id + public key to the local registry.
///
/// `node_id` is the id surfaced by `vox_mesh_nodes`. `pubkey_hex` is the node's
/// advertised Ed25519 public key (64-char hex or 32-byte base64, normalized to
/// lowercase hex). Optional `addrs` are persisted into `mesh_trust.json`; when
/// omitted or empty on an update, existing addresses are preserved.
#[command]
pub fn trust_mesh_node(
    node_id: String,
    pubkey_hex: String,
    label: Option<String>,
    addrs: Option<Vec<String>>,
) -> Result<bool, String> {
    let safe_node_id = validate_identifier("node_id", &node_id)?;
    let safe_label = match label.as_deref() {
        Some(l) if !l.trim().is_empty() => Some(validate_identifier("label", l)?),
        _ => None,
    };
    let validated_addrs = validate_socket_addrs(addrs.as_deref())?;
    let normalized_hex = normalize_pubkey_hex(&pubkey_hex)?;
    trusted_nodes_registry()
        .add(
            safe_node_id.clone(),
            normalized_hex.clone(),
            safe_label.clone(),
        )
        .map_err(|e| e.to_string())?;

    sync_mesh_trust_add(
        &safe_node_id,
        &normalized_hex,
        safe_label.as_deref(),
        validated_addrs.as_deref(),
    )?;
    Ok(true)
}

/// Untrust a mesh peer: remove its node_id from the local registry. Returns
/// whether a binding was actually removed.
#[command]
pub fn untrust_mesh_node(node_id: String) -> Result<bool, String> {
    let safe_node_id = validate_identifier("node_id", &node_id)?;
    let reg = trusted_nodes_registry();
    let pubkey_hex = reg
        .list()
        .ok()
        .and_then(|list| list.into_iter().find(|n| n.node_id == safe_node_id))
        .map(|n| n.pubkey_hex);
    let removed = reg.remove(&safe_node_id).map_err(|e| e.to_string())?;

    sync_mesh_trust_remove(&safe_node_id, pubkey_hex.as_deref());
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dto_maps_all_fields() {
        let node = vox_identity::TrustedNode {
            node_id: "abc".into(),
            pubkey_hex: "ff".into(),
            label: Some("forge".into()),
            added_at: "2026-01-01T00:00:00Z".into(),
        };
        let dto = TrustedNodeDto::from(node);
        assert_eq!(dto.node_id, "abc");
        assert_eq!(dto.pubkey_hex, "ff");
        assert_eq!(dto.label.as_deref(), Some("forge"));
        assert_eq!(dto.added_at, "2026-01-01T00:00:00Z");
    }

    #[test]
    fn trust_rejects_empty_node_id() {
        assert!(trust_mesh_node("  ".into(), "ff".into(), None, None).is_err());
    }

    #[test]
    fn untrust_rejects_empty_node_id() {
        assert!(untrust_mesh_node("".into()).is_err());
    }

    #[test]
    fn sync_mesh_trust_add_decodes_base64_and_preserves_hex_and_addrs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("mesh_trust.json");
        let key_bytes: [u8; 32] = std::array::from_fn(|i| i as u8);
        let key_b64 = base64::engine::general_purpose::STANDARD.encode(key_bytes);
        let expected_hex = bytes_to_lower_hex(&key_bytes);
        let upper_hex = expected_hex.to_ascii_uppercase();
        let initial_addrs = vec!["127.0.0.1:4242".to_string(), "[::1]:4242".to_string()];

        // Create row from 32-byte Base64 key + initial addrs.
        sync_mesh_trust_add_at(
            &path,
            "node-1",
            &key_b64,
            Some("forge"),
            Some(&initial_addrs),
        )
        .expect("base64 add should succeed");

        let rows: Vec<MeshTrustRow> =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("parse");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].endpoint_id, expected_hex);
        assert_eq!(rows[0].label.as_deref(), Some("forge"));
        assert_eq!(rows[0].addrs, initial_addrs);

        // Update with uppercase hex and None addrs — must normalize hex and preserve addrs.
        sync_mesh_trust_add_at(&path, "node-1", &upper_hex, Some("forge-2"), None)
            .expect("hex update with None addrs should succeed");

        let rows: Vec<MeshTrustRow> =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("parse");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].endpoint_id, expected_hex);
        assert_eq!(rows[0].label.as_deref(), Some("forge-2"));
        assert_eq!(rows[0].addrs, initial_addrs);

        // Update with empty addrs — must still preserve addrs.
        let empty: Vec<String> = Vec::new();
        sync_mesh_trust_add_at(
            &path,
            "node-1",
            &expected_hex,
            Some("forge-3"),
            Some(&empty),
        )
        .expect("hex update with empty addrs should succeed");

        let rows: Vec<MeshTrustRow> =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("parse");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].endpoint_id, expected_hex);
        assert_eq!(rows[0].label.as_deref(), Some("forge-3"));
        assert_eq!(rows[0].addrs, initial_addrs);
    }

    #[test]
    fn sync_mesh_trust_add_rejects_invalid_key_material() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("mesh_trust.json");
        let short_b64 = base64::engine::general_purpose::STANDARD.encode([1u8; 16]);

        for bad in [
            "",
            "   ",
            "verify-live",
            "abcd",
            &short_b64,
            "!!!not-base64!!!",
        ] {
            let res = sync_mesh_trust_add_at(&path, "verify-live", bad, None, None);
            assert!(res.is_err(), "expected error for invalid key {bad:?}");
        }
        assert!(
            !path.exists(),
            "mesh_trust.json must not be created when key validation fails"
        );
    }

    #[test]
    fn mesh_trust_path_respects_dot_vox_user_dir() {
        let synthetic_dir = Path::new("/tmp/custom-vox-home");
        assert_eq!(
            mesh_trust_path_from_dir(synthetic_dir),
            synthetic_dir.join("mesh_trust.json")
        );
        let actual = mesh_trust_path();
        assert_eq!(
            actual,
            vox_config::paths::dot_vox_user_dir().join("mesh_trust.json")
        );
    }

    #[test]
    fn validates_node_id_label_and_socket_addrs_and_sets_private_perms() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("mesh_trust.json");
        let key_hex = bytes_to_lower_hex(&[0x42u8; 32]);

        // Reject path traversal / control characters / oversized IDs
        assert!(sync_mesh_trust_add_at(&path, "../evil", &key_hex, None, None).is_err());
        assert!(sync_mesh_trust_add_at(&path, "bad\nid", &key_hex, None, None).is_err());
        let long_id = "a".repeat(129);
        assert!(sync_mesh_trust_add_at(&path, &long_id, &key_hex, None, None).is_err());

        // Reject malformed socket addresses
        let bad_addrs = vec!["not-an-addr".to_string()];
        assert!(
            sync_mesh_trust_add_at(&path, "node-ok", &key_hex, None, Some(&bad_addrs)).is_err()
        );

        // Valid write uses sandboxed level and 0o600 permissions on Unix
        let good_addrs = vec!["192.168.1.10:41920".to_string()];
        sync_mesh_trust_add_at(
            &path,
            "node-ok",
            &key_hex,
            Some("studio"),
            Some(&good_addrs),
        )
        .expect("valid add succeeds");
        let rows: Vec<MeshTrustRow> =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("parse");
        assert_eq!(rows[0].level, "sandboxed");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&path).expect("stat").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "mesh_trust.json must be owner-only (0600)");
        }

        // Removing by node_id + pubkey_hex works even when label differs from node_id.
        sync_mesh_trust_remove_at(&path, "node-ok", Some(&key_hex));
        let after: Vec<MeshTrustRow> =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("parse");
        assert!(
            after.is_empty(),
            "untrust must remove peer from mesh_trust.json when label != node_id"
        );
    }

    #[test]
    fn replacing_a_key_by_label_match_drops_native_trust() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("mesh_trust.json");
        let old = bytes_to_lower_hex(&[1u8; 32]);
        let new = bytes_to_lower_hex(&[2u8; 32]);
        let seed = |level: &str| {
            let rows = vec![MeshTrustRow {
                endpoint_id: old.clone(),
                label: Some("node-1".into()),
                level: level.into(),
                addrs: Vec::new(),
            }];
            std::fs::write(&path, serde_json::to_string(&rows).expect("json")).expect("seed");
        };
        let level_after = |key: &str| {
            sync_mesh_trust_add_at(&path, "node-1", key, None, None).expect("add");
            let rows: Vec<MeshTrustRow> =
                serde_json::from_str(&std::fs::read_to_string(&path).expect("read"))
                    .expect("parse");
            rows[0].level.clone()
        };

        seed("native");
        assert_eq!(level_after(&old), "native", "same key keeps native");
        seed("native");
        assert_eq!(level_after(&new), "sandboxed", "new key must not inherit");
    }
}
