---
title: "Grand Network Quickstart (Volunteer Compute)"
description: "Planned workflow for joining or hosting a federated Vox volunteer compute node (current shipped surface: vox populi up/down/serve/status/registry-snapshot)."
category: "How-To Guides"
status: "current"
code_anchors:
  - "contracts/cli/command-registry.yaml"
---

# Grand Network Quickstart

The Vox grand volunteer network lets you share spare GPU compute with trusted
peers — and consume theirs — with no central server, no token economy, and no
SaaS dependency. Federation is identity-first: signed `PublicAttestationManifest`
files, Gist-hosted, verified by anyone.

## Anti-goals

Before you start, note what this is _not_:

- No blockchain, no token.
- No automatic data sharing. Discovery publishing is opt-in and off by default.
- No transitive trust. Your node only trusts peers you explicitly register.

---

## Prerequisites

- Vox CLI installed (`vox --version` prints a version).
- A running `vox populi up` node (see [Populi reference](../reference/populi.md)).
- A GitHub account (for Gist-based manifest hosting — optional but recommended).

---

## Step 1 — Generate your node identity

When you first run `vox populi up`, a Mesh Federation Identity (Ed25519 key
pair) is generated automatically:

```sh
vox populi up --mode lan --public-mesh
```

Check your public key (planned CLI subcommand — not yet registered in `command-registry.yaml`; use `vox populi status` for current node info):

```sh
# Planned (not yet wired in CLI):
# vox populi identity show
```

---

## Step 2 — Publish your attestation manifest

The attestation manifest announces your node's capabilities and opt-in status
to potential peers. It is a signed JSON document you host yourself.

Preview the manifest without publishing (planned CLI subcommand — not yet registered in `command-registry.yaml`):

```sh
# Planned (not yet wired in CLI):
# vox populi attest publish --dry-run --task-kinds text_infer,image_gen
```

Publish to a target URL (e.g. a raw Gist URL):

```sh
# Planned (not yet wired in CLI):
# vox populi attest publish \
#   --task-kinds text_infer \
#   --target-url https://gist.githubusercontent.com/<user>/<gist-id>/raw/vox-manifest.json
```

Share this URL with peers who want to join your mesh.

---

## Step 3 — Join a peer's mesh

When a peer shares their invite URL or manifest URL, join them (planned CLI subcommand — not yet registered in `command-registry.yaml`):

```sh
# Planned (not yet wired in CLI):
# Direct manifest URL (HTTPS)
# vox populi join https://gist.githubusercontent.com/<peer>/<gist-id>/raw/vox-manifest.json
# Invite URL (with optional signature and label)
# vox populi join "vox-mesh://invite?manifest=<url>&label=Alice%27s+Node"
```

Dry-run first to preview:

```sh
# Planned (not yet wired in CLI):
# vox populi join <url> --dry-run
```

The peer's manifest URL is saved to `~/.vox/config.toml` under
`mesh.federation_peers.<node-id>`.

---

## Step 4 — Verify the peer is registered

```sh
# Planned (not yet wired in CLI):
# vox populi federation list
```

---

## Step 5 — Enable opt-in discovery publishing (optional)

Discovery publishing lets your node broadcast utilisation telemetry to the
Atlas Findings index. It is **disabled by default**:

```toml
# ~/.vox/config.toml
[mesh.discovery_publishing]
enabled = false   # change to true to opt in
```

When enabled and built with `--features mesh-discovery-publish`, the populi
daemon aggregates `vox.workflow.*` telemetry into `ProviderAtlasFinding`
observations every 5 minutes and publishes them to your attestation URL.

---

## Troubleshooting

| Symptom | Likely cause |
|---------|-------------|
| `VoxMeshFederationSigningKey not configured` | Run `vox populi up` first to generate the key. |
| `fetch manifest ... returned 404` | Check the manifest URL is publicly accessible. |
| `attestation manifest: no --target-url provided` | Pass `--target-url` or use `--dry-run`. |

---

## See also

- [Populi reference](../reference/populi.md)
- [Mesh and language distribution SSOT](../architecture/mesh-and-language-distribution-ssot-2026.md)
- Planned CLI help surfaces (not yet registered in `command-registry.yaml`): `attest --help`, `join --help` under `vox populi`.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-populi" -->
- **Crate:** `vox-populi` · **Layer:** `L3` · **Kind:** `library` · **Manifest:** [`crates/vox-populi/Cargo.toml`](../../../crates/vox-populi/Cargo.toml) · **API:** [`vox-populi`](../api/vox-populi.generated.md)
- **Description:** Vox Populi: multi-node worker registry, HTTP control plane, and Mens native ML (Burn / Candle QLoRA).

| Kind | Symbol | Source Anchor |
|---|---|---|
| `fn` | `populi_enabled_from_env` | [`crates/vox-populi/src/lib.rs#L17-L25`](../../../crates/vox-populi/src/lib.rs#L17-L25) |
| `struct` | `PopuliEnv` | [`crates/vox-populi/src/lib.rs#L29-L50`](../../../crates/vox-populi/src/lib.rs#L29-L50) |
| `fn` | `populi_env_resolved` | [`crates/vox-populi/src/lib.rs#L55-L98`](../../../crates/vox-populi/src/lib.rs#L55-L98) |
| `fn` | `populi_advertise_gpu_effective` | [`crates/vox-populi/src/lib.rs#L102-L120`](../../../crates/vox-populi/src/lib.rs#L102-L120) |
| `fn` | `normalize_http_control_base` | [`crates/vox-populi/src/lib.rs#L127-L143`](../../../crates/vox-populi/src/lib.rs#L127-L143) |
| `fn` | `populi_env` | [`crates/vox-populi/src/lib.rs#L165-L207`](../../../crates/vox-populi/src/lib.rs#L165-L207) |
| `fn` | `populi_scope_id_from_env` | [`crates/vox-populi/src/lib.rs#L211-L216`](../../../crates/vox-populi/src/lib.rs#L211-L216) |
| `fn` | `wall_clock_unix_ms` | [`crates/vox-populi/src/lib.rs#L220-L222`](../../../crates/vox-populi/src/lib.rs#L220-L222) |
| `fn` | `resolve_vox_toml_best_effort` | [`crates/vox-populi/src/lib.rs#L241-L247`](../../../crates/vox-populi/src/lib.rs#L241-L247) |
| `fn` | `node_record_for_current_process` | [`crates/vox-populi/src/lib.rs#L251-L329`](../../../crates/vox-populi/src/lib.rs#L251-L329) |
| `fn` | `publish_local_registry_best_effort` | [`crates/vox-populi/src/lib.rs#L332-L339`](../../../crates/vox-populi/src/lib.rs#L332-L339) |
| `fn` | `populi_registration_record_for_process` | [`crates/vox-populi/src/lib.rs#L343-L352`](../../../crates/vox-populi/src/lib.rs#L343-L352) |

_Showing top 12 of 14 exported symbols from [`crates/vox-populi/src/lib.rs`](../../../crates/vox-populi/src/lib.rs)._
<!-- openwiki:auto:end -->
