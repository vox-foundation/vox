import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  RULES,
  denyMessage,
  detectHarness,
  evaluateCommand,
  extractCommand,
  formatDenyResponse,
} from './test-scope-hook.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const HOOK_PATH = path.join(__dirname, 'test-scope-hook.mjs');
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'scope-hook-'));
test.after(() => fs.rmSync(TMP, { recursive: true, force: true }));

function runHookCli(payload, env = {}) {
  try {
    const stdout = execFileSync(process.execPath, [HOOK_PATH], {
      input: JSON.stringify(payload),
      encoding: 'utf8',
      env: { ...process.env, FULL: '', CI: '', VOX_FULL_LOG: path.join(TMP, 'default.jsonl'), ...env },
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
    assert.equal(res.reason, denyMessage(res.rule));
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
    assert.equal(res.reason, denyMessage(res.rule));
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
  assert.equal(parsed.hookSpecificOutput.permissionDecisionReason, denyMessage('cargo-workspace'));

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
  assert.equal(parsed.reason, denyMessage('untargeted-vitest'));
  assert.equal(parsed.agent_message, denyMessage('untargeted-vitest'));
});

test('handles Antigravity run_command & call_mcp_tool Arguments.command payloads', () => {
  const agyPayload = {
    tool_name: 'run_command',
    tool_input: { CommandLine: 'cargo clippy --workspace' },
  };
  assert.equal(detectHarness(agyPayload), 'antigravity');
  const formatted = formatDenyResponse('antigravity', 'why');
  assert.equal(formatted.exitCode, 2);

  const out = runHookCli(agyPayload);
  assert.equal(out.exitCode, 2);
  assert.equal(out.stderr, denyMessage('cargo-workspace'));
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

const UI = 'pnpm --dir crates/vox-gui/ui';

/** Every rule: commands it blocks, and near misses that must stay possible. */
const RULE_TABLE = {
  'gh-run-rerun': {
    blocked: ['gh run rerun 123 --failed', 'gh -R o/r run rerun 123', 'gh run -R o/r rerun 123'],
    allowed: ['gh run view 123 --log-failed', 'gh run list', '~/dev/bin/ci-wait rerun o/r 1'],
  },
  'gh-workflow-run-ci': {
    blocked: [
      'gh workflow run ci.yml',
      'gh workflow run --ref my-branch ci.yml',
      'gh workflow run .github/workflows/ci.yml -f a=b',
      'gh workflow run CI',
    ],
    allowed: ['gh workflow run deploy-hetzner.yml', 'gh workflow view ci.yml', 'gh workflow run other-ci.yml'],
  },
  'git-empty-commit': {
    blocked: ['git -C . commit --allow-empty -m x', 'git commit -m x --allow-empty', 'cd a && git commit --allow-empty'],
    allowed: [
      'git commit -m "drop --allow-empty"',
      'git commit -m --allow-empty',
      'git commit --allow-empty-message -F msg.txt',
      'git log --grep commit --allow-empty',
    ],
  },
  'untargeted-playwright': {
    blocked: [
      `${UI} exec playwright test --project=chromium`,
      `${UI} exec playwright test --project chromium --workers 2`,
      `${UI} test:e2e`,
      `${UI} run test:e2e`,
      'npx playwright test',
      'playwright test',
    ],
    allowed: [
      `${UI} exec playwright test e2e/smoke.spec.ts --project=chromium`,
      `${UI} test:e2e e2e/smoke.spec.ts`,
      `${UI} exec playwright test --grep name`,
      `${UI} exec playwright test -g name`,
      `${UI} exec playwright test --last-failed`,
      `${UI} exec playwright test --list`,
      'npx playwright install chromium',
    ],
  },
  'cargo-mutants': {
    blocked: ['cargo mutants -p vox-db', 'cargo +stable mutants'],
    allowed: ['cargo mutants --list', 'cargo mutants --version'],
  },
  'clippy-without-package': {
    blocked: [
      'cargo clippy --all-targets -- -D warnings',
      'cargo clippy',
      'cargo clippy --manifest-path ./Cargo.toml',
      'cargo clippy -- -p vox-db',
    ],
    allowed: [
      'cargo clippy --manifest-path crates/vox-cargo-shim/Cargo.toml',
      'cargo --manifest-path=crates/vox-cargo-shim/Cargo.toml clippy',
      'cargo clippy --package=vox-db',
      'cargo clippy -p vox-db -- -D warnings',
      'cargo clippy --help',
    ],
  },
  'cargo-workspace': {
    blocked: ['cargo test --workspace', 'cargo clippy --workspace', '~/dev/bin/run-watched --stall 900 -- cargo test --workspace'],
    allowed: ['cargo test -p vox-db', '~/dev/bin/run-watched --stall 900 -- cargo test -p vox-db'],
  },
  'vox-pre-push-full': {
    blocked: ['vox ci pre-push --full', 'run-watched -- ./target/debug/vox ci pre-push --complete'],
    allowed: ['vox ci pre-push', 'vox ci check-changed'],
  },
  'local-act': { blocked: ['act pull_request'], allowed: ['echo act'] },
  'untargeted-vitest': {
    blocked: [`${UI} exec vitest run`],
    allowed: [`${UI} exec vitest related src/App.tsx --run`, 'test -f package.json'],
  },
  'lockf-without-timeout': {
    blocked: ['lockf -k ~/.cache/local-ci.lock cargo test -p vox-db'],
    allowed: ['timeout 600s lockf -k ~/.cache/local-ci.lock cargo test -p vox-db'],
  },
  'inline-script-spawn': {
    blocked: [`node -e "require('child_process').execSync('cargo test --workspace')"`],
    allowed: [`node -e "console.log('cargo test --workspace')"`],
  },
};

test('every rule blocks its commands, allows the near misses, and names the one check command', () => {
  assert.deepEqual(Object.keys(RULE_TABLE).sort(), Object.keys(RULES).sort());
  for (const [rule, { blocked, allowed }] of Object.entries(RULE_TABLE)) {
    assert.match(denyMessage(rule), /vox ci check-changed/);
    for (const cmd of blocked) {
      assert.equal(evaluateCommand(cmd, {}).rule, rule, cmd);
      // This rule is checked before FULL=1 counts, so its message must not offer FULL=1.
      const overridable = rule !== 'lockf-without-timeout';
      assert.equal(evaluateCommand(`FULL=1 ${cmd.replace(/^cd a && /, '')}`, {}).allow, overridable, cmd);
      assert.equal(/FULL=1/.test(denyMessage(rule)), overridable, rule);
    }
    for (const cmd of allowed) assert.deepEqual(evaluateCommand(cmd, {}), { allow: true }, cmd);
  }
});

function logOf(command, env = {}) {
  const log = path.join(fs.mkdtempSync(path.join(TMP, 'log-')), 'sub', 'full.jsonl');
  const out = runHookCli({ tool_name: 'Bash', tool_input: { command } }, { VOX_FULL_LOG: log, ...env });
  assert.deepEqual(out, { exitCode: 0, stdout: '', stderr: '' }, command);
  if (!fs.existsSync(log)) return [];
  if (process.platform !== 'win32') assert.equal(fs.statSync(log).mode & 0o777, 0o600);
  return fs.readFileSync(log, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
}

test('logs a command that only FULL=1 or CI=1 let through', () => {
  const [line, ...more] = logOf('FULL=1 GH_TOKEN=abc cargo test --workspace');
  assert.equal(more.length, 0);
  assert.deepEqual(
    { ...line, time: '' },
    { time: '', repo: process.cwd(), rule: 'cargo-workspace', command: 'cargo test --workspace' },
  );
  assert.ok(!Number.isNaN(Date.parse(line.time)));

  for (const [cmd, env] of [
    ['cargo test --workspace', { FULL: '1' }],
    ['cargo test --workspace', { CI: '1' }],
    ['CI=1 cargo test --workspace', {}],
    ['env GH_TOKEN=abc FULL=1 cargo test --workspace', {}],
    ['FULL=1 bash -c "GH_TOKEN=abc cargo test --workspace"', {}],
    ['bash -c "FULL=1 GH_TOKEN=abc cargo test --workspace"', {}],
  ]) {
    const lines = logOf(cmd, env);
    assert.equal(lines.length, 1, cmd);
    assert.equal(lines[0].command, 'cargo test --workspace', cmd);
  }
  assert.equal(logOf(`FULL=1 cargo test ${'x'.repeat(900)} --workspace`)[0].command.length, 300);
});

test('the log keeps flag names but no values, which can be secrets', () => {
  for (const [cmd, logged] of [
    ['act pull_request -s GITHUB_TOKEN=hush', 'act pull_request -s'],
    ['act -sGITHUB_TOKEN=hush --secret=A=hush --env hush', 'act -s --secret --env'],
    ['gh workflow run ci.yml -f token=hush', 'gh workflow run ci.yml -f'],
    [`node -e "require('child_process').execSync('T=hush cargo test --workspace')"`, 'node -e'],
    ['bash -c "act -s T=hush"', 'act -s'],
    ['lockf -k hush.lock cargo test --workspace', 'cargo test --workspace'],
  ]) {
    assert.equal(logOf(cmd, { FULL: '1' })[0].command, logged, cmd);
  }
});

test('logs nothing when nothing would have been blocked', () => {
  assert.deepEqual(logOf('FULL=1 cargo check -p vox-db'), []);
  assert.deepEqual(logOf('cargo check -p vox-db'), []);
});

test('a log that cannot be written never blocks a command', () => {
  const out = runHookCli(
    { tool_name: 'Bash', tool_input: { command: 'FULL=1 cargo test --workspace' } },
    { VOX_FULL_LOG: TMP },
  );
  assert.deepEqual(out, { exitCode: 0, stdout: '', stderr: '' });
});
