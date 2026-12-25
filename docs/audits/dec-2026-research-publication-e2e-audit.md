---
title: "Research to publication end-to-end audit (December 2026)"
description: "Stage-by-stage audit of research, Socrates and novelty gates, chat-to-finding extraction and every publication channel, with offline payloads and open gaps."
category: "Audits"
topic: "scientia-publication"
domain: "scientia"
authorship: llm
authorship_model: "claude-sonnet-5-6"
---

# Research to publication end-to-end audit (December 2026)

<!-- kb:summary -->
This audit follows a research result from the research engine, through the Socrates, novelty and publish gates, to each publication channel. It records what was actually run, gives the offline payload for every channel that has one, names the command that would publish live, and lists the gaps. Nothing was published and no publication credentials were used. Social channels are the largest gap: this repository builds a handoff payload but never sends it.
<!-- /kb:summary -->

## Ledger

Paths are under `crates/`. PASS means the named tests ran and passed here; it does not mean a live service accepted anything. Run ids refer to [Test runs](#test-runs).

| Stage | Entry point | Gate it enforces | Tests (run id) | Status |
|---|---|---|---|---|
| Research run, claim extraction | `vox-research-shim/src/research/orchestrator/pipeline.rs:33` | Claim extraction and verification | R1 | PASS |
| Research doc draft and publish (to the repo) | `vox-orchestrator-mcp/src/gui_ops/research.rs:834` | Slug path-traversal rejection; no Socrates or novelty check | R2 | PASS |
| LLM bridge | `vox-orchestrator-mcp/src/llm_bridge/infer.rs:263` | Model routing and budget | R2 | PASS |
| Socrates chat gate | `vox-orchestrator-mcp/src/chat_socrates_meta.rs:790` | Risk decision from grounding, contradiction, coverage | R2 | PASS |
| Socrates evidence into worthiness | `vox-publisher/src/scientia_evidence/worthiness.rs:56` | Missing evidence is discounted | P1 | PASS (fixed, F1) |
| Novelty and prior art | `vox-publisher/src/publication_preflight/mod.rs:373` | High lexical overlap is a preflight error | P2 | PASS |
| Preflight and worthiness score | `vox-publisher/src/publication_worthiness.rs:200` | Score and red lines | P3 | PASS |
| Chat to finding | `vox-scientia/src/producers/chat_claims.rs:116` | Two of: identifier, quantity, causal wording | S1 | PASS |
| Nanopub build and review | `vox-scientia/src/review_flow.rs:163` | Human approval bound to the content digest | S1 | PASS (test server not contacted) |
| Publish gate | `vox-publisher/src/gate.rs:145` | Two approvers, armed flag, database | P4 | GAP (G2, G3) |
| Social channels | `vox-publisher/src/publisher/mod.rs:23`, `handoff.rs:76` | Publish gate only | P6 | GAP (G1) |
| Hacker News | `vox-publisher/src/publisher/mod.rs:229` | Human must open the link | P6 | PASS (fixed, F3) |
| RSS | `vox-publisher/src/adapters/rss.rs:9` | Duplicate guid skip | P6 | PASS (fixed, F2) |
| GitHub release or discussion | `vox-publisher/src/adapters/github.rs:10` | Publish gate only | no adapter test found | UNVERIFIED |
| ORCID work | `vox-publisher/src/scholarly/orcid_works.rs:222` | iD format check | P5 | GAP (G5) |
| Zenodo, Software Heritage, arXiv | `vox-publisher/src/scholarly/`, `submission/arxiv.rs:9` | Two approvers for submit | P7 | PASS |
| OpenReview | `vox-publisher/src/scholarly/openreview.rs` | Two approvers for submit | P7 (mock only) | UNVERIFIED (G7) |
| OSF | `vox-publisher/src/scholarly/osf.rs` | Two approvers for submit | P7 | PASS |
| Crossref deposit | `vox-publisher/src/scholarly/crossref_deposit.rs` | Refuses a manifest without a DOI | P7 | GAP (fixed F4; G6 open) |
| ResearchGate | `vox-publisher/src/adapters/researchgate.rs:5` | Returns "manual action required" | none | UNVERIFIED |
| crates.io | `vox-publisher/src/publisher/mod.rs` | Live path returns "not implemented" | none | GAP |

## Test runs

Each was run with `cargo nextest run` under `timeout`.

| Id | Command | Result |
|---|---|---|
| P1 | `-p vox-publisher -E 'test(scientia_evidence)'` | 9 passed (before F1 added its test) |
| P2 | `-p vox-publisher -E 'test(novelty) + test(prior_art)'` | 32 passed |
| P3 | `-p vox-publisher -E 'test(preflight) + test(worthiness)'` | 34 passed |
| P4 | `-p vox-publisher -E 'test(gate::)'` | 8 passed |
| P5 | `-p vox-publisher -E 'test(orcid)'` | 12 passed |
| P6 | `-p vox-publisher -E 'test(handoff) + test(publish) + test(dry_run) + test(route) + test(rss)'` | 17 passed |
| P7 | `-p vox-publisher -E 'test(zenodo) + test(openreview) + test(crossref) + test(osf) + test(arxiv) + test(software_heritage)'` | 33 passed |
| all | `-p vox-publisher` (after the four fixes) | 263 passed, 0 skipped |
| S1 | `-p vox-scientia -E 'test(chat_claims) + test(nanopub) + test(review)'` | 57 passed |
| R1 | `-p vox-research-shim -E 'test(claims) + test(verif)'` | 36 passed |
| R2 | `-p vox-orchestrator-mcp -E 'test(research) + test(llm_bridge) + test(scientia) + test(news) + test(socrates) + test(publish)'` | 252 passed |
| C1 | `-p vox-cli-research -E 'test(publication) + test(nanopub) + test(dry_run)'` | 10 passed |

P1 to P7 ran before fixes F1 to F4; the `all` row is the run that covers the fixed code.

## Fixed in this change

Each test failed before its fix.

| Id | What was wrong | Test |
|---|---|---|
| F1 | Socrates rows with no parsed metadata counted as zero risk and raised reliability (0.80 to 0.93) | `socrates_rows_without_parsed_metadata_count_as_missing` |
| F2 | `]]>` in a body cut off the RSS description | `rss_description_survives_cdata_terminator_in_body` |
| F3 | A live Hacker News "publish" only built a link but reported success, so the item could be marked published | `live_hacker_news_is_not_reported_as_published` |
| F4 | Crossref deposit invented a DOI under Zenodo's `10.5281` prefix when the manifest had none | `submit_without_doi_is_refused_before_any_request` |

## Dry-run payloads

One file per channel in [`dry-run/`](dry-run/). They were produced by the crate's builders, or by its adapters pointed at a loopback mock, using a made-up manifest, placeholder tokens and a throwaway nanopub key. The generator was a temporary test and is not committed. The files predate fix F4; the Crossref file shows the invented DOI that F4 now refuses.

The social files (`twitter`, `reddit`, `youtube`, `discord`, `bluesky`, `mastodon`, `linkedin`, `opencollective`, `hacker_news`) are the handoff document, not a request to the platform. This repository contains no request body for those platforms. ResearchGate and crates.io have no payload.

## To publish live

None of these were run. Each scholarly submit needs two different approvers first: `vox db publication-approve --publication-id <ID> --approver <NAME>`.

| Channel | Command |
|---|---|
| Zenodo | `vox db publication-submit-local --publication-id <ID> --adapter zenodo` |
| Zenodo plus Software Heritage | `vox db publication-archive-run --publication-id <ID> --production --publish` |
| OpenReview | `vox db publication-submit-local --publication-id <ID> --adapter openreview` |
| OSF | `vox db publication-submit-local --publication-id <ID> --adapter osf` |
| Crossref | `vox db publication-submit-local --publication-id <ID> --adapter crossref` |
| arXiv | No API deposit; upload the staging bundle by hand |
| Nanopub (test server only) | `VOX_NANOPUB_TEST_SERVER=1 vox scientia publication-nanopub-build --publication-id <ID> --claim-id <N> --publish-test-server` |
| RSS, GitHub | MCP tool `vox_scientia_publication_publish` with `{"publication_id":"<ID>","dry_run":false}` (also needs publishing armed) |
| Twitter, Reddit, YouTube, Discord, Bluesky, Mastodon, LinkedIn, Open Collective | Nothing sends them. The same MCP tool only records "handed off" |
| Hacker News | Open the submit link returned by the same tool |
| ORCID, ResearchGate, crates.io | No command |

`vox db publication-publish` cannot publish live (G2).

## Gaps

| Id | Where | What is wrong | How to prove it | Smallest fix |
|---|---|---|---|---|
| G1 | `vox-publisher/src/publisher/mod.rs:119` | Channels report `queued:vox-ops-syndication` but nothing is queued; `export_syndication_handoff_json` (`vox-cli-research/src/scientia.rs:598`) has no caller, so there is no export command either | Publish live against a mock and assert a request arrives | Add an export command, or POST the handoff to `vox-ops-syndication` |
| G2 | `vox-cli-research/src/db_cli/publication_subcommands.rs:437`, `:453` | `--dry-run` defaults to true as a plain switch, so `publication-publish` and `publication-retry-failed` can never be live, although `docs/src/reference/cli.md` describes a live run | Parse `--dry-run false` and assert `dry_run == false` | `action = ArgAction::Set` with an explicit value. Left open: it opens a live path, which is an owner decision |
| G3 | `vox-orchestrator-mcp/src/scientia_tools/syndication.rs:131`, `vox-cli-research/src/db/publication/route.rs:45`, `vox-orchestrator/src/services/news.rs:127`, `vox-publisher/src/scholarly/external/submit.rs` | No publish path runs preflight, so novelty and Socrates findings do not block publication | Approve and arm an item with a high-overlap novelty bundle; assert it is refused | Call preflight inside the shared gate. Spans several crates and changes policy |
| G4 | `route.rs:66`, `syndication.rs:159`, `news.rs:182` | The worthiness floor is skipped when the score cannot be computed, even with enforcement on | Enforce, make the contract unreadable, assert refusal | Treat a missing score as below the floor, in all three places (three crates) |
| G5 | `vox-publisher/src/scholarly/orcid_works.rs:222` | The ORCID client has tests but no production caller | `rg upsert_receipt crates --glob '*.rs'` shows only tests | Add an `orcid` scholarly adapter; needs a per-user token flow |
| G6 | `vox-publisher/src/scholarly/crossref_deposit.rs:102` | The whole author name is sent as `<surname>`; the posted date is the submit date | Build XML for "Ada Lovelace" and assert given name and surname | Carry structured names in the manifest rather than splitting a string |
| G7 | `vox-publisher/src/openreview_api_types.rs:61` | The request sends an empty `note` and puts `content` at the top level. Suspected wrong for OpenReview API 2; not checked against the service | Submit to an OpenReview development venue | Move `content` into `note` once confirmed |

## Decisions

- G2 and G3 change what can reach the public, so they are left for the owner.
- G4 is a small fix but spans three crates, outside this change's one-crate rule.
