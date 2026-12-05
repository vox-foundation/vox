import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  DENY_MESSAGE,
  detectHarness,
  evaluateCommand,
  extractCommand,
  formatDenyResponse,
} from './test-scope-hook.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const HOOK_PATH = path.join(__dirname, 'test-scope-hook.mjs');

function runHookCli(payload, env = {}) {
  try {
    const stdout = execFileSync(process.execPath, [HOOK_PATH], {
      input: JSON.stringify(payload),
      encoding: 'utf8',
      env: { ...process.env, ...env },
    });
    return { exitCode: 0, stdout: stdout.trim(), stderr: '' };
  } catch (err) {
    return {
      exitCode: err.status ?? 1,
      stdout: String(err.stdout || '').trim(),
      stderr: String(err.stderr || '').trim(),
    };
  }
}

test('blocks workspace-wide local commands across cargo, vox pre-push, act, vitest, and lockf/flock', () => {
  const blocked = [
    'cargo test --workspace',
    'cargo +nightly test --workspace',
    'cargo --locked check --workspace',
    'cargo build --all',
    'cargo doc --workspace --no-deps',
    'cargo t --workspace',
    'cargo nextest run --workspace --locked',
    'cargo llvm-cov nextest --workspace',
    'cargo clippy --workspace --all-targets -- -D warnings',
    'cargo run -p vox-cli -- ci pre-push --full',
    './target/debug/vox ci pre-push --complete',
    './scripts/vox-dev.sh ci pre-push --full',
    'pwsh -File scripts/windows/vox-dev.ps1 ci pre-push --complete',
    'vox ci pre-push --full',
    'vox ci pre-push --complete',
    'act pull_request -j linux',
    'pnpm --dir crates/vox-gui/ui test',
    'pnpm --dir=crates/vox-gui/ui test',
    'pnpm --dir crates/vox-gui/ui run test',
    'pnpm -C crates/vox-gui/ui test',
    'pnpm --dir crates/vox-gui/ui exec vitest run --coverage',
    'pnpm --dir crates/vox-gui/ui exec vitest run --bail 1',
    'vitest run',
    'lockf -k ~/.cache/local-ci.lock cargo nextest run -p vox-cli',
    'flock ~/.cache/local-ci.lock cargo nextest run -p vox-cli',
    'lockf -k ~/.cache/local-ci.lock timeout 600s cargo nextest run -p vox-cli',
  ];
  for (const cmd of blocked) {
    const res = evaluateCommand(cmd, {});
    assert.equal(res.allow, false, `Expected deny for: ${cmd}`);
    assert.equal(res.reason, DENY_MESSAGE);
  }
});

test('blocks bypass attempts via shell wrappers, env wrappers, echo FULL=1 tricks, and inline spawns', () => {
  const bypasses = [
    'echo FULL=1 && cargo test --workspace',
    'env cargo clippy --workspace',
    'bash -c "cargo test --workspace"',
    'sh -c "vox ci pre-push --full"',
    'pwsh -Command "cargo build --workspace"',
    'timeout 600s env RUSTC_WRAPPER=sccache cargo test --all',
    `node -e "require('child_process').execSync('cargo test --workspace')"`,
    `python3 -c "import subprocess; subprocess.run('cargo clippy --workspace', shell=True)"`,
  ];
  for (const cmd of bypasses) {
    const res = evaluateCommand(cmd, {});
    assert.equal(res.allow, false, `Expected deny for bypass: ${cmd}`);
    assert.equal(res.reason, DENY_MESSAGE);
  }
});

test('allows crate-scoped, vitest related, fast pre-push, timeout-wrapped lockf, and leading FULL=1 commands', () => {
  const allowed = [
    'cargo check -p vox-arch-check --tests',
    'cargo +stable clippy -p vox-cli --all-targets -- -D warnings',
    'cargo nextest run -p vox-cli --profile ci-gate',
    'vox ci pre-push',
    './target/debug/vox ci pre-push --ci',
    'pnpm --dir crates/vox-gui/ui exec vitest related src/App.tsx --run',
    'pnpm --dir crates/vox-gui/ui exec vitest run src/lib/navigation.contract.test.ts',
    'timeout 120s lockf -k ~/.cache/local-ci.lock cargo nextest run -p vox-cli',
    'timeout 120s flock ~/.cache/local-ci.lock cargo nextest run -p vox-cli',
    'FULL=1 cargo test --workspace',
    'env FULL=1 cargo test --workspace',
    'CI=1 cargo clippy --workspace',
    'rg "cargo test --workspace" scripts/',
    'git commit -m "chore: keep cargo test --workspace guarded"',
    `node -e "console.log('cargo test --workspace')"`,
  ];
  for (const cmd of allowed) {
    const res = evaluateCommand(cmd, {});
    assert.equal(res.allow, true, `Expected allow for: ${cmd}`);
  }
});

test('handles Claude Code PreToolUse Bash & mcp__*__ctx_shell payloads', () => {
  const claudeDeny = runHookCli({
    hook_event_name: 'PreToolUse',
    tool_name: 'Bash',
    tool_input: { command: 'cargo test --workspace' },
  });
  assert.equal(claudeDeny.exitCode, 0);
  const parsed = JSON.parse(claudeDeny.stdout);
  assert.equal(parsed.hookSpecificOutput.hookEventName, 'PreToolUse');
  assert.equal(parsed.hookSpecificOutput.permissionDecision, 'deny');
  assert.equal(parsed.hookSpecificOutput.permissionDecisionReason, DENY_MESSAGE);

  const ctxShellDeny = runHookCli({
    hook_event_name: 'PreToolUse',
    tool_name: 'mcp__lean-ctx__ctx_shell',
    tool_input: { command: 'vox ci pre-push --complete' },
  });
  assert.equal(ctxShellDeny.exitCode, 0);
  assert.equal(JSON.parse(ctxShellDeny.stdout).hookSpecificOutput.permissionDecision, 'deny');

  const claudeAllow = runHookCli({
    hook_event_name: 'PreToolUse',
    tool_name: 'Bash',
    tool_input: { command: 'cargo nextest run -p vox-arch-check' },
  });
  assert.equal(claudeAllow.exitCode, 0);
  assert.equal(claudeAllow.stdout, '');
});

test('handles Cursor preToolUse Shell payloads with block & reason', () => {
  const cursorPayload = {
    hook_event_name: 'preToolUse',
    tool_name: 'Shell',
    tool_input: { command: 'pnpm --dir crates/vox-gui/ui test' },
  };
  assert.equal(detectHarness(cursorPayload), 'cursor');
  assert.equal(extractCommand(cursorPayload), 'pnpm --dir crates/vox-gui/ui test');

  const out = runHookCli(cursorPayload);
  assert.equal(out.exitCode, 0);
  const parsed = JSON.parse(out.stdout);
  assert.equal(parsed.block, true);
  assert.equal(parsed.permission, 'deny');
  assert.equal(parsed.decision, 'deny');
  assert.equal(parsed.reason, DENY_MESSAGE);
  assert.equal(parsed.agent_message, DENY_MESSAGE);
});

test('handles Antigravity run_command & call_mcp_tool Arguments.command payloads', () => {
  const agyPayload = {
    tool_name: 'run_command',
    tool_input: { CommandLine: 'cargo clippy --workspace' },
  };
  assert.equal(detectHarness(agyPayload), 'antigravity');
  const formatted = formatDenyResponse('antigravity');
  assert.equal(formatted.exitCode, 2);

  const out = runHookCli(agyPayload);
  assert.equal(out.exitCode, 2);
  assert.equal(out.stderr, DENY_MESSAGE);
  assert.equal(JSON.parse(out.stdout).decision, 'deny');

  const mcpCallPayload = {
    tool_name: 'call_mcp_tool',
    Arguments: { command: 'cargo check --workspace' },
  };
  assert.equal(extractCommand(mcpCallPayload), 'cargo check --workspace');
  const outMcp = runHookCli(mcpCallPayload);
  assert.equal(outMcp.exitCode, 2);
  assert.equal(JSON.parse(outMcp.stdout).decision, 'deny');
});
