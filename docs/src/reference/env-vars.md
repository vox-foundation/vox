---
title: "Environment variables (SSOT)"
description: "Canonical environment variables reference for the Vox platform; machine-generated from contracts/config/env-vars.v1.yaml."
category: "Language Reference"
status: current
training_eligible: true
code_anchors:
  - "contracts/config/env-vars.v1.yaml"
---

# Environment variables (SSOT)

The complete, authoritative environment variable reference is machine-generated from [`contracts/config/env-vars.v1.yaml`](../../../contracts/config/env-vars.v1.yaml).

👉 **[Environment variables (generated)](./env-vars.generated.md)**

See also:
- [Configuration keys (generated)](./config-keys.generated.md)
- [MCP tool catalog (generated)](./mcp-tools.generated.md)
- [CLI command surface (generated)](./cli-command-surface.generated.md)
- [Mens train defaults (generated)](./mens-train-defaults.generated.md)

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="env-vars:VOX_ROUTE_" -->
| Env Var | Description | Default / Notes |
|---|---|---|
| `VOX_ROUTE_ALLOW_LOCAL_MODEL_HTTP` | Override: allow local model HTTP lanes (Populi/Ollama/VoxLocal). | kind: `string` · owner: `vox-actor-runtime` |
| `VOX_ROUTE_ALLOW_NET` | Override: allow outbound network usage for route selection and provider calls. | kind: `string` · owner: `vox-actor-runtime` |
| `VOX_ROUTE_ALLOW_PROVIDER_NETWORK` | Override: allow remote provider API network lanes during route resolution. | kind: `string` · owner: `vox-actor-runtime` |
| `VOX_ROUTE_POLICY_PROFILE` | Routing capability policy profile selector (for example balanced or restricted). | kind: `string` · owner: `vox-actor-runtime` |
<!-- openwiki:auto:end -->
