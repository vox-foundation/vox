#!/usr/bin/env bash
# Usage: bash scripts/bench-build.sh <label>
# Records graph size + cold/warm/no-op cargo check wall times to docs/ci/build-timings/v118/<label>.json
set -u
label="${1:?usage: bench-build.sh <label>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
out_dir="docs/ci/build-timings/v118"; mkdir -p "$out_dir"
tgt="${BENCH_TARGET_BASE:-/private/tmp/claude-501/s/084037738156/scratchpad}/bench-target-$label"
export CARGO_TARGET_DIR="$tgt"
rm -rf "$tgt"

meta="$(cargo metadata --format-version 1 2>/dev/null)"
members=$(jq '.workspace_members|length' <<<"$meta")
packages=$(jq '.resolve.nodes|length' <<<"$meta")
dups=$(cargo tree -d --workspace --prefix none 2>/dev/null | grep -E "^[A-Za-z0-9_-]+ v" | awk "{print \$1, \$2}" | sort -u | awk "{c[\$1]++} END{n=0; for(k in c) if(c[k]>1) n++; print n}")

# run <name> <timeout_s> <cmd...>: prints "seconds status"
run() {
  local name="$1" to="$2"; shift 2
  local s st=ok rc
  s=$(date +%s)
  /opt/homebrew/bin/timeout "${to}s" "$@" >"$out_dir/$label.$name.log" 2>&1
  rc=$?
  [ $rc -eq 124 ] && st=timeout
  [ $rc -ne 0 ] && [ $rc -ne 124 ] && st="fail($rc)"
  echo "$(( $(date +%s) - s )) $st"
}

read -r c1 s1 <<<"$(run cold_compiler 1500 cargo check -p vox-compiler --timings)"
cp "$tgt"/cargo-timings/cargo-timing.html "$out_dir/$label.cold_compiler.html" 2>/dev/null
rm -rf "$tgt"
read -r c2 s2 <<<"$(run cold_cli 1500 cargo check -p vox-cli --timings)"
cp "$tgt"/cargo-timings/cargo-timing.html "$out_dir/$label.cold_cli.html" 2>/dev/null
touch crates/vox-compiler/src/lib.rs
read -r c3 s3 <<<"$(run warm_incremental 1500 cargo check -p vox-cli)"
read -r c4 s4 <<<"$(run noop 600 cargo check -p vox-cli)"
rm -rf "$tgt"

jq -n --arg label "$label" --arg date "$(date -u +%FT%TZ)" \
  --argjson members "$members" --argjson packages "$packages" --argjson dups "$dups" \
  --argjson c1 "$c1" --arg s1 "$s1" --argjson c2 "$c2" --arg s2 "$s2" \
  --argjson c3 "$c3" --arg s3 "$s3" --argjson c4 "$c4" --arg s4 "$s4" \
  '{label:$label,date:$date,workspace_members:$members,resolved_packages:$packages,duplicate_crate_names:$dups,
    seconds:{cold_check_vox_compiler:{s:$c1,status:$s1},cold_check_vox_cli:{s:$c2,status:$s2},
             warm_incremental_vox_cli:{s:$c3,status:$s3},noop_vox_cli:{s:$c4,status:$s4}}}' \
  >"$out_dir/$label.json"
cat "$out_dir/$label.json"
