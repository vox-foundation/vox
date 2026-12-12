---
title: "crates.io release runbook"
description: "Owner runbook for publishing voxup and the plugin SDK crates to crates.io: token scope, the crates-io environment gate, first-publish order, and yanking."
category: "CI & Quality"
status: "current"
topic: "installer"
domain: "platform"
authorship: "llm-assisted"
authorship_model: "claude-sonnet-5-5"
training_eligible: false
schema_type: "TechArticle"
---

# crates.io release runbook

<!-- kb:summary -->
The release-crates workflow publishes nine crates (voxup and the plugin SDK closure) to crates.io on a plain version tag, in dependency order, only after the binary release succeeded. This runbook covers the owner steps: creating a scoped crates.io token, the protected crates-io environment with required reviewers, the gate variable that attests protection, the first-publish order, what dry-runs cannot verify, and how to yank. The workflow has not yet run end to end.
<!-- /kb:summary -->

`.github/workflows/release-crates.yml` publishes nine crates on a plain `vX.Y.Z` tag
(never `-rc`/`-test` tags): `vox-mesh-types vox-scaling-policy vox-bounded-fs vox-crypto
vox-secrets voxup vox-plugin-types vox-plugin-api vox-plugin-sdk`. A crates.io publish is
irreversible (you can only yank), so the workflow fails closed.

## What the workflow enforces

1. `guard`: tag equals the `Cargo.toml` workspace version and the tagged commit is on `main`.
2. `verify-order`: the `PUBLISH_ORDER` list is a valid dependency order of the
   `voxup` + `vox-plugin-sdk` first-party closure (`cargo metadata`). Add or remove a
   path dependency without updating the list and the run fails before anything publishes.
3. `await-binaries`: `release-binaries.yml` succeeded for the same commit (polls ~25 min;
   re-run the workflow later if binaries take longer). crates.io never gets a version with
   no binaries.
4. `publish`: needs the `crates-io` environment approval **and** the variable
   `CRATES_IO_GATE_CONFIRMED=true`. GitHub auto-creates a missing environment with no
   protection, so the variable is the owner's explicit attestation that the environment
   is protected. If the API lets the token read the environment, the job also fails when
   there is no `required_reviewers` rule. Whether `GITHUB_TOKEN` can read it was not
   verified; the workflow only warns when the read is refused.

## One-time owner setup (nothing here is automated)

1. crates.io: create an API token at <https://crates.io/settings/tokens>. Scopes:
   `publish-new` and `publish-update` only, crate pattern `vox-*` plus `voxup`, expiry of
   90 days or less. No `yank` scope; yank by hand with a separate token when needed.
2. GitHub: Settings, Environments, New environment `crates-io`.
   Add required reviewers (at least one person who is not the tag pusher), restrict
   deployment branches/tags to `v*`, and leave "Allow administrators to bypass" off.
3. In that environment add secret `CARGO_REGISTRY_TOKEN` (the token from step 1) and
   variable `CRATES_IO_GATE_CONFIRMED` = `true`. Set the variable only after step 2.
4. All nine crate names were free on crates.io when this was written; re-check before
   the first publish.

## First publish

Push `vX.Y.Z` from `main`. Once `guard`, `verify-order` and `await-binaries` are green,
approve the `publish` deployment. The job publishes in the listed order (leaf first),
skipping versions that already return 200 from the crates.io API. A non-200/404 answer
fails the job instead of guessing. If a run dies midway, fix the cause and re-run; finished
crates are skipped.

## Verification limits (honest)

- `cargo package --list` succeeds for all nine crates, and `cargo publish --dry-run` passes
  for the leaf `vox-mesh-types`. The other eight cannot be dry-run until their
  first-party dependencies exist on crates.io (Cargo resolves them from the index), so
  the first real run is the first full proof.
- The workflow has been linted with `actionlint` but never run end to end. Nothing about
  Windows or macOS publishing was tested; the job runs on Linux only.

## Yanking

`cargo yank --version X.Y.Z <crate>` (needs a token with the `yank` scope) hides a version
from new resolution without deleting it; `--undo` reverses it. Yank every crate of a bad
release, dependents first (reverse of the publish order), and ship a fixed patch version.
Content cannot be removed except by contacting the crates.io team.
