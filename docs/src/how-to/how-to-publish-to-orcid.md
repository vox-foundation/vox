---
title: "How-To: Add a publication to your ORCID record"
description: "Authorize ORCID once, preview the exact work payload, and send it to the sandbox or production registry with vox db publication-orcid."
category: "How-To Guides"
status: "current"
topic: "scientia-research"
domain: "knowledge"
authorship: "llm-assisted"
authorship_model: "claude-sonnet-5-6"
schema_type: "HowTo"
code_anchors:
  - "contracts/cli/command-registry.yaml"
  - "contracts/config/env-vars.v1.yaml"
---

# How-To: Add a publication to your ORCID record

<!-- kb:summary -->
`vox db publication-orcid` adds or updates one prepared publication as a work on your own ORCID record. It uses the ORCID Member API with the `/activities/update` scope. The sandbox is the default, nothing is sent without `--confirm-send`, and a send is refused unless preflight, prior-art novelty, worthiness (including Socrates evidence) and two approvals all pass.
<!-- /kb:summary -->

## What ORCID requires

- Writing to a record needs **Member API** credentials and the user's three-step OAuth consent for `/activities/update`. The free Public API cannot write ([tutorial](https://info.orcid.org/documentation/api-tutorials/api-tutorial-add-and-update-data-on-an-orcid-record/)).
- **Sandbox** Member API credentials are free to anyone ([request](https://info.orcid.org/register-a-client-application-sandbox-member-api/)). **Production** Member API credentials are issued only to ORCID member organizations; individuals cannot get them ([FAQ](https://info.orcid.org/documentation/integration-and-api-faq/)).
- Production redirect URIs must be HTTPS.

## Sandbox walkthrough

1. Create a test record at <https://sandbox.orcid.org/register> using an `@mailinator.com` address, and verify it.
2. Request sandbox Member API credentials with the link above. Register the redirect URI `https://localhost/callback`. The page will not load after you grant access; the address bar still holds the code.
3. Store the client credentials (each command reads the value from stdin):

   ```bash
   vox secrets set VOX_ORCID_CLIENT_ID --stdin
   vox secrets set VOX_ORCID_CLIENT_SECRET --stdin
   ```

4. Authorize. Open the printed URL, sign in as the test record, and paste the redirected address back:

   ```bash
   vox db publication-orcid --login --redirect-uri https://localhost/callback
   ```

   The token is stored as `VOX_ORCID_TOKEN` and is never printed.

5. Prepare the publication, record prior art, then approve. Approvals are bound to the content digest, so approve last.

   ```bash
   vox scientia publication-prepare --publication-id my-finding --author "Your Name" \
     --human-meaningful-advance --human-ai-disclosure-complete path/to/finding.md
   vox db publication-novelty-fetch --publication-id my-finding --persist-metadata
   vox db publication-approve --publication-id my-finding --approver first-approver
   vox db publication-approve --publication-id my-finding --approver second-approver
   ```

   Pass the two `--human-*` flags only if they are true.

6. Preview. This sends nothing, and lists under `would_be_refused_because` anything still blocking:

   ```bash
   vox db publication-orcid --publication-id my-finding --url https://example.org/my-finding
   ```

7. Send to the sandbox, then check the record at sandbox.orcid.org:

   ```bash
   vox db publication-orcid --publication-id my-finding --url https://example.org/my-finding --confirm-send
   ```

   Running it again updates the same work instead of creating a second one.

Options: `--doi`, `--url`, `--year`, and `--work-type` (default `preprint`; see [ORCID work types](https://github.com/ORCID/orcid-model/blob/master/src/main/java/org/orcid/jaxb/model/common/WorkType.java)). A DOI or URL is required.

## Production

Only with production Member API credentials: replace the two client secrets, run `--login --production` with your registered HTTPS redirect URI, preview with `--production`, then add `--confirm-send`. A sandbox token is never used against production, and `VOX_ORCID_TOKEN` holds one environment at a time.
