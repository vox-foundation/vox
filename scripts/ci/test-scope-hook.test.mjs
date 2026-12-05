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

test('blocks workspace-wide local commands across cargo, vox pre-push, act, vitest, and raw lockf', () => {
  const blocked = [
    'cargo test --workspace',
    'cargo nextest run --workspace --locked',
    'cargo clippy --workspace --all-targets -- -D warnings',
    'vox ci pre-push --full',
    'vox ci pre-push --complete',
    'act pull_request -j linux',
    'pnpm --dir crates/vox-gui/ui test',
    'pnpm -C crates/vox-gui/ui test',
    'pnpm --dir crates/vox-gui/ui exec vitest run --coverage',
    'vitest run',
    'lockf -k ~/.cache/local-ci.lock cargo nextest run -p vox-cli',
  ];
  for (const cmd of blocked) {
    const res = evaluateCommand(cmd, {});
    assert.equal(res.allow, false, `Expected deny for: ${cmd}`);
    assert.equal(res.reason, DENY_MESSAGE);
  }
});

test('allows crate-scoped, vitest related, fast pre-push, timeout-wrapped lockf, and FULL=1 commands', () => {
  const allowed = [
    'cargo check -p vox-arch-check --tests',
    'cargo nextest run -p vox-cli --profile ci-gate',
    'cargo clippy -p vox-cli -- -D warnings',
    'vox ci pre-push',
    'pnpm --dir crates/vox-gui/ui exec vitest related src/App.tsx --run',
    'pnpm --dir crates/vox-gui/ui exec vitest run src/lib/navigation.contract.test.ts',
    'timeout 120s lockf -k ~/.cache/local-ci.lock cargo nextest run -p vox-cli',
    'FULL=1 cargo test --workspace',
    'CI=1 cargo clippy --workspace',
    'rg "cargo test --workspace" scripts/',
    'git commit -m "chore: keep cargo test --workspace guarded"',
  ];
  for (const cmd of allowed) {
    const res = evaluateCommand(cmd, {});
    assert.equal(res.allow, true, `Expected allow for: ${cmd}`);
  }
});

test('handles Claude Code PreToolUse Bash & mcp__lean-ctx__ctx_shell payloads', () => {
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

test('handles Cursor preToolUse Shell payloads', () => {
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
  assert.equal(parsed.permission, 'deny');
  assert.equal(parsed.decision, 'deny');
  assert.equal(parsed.agent_message, DENY_MESSAGE);
});

test('handles Antigravity run_command payloads', () => {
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
});
