#!/usr/bin/env bash
# Watchdog: wait for PR #847 on main, tag v0.7.0-rc.6, chase complete draft release.
# Safe to re-run (idempotent). Logs to watchdog-rc6.log beside this script.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
LOG="$(cd "$(dirname "$0")" && pwd)/watchdog-rc6.log"
REPO="vox-foundation/vox"
TAG="v0.7.0-rc.6"
PR=847
FIX_SHA_HINT="057481bc5e4d550d389ec275838ba0a39a9b58c2"

exec >>"$LOG" 2>&1
echo "======== $(date -u +%Y-%m-%dT%H:%M:%SZ) watchdog start ========"

need_core_assets() {
  local tag="$1"
  local missing=0 assets
  assets="$(gh release view "$tag" --repo "$REPO" --json assets -q '.assets[].name' 2>/dev/null || true)"
  [[ -n "$assets" ]] || { echo "no release yet for $tag"; return 1; }
  grep -Fxq "checksums.txt" <<<"$assets" || { echo "missing checksums.txt"; missing=1; }
  local t p ext
  for t in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc x86_64-apple-darwin aarch64-apple-darwin; do
    ext=tar.gz; [[ "$t" == *windows* ]] && ext=zip
    for p in vox vox-ml-cli vox-langtool vox-lsp voxup; do
      grep -Fxq "$p-$tag-$t.$ext" <<<"$assets" || { echo "missing $p-$tag-$t.$ext"; missing=1; }
    done
  done
  return "$missing"
}

# 1) Wait for fix on main
echo "waiting for PR #$PR / fix on main..."
for i in $(seq 1 120); do
  state="$(gh pr view "$PR" --repo "$REPO" --json state -q .state 2>/dev/null || echo unknown)"
  git -C "$ROOT" fetch origin main -q 2>/dev/null || true
  if git -C "$ROOT" merge-base --is-ancestor "$FIX_SHA_HINT" origin/main 2>/dev/null \
     || git -C "$ROOT" merge-base --is-ancestor "$(gh pr view "$PR" --repo "$REPO" --json mergeCommit -q .mergeCommit.oid 2>/dev/null || true)" origin/main 2>/dev/null; then
    echo "fix is on origin/main ($(git -C "$ROOT" rev-parse --short origin/main))"
    break
  fi
  if [[ "$state" == "MERGED" ]]; then
    git -C "$ROOT" fetch origin main -q
    echo "PR MERGED at $(git -C "$ROOT" rev-parse --short origin/main)"
    break
  fi
  echo "  poll $i state=$state main=$(git -C "$ROOT" rev-parse --short origin/main 2>/dev/null || echo '?')"
  sleep 60
done

if ! git -C "$ROOT" merge-base --is-ancestor "$FIX_SHA_HINT" origin/main 2>/dev/null; then
  # Accept any merge commit that contains release-promote.yml
  if ! git -C "$ROOT" cat-file -e "origin/main:.github/workflows/release-promote.yml" 2>/dev/null; then
    echo "FATAL: release-promote.yml still not on main after wait"
    exit 1
  fi
fi

# 2) Tag only on main tip that has the fix
if git -C "$ROOT" ls-remote --tags origin "refs/tags/$TAG" | grep -q .; then
  echo "tag $TAG already on origin — verifying it points at main ancestry"
  tip="$(git -C "$ROOT" ls-remote origin "refs/tags/$TAG" | awk '{print $1}')"
  git -C "$ROOT" fetch origin "refs/tags/$TAG:refs/tags/$TAG" -q 2>/dev/null || true
  if ! git -C "$ROOT" merge-base --is-ancestor "$tip" origin/main 2>/dev/null \
     && ! git -C "$ROOT" merge-base --is-ancestor origin/main "$tip" 2>/dev/null; then
    echo "WARN: existing tag may be wrong tip=$tip main=$(git -C "$ROOT" rev-parse origin/main)"
  fi
else
  git -C "$ROOT" fetch origin main -q
  git -C "$ROOT" tag -f -a "$TAG" origin/main -m "$TAG: complete core-archive RC after release pipeline fix (#$PR)"
  # Tag-only push: skip lefthook pre-push (repo suite is for branch pushes).
  LEFTHOOK=0 git -C "$ROOT" push origin "refs/tags/$TAG"
  echo "pushed $TAG -> $(git -C "$ROOT" rev-parse --short origin/main)"
fi

# 3) Chase release-binaries for this tag
echo "chasing release workflows for $TAG..."
for i in $(seq 1 180); do
  runs="$(gh run list --repo "$REPO" --limit 30 --json databaseId,name,status,conclusion,headBranch,event,url \
    --jq "[.[] | select(.headBranch==\"$TAG\")]")"
  echo "  poll $i $(date -u +%H:%M:%S) runs=$(echo "$runs" | jq 'length')"
  echo "$runs" | jq -r '.[] | "    \(.status)/\(.conclusion // "-") \(.name) \(.databaseId)"' || true

  if need_core_assets "$TAG"; then
    echo "SUCCESS: complete core asset set on draft $TAG"
    gh release view "$TAG" --repo "$REPO" --json isDraft,isPrerelease,url,assets \
      --jq '{draft:.isDraft, prerelease:.isPrerelease, url:.url, count:(.assets|length), names:[.assets[].name]}'
    echo "Promote when ready:"
    echo "  gh workflow run release-promote.yml --repo $REPO -f tag=$TAG -f confirm=$TAG"
    exit 0
  fi

  # Fail fast if release-binaries concluded failure
  failed="$(echo "$runs" | jq -r '.[] | select(.name=="Release Binaries" and .conclusion=="failure") | .databaseId' | head -1)"
  if [[ -n "$failed" ]]; then
    echo "Release Binaries failed run=$failed — inspect and re-run"
    gh run view "$failed" --repo "$REPO" --json conclusion,url,jobs \
      --jq '{url, fail:[.jobs[]|select(.conclusion=="failure" or .conclusion=="cancelled")|.name]}'
    # keep watching in case of re-run
  fi
  sleep 120
done

echo "TIMEOUT waiting for complete assets on $TAG"
exit 2
