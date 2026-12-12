#!/bin/bash
# Observable live deployment & SHA-256 parity runner for vox (voxlang.org) via platform-ssot
set -euo pipefail
cd "$(dirname "$0")/.."
exec node --experimental-strip-types ${PLATFORM_REPO:?set PLATFORM_REPO to the private platform checkout}/scripts/sync-prod-observable.mjs --repo=vox "$@"
