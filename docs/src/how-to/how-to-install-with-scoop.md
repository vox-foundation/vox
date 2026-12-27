---
title: "Installing Vox with Scoop (Windows)"
description: "How to install Vox on Windows through the vox-foundation Scoop bucket, how the bucket is rendered from real release checksums, and the owner steps still required."
category: "How-To Guides"
status: "current"
topic: "installer"
domain: "platform"
authorship: "llm-assisted"
authorship_model: "claude-sonnet-5-5"
code_anchors:
  - "crates/vox-lsp/src/lib.rs"
  - "crates/vox-langtool/src/lib.rs"
  - "crates/vox-ml-cli/src/lib.rs"
---

# Installing Vox with Scoop (Windows)

<!-- kb:summary -->
Vox ships a Scoop bucket, `vox-foundation/scoop-vox`, with three manifests mirroring the minimal, default and full tiers. The manifests are not hand-written: the `Release - Scoop bucket` workflow renders them from the real `checksums.txt` of a published, stable release, re-hashes every downloaded zip, and refuses placeholder or mismatched hashes. Drafts and pre-releases are a no-op. The bucket repository does not exist yet; creating it and its token are owner steps listed below. Windows behaviour has not been run by the authors.
<!-- /kb:summary -->

## Install (once the bucket exists)

```text
scoop bucket add vox https://github.com/vox-foundation/scoop-vox
scoop install vox
```

| Manifest | Tier | Installs |
|---|---|---|
| `vox` | default | `vox`, `vox-lsp` |
| vox-minimal | minimal | `vox-langtool` |
| vox-full | full | `vox`, `vox-lsp`, `vox-ml-cli`, `voxup` |

Windows x64 only; the desktop app ships separately (see [Installing Vox](../reference/installation.md)).

## How the bucket is produced

- `packaging/scoop/render.rb` builds each manifest from `checksums.txt`. It fails closed on a missing asset, a malformed hash, or an all-zero/placeholder-looking hash, and with `--assets-dir` it re-computes each zip's SHA-256 and compares it to `checksums.txt`.
- `.github/workflows/release-scoop.yml` runs on `release: published` (or manually with a tag). It does nothing, with a notice, unless the tag is `vX.Y.Z` and the release is neither draft nor pre-release. It fails with a clear message if `SCOOP_BUCKET_TOKEN` is unset or the bucket repo is missing.
- The manifests' `checkver` is restricted to `v0.x.y` tags so stale milestone tags such as `v9.8` can never be picked up.

Proof level: `ruby packaging/scoop/render_test.rb` covers the JSON/hash logic and the checkver regex against the real tag list. Nothing here has been run on Windows, and the Scoop-side behaviour of `checkver` and `autoupdate` is unverified until the first real release.

## Owner steps (not done by CI)

1. Create the public repository `vox-foundation/scoop-vox`, seeded with `packaging/scoop/README.bucket.md` as its README, a `LICENSE` (Apache-2.0) and an empty `bucket/` directory.
2. Create a token with contents:write on that repo only and store it as the `SCOOP_BUCKET_TOKEN` secret in `vox-foundation/vox`.
3. Publish the v0.7.0 release (it is still a draft). The workflow then fills the bucket; for an already-published release, run it manually with the tag.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-package" -->
- **Crate:** `vox-package` · **Layer:** `L3` · **Kind:** `library` · **Manifest:** [`crates/vox-package/Cargo.toml`](../../../crates/vox-package/Cargo.toml) · **API:** [`vox-package`](../api/vox-package.generated.md)
- **Description:** Vox package manager: Vox.toml manifests, vox.lock, content-addressed artifact cache, registry client, dependency resolver.
<!-- openwiki:auto:end -->
