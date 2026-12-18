# Phase 646 human-checkpoint decisions

Both decided by the owner on 2026-12-18 ("you decide"), delegated to the assistant. Executors read this instead of stopping.

## 646-05 Task 1: README screenshot format -> `webp-mirrors`
README surface images become WebP mirrors named after shot ids (byte copies of the site's 1280 files, locked by hash).
Why: no second name list to drift from the SSOT, about 41 MB smaller, duplicates collapse.
Limit: do NOT push or sync to the public `vox-foundation/vox-axis` repo. Leave the exact sync commands in the 646-05 SUMMARY for the owner.

## 646-06 Task 1: out-of-date screenshots on PRs -> `advisory-on-pr`
`gui-tour-parity` warns (does not fail) when screenshots are older than GUI source; the scheduled bot opens a draft refresh PR.
Why: removes the 15-25 min manual recapture and 70-100 binary churn per GUI PR; the bot makes freshness autonomous.
Stays blocking: pixel tampering, missing/orphan/duplicate shots, missing alt text, resolution below 2x.
