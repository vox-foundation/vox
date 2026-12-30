---
title: "Explanation: Capabilities"
description: "Understanding the Capability-Gated Execution limits applied to workflows and agents."
category: "Concepts"
status: "current"
training_eligible: true

schema_type: "TechArticle"
code_anchors:
  - "crates/vox-compiler/src/lib.rs"
---

# Explanation: Capability-Gated Execution

Vox introduces a "Capability-Gated" mechanism inside its runtime. Because Vox orchestrates dynamic AI agent routines, the security model must assume that non-deterministic paths may attempt to invoke sensitive operations.

## The Execution Sandbox

When an Agent evaluates code, or when the orchestrator mounts an untrusted plugin process, it runs within a restrictive sandbox.

### Network Constraints
A sandboxed skill has no network access unless its manifest asks for it. The manifest's `NetworkPolicy` (`crates/vox-openclaw-runtime/src/manifest.rs`) defaults to `none`; `loopback` and `unrestricted` must be set explicitly, and `unrestricted` is meant only for operator-pinned trusted skills. There is no per-hostname allowlist.

### Filesystem Constraints
`std.fs` targets are strictly bounded to the workspace's `%TEMP%` alias and sandboxed virtual roots. If an LLM-invoked execution attempts:

```vox
fn read_secret_file() to Result[str] {
    std.fs.read("/etc/passwd")?
}
```

The runtime immediately terminates the WASI execution step with a Capability Violation.

### Database Constraints
All generated data abstractions via Codex are strongly typed. Agents cannot arbitrarily generate direct `db.query("DROP TABLE Users")` SQL statements because the `db.query` raw escape hatch is inherently hidden from the exposed `tool` capability domain by default. 

## Upgrading Capabilities

If you require an Agent or task to legitimately reach the outside network or modify sensitive tables, you establish explicit boundary `tool` functions that validate inputs using `@require` and encapsulate the permissioned operation securely.

```vox
tool "Upload telemetry data to approved vendor"
@require(auth.is_trusted(caller))
upload_telemetry(data: str) to Result[str] {
    // This runs in the Trusted context
    let res = std.http.post_json("https://trusted-vendor.com/ingest", data)?
    return Ok("uploaded")
}
```

---

**Related Content**:
- [Explanation: Security Model](expl-security.md)
- [How-To: System IO](../how-to/how-to-system-io.md)

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-capability-registry" -->
- **Crate:** `vox-capability-registry` · **Layer:** `L2` · **Kind:** `library` · **Manifest:** [`crates/vox-capability-registry/Cargo.toml`](../../../crates/vox-capability-registry/Cargo.toml) · **API:** [`vox-capability-registry`](../api/vox-capability-registry.generated.md)
- **Description:** Transport-independent capability registry (YAML SSOT) + Mens chat tool descriptors
<!-- openwiki:auto:end -->
