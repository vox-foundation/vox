#!/usr/bin/env node
/**
 * Cross-harness PreToolUse scope guard (`scripts/ci/test-scope-hook.mjs`)
 *
 * Claude Code, Cursor and Antigravity call this before each shell command. It blocks the
 * commands in `RULES`: local runs that are wider than the diff, and commands that restart
 * hosted CI. A leading `FULL=1` or `CI=1` lets a command through and logs it.
 *
 * It stops habits, not intent: a command inside a script file is not seen. The lines of a
 * here-document count as commands, so such text can be blocked.
 */

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { pathToFileURL } from 'node:url';

/** Rule id to what was blocked and why. Each id has a row in the test's table. */
export const RULES = {
  'cargo-workspace': 'a cargo run over the whole workspace; hosted CI does that.',
  'vox-pre-push-full': 'the full or complete pre-push profile; hosted CI covers it.',
  'local-act': 'a local copy of the hosted workflows.',
  'untargeted-vitest': 'the whole UI test suite; name the test files.',
  'inline-script-spawn': 'an inline script that starts a workspace-wide run.',
  'lockf-without-timeout':
    'the shared build lock without a time limit; a stuck command would block every other repository.',
  'gh-run-rerun':
    'a CI rerun; it takes runners from other PRs and hides the cause. Read the failure first: `gh run view <id> --log-failed`.',
  'gh-workflow-run-ci': 'a manual start of the main CI workflow; a push starts it.',
  'git-empty-commit': 'an empty commit; it only restarts CI.',
  'untargeted-playwright': 'the whole Playwright suite; name a spec file or use --grep.',
  'cargo-mutants': 'a mutation run; the nightly workflow does that.',
  'clippy-without-package': 'clippy over the whole workspace; name the crate with -p.',
};

export function denyMessage(rule) {
  const ending =
    rule === 'lockf-without-timeout'
      ? 'Put `timeout 600s` in front. `vox ci check-changed` checks what your diff touches and needs no lock.'
      : 'Run `vox ci check-changed`: it checks what your diff touches. Put FULL=1 in front only when the owner asked for this run; it is logged.';
  return `Blocked: ${RULES[rule]} ${ending}`;
}

const SHELL_TOOL_NAME_RE =
  /^(?:Bash|Shell|run_command|ctx_shell|shell|ctx_execute|call_mcp_tool|mcp__.*__(?:ctx_)?shell)$/;

export function detectHarness(payload) {
  if (!payload || typeof payload !== 'object') return 'claude';
  const toolName = extractToolName(payload);
  if (
    payload.hook_event_name === 'preToolUse' ||
    typeof payload.cursor_version === 'string' ||
    toolName === 'Shell'
  ) {
    return 'cursor';
  }
  if (
    toolName === 'run_command' ||
    toolName === 'call_mcp_tool' ||
    toolName === 'ctx_shell' ||
    toolName === 'ctx_execute' ||
    typeof payload.CommandLine === 'string' ||
    typeof payload.tool_input?.CommandLine === 'string' ||
    typeof payload.input?.CommandLine === 'string' ||
    typeof payload.Arguments?.command === 'string' ||
    typeof payload.Arguments?.CommandLine === 'string'
  ) {
    return 'antigravity';
  }
  return 'claude';
}

export function extractToolName(payload) {
  if (!payload || typeof payload !== 'object') return '';
  return String(payload.tool_name ?? payload.toolName ?? payload.ToolName ?? '');
}

export function extractCommand(payload) {
  if (!payload || typeof payload !== 'object') return '';
  const cand = [
    payload.tool_input?.command,
    payload.tool_input?.CommandLine,
    payload.tool_input?.Arguments?.command,
    payload.tool_input?.Arguments?.CommandLine,
    payload.Arguments?.command,
    payload.Arguments?.CommandLine,
    payload.input?.command,
    payload.input?.CommandLine,
    payload.arguments?.command,
    payload.arguments?.CommandLine,
    payload.command,
    payload.CommandLine,
  ];
  for (const v of cand) {
    if (typeof v === 'string' && v.trim().length > 0) return v;
  }
  return '';
}

function splitSegments(cmd) {
  const segments = [];
  let current = '';
  let quote = null;
  let escape = false;
  for (let i = 0; i < cmd.length; i++) {
    const ch = cmd[i];
    if (escape) {
      current += ch;
      escape = false;
      continue;
    }
    if (ch === '\\' && quote !== "'") {
      current += ch;
      escape = true;
      continue;
    }
    if (quote) {
      current += ch;
      if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'") {
      quote = ch;
      current += ch;
      continue;
    }
    const two = cmd.slice(i, i + 2);
    if (two === '&&' || two === '||') {
      if (current.trim()) segments.push(current.trim());
      current = '';
      i++;
      continue;
    }
    if (ch === ';' || ch === '|' || ch === '\n') {
      if (current.trim()) segments.push(current.trim());
      current = '';
      continue;
    }
    current += ch;
  }
  if (current.trim()) segments.push(current.trim());
  return segments;
}

function tokenize(str) {
  const tokens = [];
  let cur = '';
  let quote = null;
  let escape = false;
  for (let i = 0; i < str.length; i++) {
    const ch = str[i];
    if (escape) {
      cur += ch;
      escape = false;
      continue;
    }
    if (ch === '\\' && quote !== "'") {
      escape = true;
      continue;
    }
    if (quote) {
      if (ch === quote) {
        quote = null;
      } else {
        cur += ch;
      }
      continue;
    }
    if (ch === '"' || ch === "'") {
      quote = ch;
      continue;
    }
    if (/\s/.test(ch)) {
      if (cur.length > 0) {
        tokens.push(cur);
        cur = '';
      }
      continue;
    }
    cur += ch;
  }
  if (cur.length > 0) tokens.push(cur);
  return tokens;
}

function parseLeadingEnv(tokens) {
  let idx = 0;
  let fullOrCi = false;
  while (idx < tokens.length && /^[A-Za-z_][A-Za-z0-9_]*=[\s\S]*$/.test(tokens[idx])) {
    if (/^(?:FULL|CI)=1$/.test(tokens[idx])) fullOrCi = true;
    idx++;
  }
  return { idx, fullOrCi };
}

function unwrapSegmentTokens(tokens) {
  let idx = 0;
  let bypass = false;

  while (idx < tokens.length) {
    const lead = parseLeadingEnv(tokens.slice(idx));
    if (lead.fullOrCi) bypass = true;
    idx += lead.idx;
    if (idx >= tokens.length) break;

    const cmd = tokens[idx];
    const base = cmd.split('/').pop();

    if (base === 'env') {
      idx++;
      while (idx < tokens.length) {
        const t = tokens[idx];
        if (t === '-u' || t === '--unset' || t === '-C' || t === '--chdir' || t === '-S') {
          idx += 2;
          continue;
        }
        if (t.startsWith('-')) {
          idx++;
          continue;
        }
        if (/^[A-Za-z_][A-Za-z0-9_]*=[\s\S]*$/.test(t)) {
          if (/^(?:FULL|CI)=1$/.test(t)) bypass = true;
          idx++;
          continue;
        }
        break;
      }
      continue;
    }

    if (base === 'command' || base === 'exec' || base === 'time' || base === 'nohup') {
      idx++;
      while (idx < tokens.length && tokens[idx].startsWith('-')) {
        if ((base === 'exec' && tokens[idx] === '-a') && idx + 1 < tokens.length) {
          idx += 2;
          continue;
        }
        idx++;
      }
      continue;
    }

    if (base === 'nice') {
      idx++;
      while (idx < tokens.length && tokens[idx].startsWith('-')) {
        if (tokens[idx] === '-n' && idx + 1 < tokens.length) idx += 2;
        else idx++;
      }
      continue;
    }

    if (base === 'timeout') {
      idx++;
      while (idx < tokens.length && tokens[idx].startsWith('-')) {
        if ((tokens[idx] === '-k' || tokens[idx] === '--kill-after' || tokens[idx] === '-s' || tokens[idx] === '--signal') && idx + 1 < tokens.length) {
          idx += 2;
        } else {
          idx++;
        }
      }
      if (idx < tokens.length) idx++; // duration token
      continue;
    }

    if (base === 'run-watched') {
      const end = tokens.indexOf('--', idx);
      if (end < 0) break;
      idx = end + 1;
      continue;
    }

    if (base === 'lockf' || base === 'flock') {
      idx++;
      while (idx < tokens.length && tokens[idx].startsWith('-')) {
        if ((tokens[idx] === '-t' || tokens[idx] === '-w') && idx + 1 < tokens.length) idx += 2;
        else idx++;
      }
      if (idx < tokens.length) idx++; // lockfile path
      continue;
    }

    break;
  }

  return { tokens: tokens.slice(idx), bypass };
}

function hasTimeoutBeforeLockf(tokens) {
  let sawTimeout = false;
  for (let i = 0; i < tokens.length; i++) {
    const base = tokens[i].split('/').pop();
    if (base === 'timeout') {
      sawTimeout = true;
      continue;
    }
    if (base === 'lockf' || base === 'flock') {
      const slice = tokens.slice(i + 1);
      if (slice.some((t) => t.includes('local-ci.lock'))) {
        return sawTimeout;
      }
    }
  }
  return true;
}

/** The tool or script that `pnpm`, `pnpx` or `npx` runs, with its arguments. */
function packageCommand(tokens) {
  const cmdBase = tokens[0]?.split('/').pop() || '';
  if (cmdBase !== 'pnpm' && cmdBase !== 'pnpx' && cmdBase !== 'npx') {
    return { tool: cmdBase, args: tokens.slice(1), script: '' };
  }
  let i = 1;
  while (i < tokens.length && tokens[i].startsWith('-')) {
    i += ['--dir', '-C', '--filter'].includes(tokens[i]) ? 2 : 1;
  }
  if (tokens[i] === 'run' || tokens[i] === 'exec') i++;
  const tool = tokens[i] ?? '';
  return { tool, args: tokens.slice(i + 1), script: tool };
}

/** Words that are neither flags nor the values of `valueFlags`. */
function positionals(args, valueFlags) {
  const out = [];
  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--') return [...out, ...args.slice(i + 1)];
    if (valueFlags.has(args[i])) i++;
    else if (!args[i].startsWith('-')) out.push(args[i]);
  }
  return out;
}

function hasUntargetedVitestTokens({ tool, args, script }) {
  if (script === 'test') return args.every((t) => t.startsWith('-'));
  return tool === 'vitest' && isVitestArgsUntargeted(args);
}

const PLAYWRIGHT_VALUE_FLAGS = new Set([
  '--project', '--config', '-c', '--reporter', '--workers', '-j', '--retries', '--repeat-each',
  '--timeout', '--global-timeout', '--max-failures', '--output', '--shard', '--trace', '--tsconfig',
  '--grep-invert', '-gv', '--ui-host', '--ui-port',
]);

function hasUntargetedPlaywrightTokens({ tool, args, script }) {
  let rest = args;
  if (tool === 'playwright' && args[0] === 'test') rest = args.slice(1);
  else if (script !== 'test:e2e') return false;
  if (rest.some((t) => /^(?:--grep(?:=.*)?|-g|--last-failed|--list|--help)$/.test(t))) return false;
  return positionals(rest, PLAYWRIGHT_VALUE_FLAGS).length === 0;
}

const GH_VALUE_FLAGS = new Set(['-R', '--repo', '-r', '--ref', '-f', '-F', '--field', '--raw-field']);

function checkGhTokens(tokens) {
  const [group, action, target = ''] = positionals(tokens.slice(1), GH_VALUE_FLAGS);
  if (group === 'run' && action === 'rerun') return 'gh-run-rerun';
  if (group === 'workflow' && action === 'run' && /^(?:CI|(?:.*\/)?ci\.yml)$/.test(target)) {
    return 'gh-workflow-run-ci';
  }
  return null;
}

function isEmptyCommit(tokens) {
  let i = 1;
  while (i < tokens.length && tokens[i].startsWith('-')) {
    i += ['-C', '-c', '--git-dir', '--work-tree'].includes(tokens[i]) ? 2 : 1;
  }
  if (tokens[i] !== 'commit') return false;
  for (i++; i < tokens.length && tokens[i] !== '--'; i++) {
    if (tokens[i] === '--allow-empty') return true;
    // The next word is a message or a file name, also after `-am`.
    if (/^(?:-[A-Za-z]*[mF]|--message|--file)$/.test(tokens[i])) i++;
  }
  return false;
}

function isVitestArgsUntargeted(args) {
  if (args.length === 0) return true;
  if (args[0] === 'related') return false;
  const sub = args[0] === 'run' ? args.slice(1) : args;
  const valueFlags = new Set([
    '--reporter',
    '--outputFile',
    '--config',
    '-c',
    '--root',
    '-r',
    '--dir',
    '--project',
    '--maxWorkers',
    '--minWorkers',
    '--pool',
    '--testTimeout',
    '--hookTimeout',
    '--bail',
    '--sequence',
    '--coverage.reporter',
    '--coverage.reportsDirectory',
    '--environment',
    '--mode',
    '-t',
    '--testNamePattern',
  ]);
  return positionals(sub, valueFlags).length === 0;
}

/** `-p`, `--package`, or a manifest other than the workspace's own, before `--`. */
function namesPackage(tokens) {
  const end = tokens.indexOf('--');
  const args = end < 0 ? tokens : tokens.slice(0, end);
  return args.some((t, i) => {
    if (/^(?:-p.*|--package(?:=.*)?)$/.test(t)) return true;
    const manifest = t === '--manifest-path' ? args[i + 1] : t.match(/^--manifest-path=(.*)$/)?.[1];
    return Boolean(manifest) && path.resolve(manifest) !== path.resolve('Cargo.toml');
  });
}

function checkCargoTokens(tokens) {
  let i = 1;
  if (i < tokens.length && tokens[i].startsWith('+')) i++;
  const globalValFlags = new Set(['--manifest-path', '--target-dir', '--color', '--config', '-C', '-Z']);
  while (i < tokens.length && tokens[i].startsWith('-')) {
    if (!tokens[i].includes('=') && globalValFlags.has(tokens[i]) && i + 1 < tokens.length) {
      i += 2;
    } else {
      i++;
    }
  }
  if (i >= tokens.length) return null;

  const sub = tokens[i];
  const rest = tokens.slice(i + 1);
  const hasWorkspaceScope = rest.some((t) => t === '--workspace' || t === '--all');

  if (
    sub === 'test' ||
    sub === 'clippy' ||
    sub === 'check' ||
    sub === 'build' ||
    sub === 'doc' ||
    sub === 't' ||
    sub === 'c' ||
    sub === 'b'
  ) {
    if (hasWorkspaceScope) return 'cargo-workspace';
  }
  const asksInfo = rest.some((t) => ['--list', '--help', '-h', '--version', '-V'].includes(t));
  if (sub === 'mutants' && !asksInfo) return 'cargo-mutants';
  if (sub === 'clippy' && !asksInfo && !namesPackage(tokens)) return 'clippy-without-package';
  if (sub === 'nextest' || sub === 'llvm-cov') {
    if (hasWorkspaceScope) return 'cargo-workspace';
  }
  if (sub === 'run' || sub === 'r') {
    const ddIdx = rest.indexOf('--');
    const after = ddIdx >= 0 ? rest.slice(ddIdx + 1) : rest;
    if (
      after.includes('ci') &&
      after.includes('pre-push') &&
      (after.includes('--full') || after.includes('--complete'))
    ) {
      return 'vox-pre-push-full';
    }
  }
  return null;
}

/** The words before the first flag, then flag names only: a value can be a secret. */
function withoutValues(tokens) {
  const first = tokens.findIndex((t) => t.startsWith('-'));
  if (first < 0) return tokens.join(' ');
  const flags = tokens
    .slice(first)
    .map((t) => t.match(/^(?:--[\w-]*|-\w)/)?.[0])
    .filter(Boolean);
  return [...tokens.slice(0, first), ...flags].join(' ');
}

/** The first rule that a segment breaks: `{ rule, command, bypass }`, or null. */
function checkSegment(rawSeg) {
  const rawTokens = tokenize(rawSeg);
  const { tokens, bypass } = unwrapSegmentTokens(rawTokens);
  const command = withoutValues(tokens);
  if (!hasTimeoutBeforeLockf(rawTokens)) {
    return { rule: 'lockf-without-timeout', command, bypass: false };
  }
  if (tokens.length === 0) return null;
  const inner = innerCommand(tokens);
  if (inner !== null) {
    const hit = findViolation(inner);
    return hit && { ...hit, bypass: bypass || hit.bypass };
  }
  const rule = ruleFor(tokens);
  return rule && { rule, command, bypass };
}

/** The first broken rule that nothing lets through, else the first one that was let through. */
function findViolation(command) {
  const hits = splitSegments(command).map(checkSegment).filter(Boolean);
  return hits.find((h) => !h.bypass) ?? hits[0] ?? null;
}

/** The command string that a shell wrapper runs, or null. */
function innerCommand(tokens) {
  const base = tokens[0].split('/').pop();
  if (['bash', 'sh', 'zsh', 'dash', 'ksh'].includes(base)) {
    const i = tokens.findIndex((t, idx) => idx > 0 && (t === '-c' || t === '-lc' || t === '-ec'));
    if (i > 0 && i + 1 < tokens.length) return tokens[i + 1];
  }
  if (base === 'pwsh' || base === 'powershell' || base === 'powershell.exe') {
    const i = tokens.findIndex((t, idx) => idx > 0 && /^(?:-command|-c)$/i.test(t));
    if (i > 0 && i + 1 < tokens.length) return tokens.slice(i + 1).join(' ');
  }
  return null;
}

function ruleFor(tokens) {
  const cmd = tokens[0];
  const base = cmd.split('/').pop();

  if (base === 'git') return isEmptyCommit(tokens) ? 'git-empty-commit' : null;
  if (base === 'gh') return checkGhTokens(tokens);

  // Never block plain grep/echo commands
  if (
    base === 'rg' ||
    base === 'grep' ||
    base === 'egrep' ||
    base === 'fgrep' ||
    base === 'echo' ||
    base === 'printf' ||
    base === 'cat' ||
    base === 'sed' ||
    base === 'awk' ||
    base === 'head' ||
    base === 'tail'
  ) {
    return null;
  }

  if (base === 'pwsh' || base === 'powershell' || base === 'powershell.exe') {
    for (let i = 1; i < tokens.length; i++) {
      const low = tokens[i].toLowerCase();
      if (low === '-file' && i + 1 < tokens.length && tokens[i + 1].endsWith('vox-dev.ps1')) {
        const rest = tokens.slice(i + 2);
        if (rest.includes('ci') && rest.includes('pre-push') && (rest.includes('--full') || rest.includes('--complete'))) {
          return 'vox-pre-push-full';
        }
      }
    }
  }

  // Inline node -e / python -c spawning workspace-wide runs
  if (base === 'node' || base === 'python' || base === 'python3') {
    const evalIdx = tokens.findIndex((t, idx) => idx > 0 && (t === '-e' || t === '--eval' || t === '-c'));
    if (evalIdx >= 0 && evalIdx + 1 < tokens.length) {
      const body = tokens[evalIdx + 1];
      const spawns = /(?:exec(?:Sync|File|FileSync)?|spawn(?:Sync)?|system|popen|run|subprocess\.[a-z_]+)\s*\(/i.test(
        body,
      );
      const workspaceRef =
        /(?:cargo\s+(?:test|nextest|clippy|check|build|doc|llvm-cov)\b[^\n]*--(?:workspace|all)\b|vox\s+ci\s+pre-push\b[^\n]*--(?:full|complete)\b|\bvitest\s+run\b|\bact\b)/.test(
          body,
        );
      if (spawns && workspaceRef) {
        return 'inline-script-spawn';
      }
      return null;
    }
  }

  if (base === 'cargo' || base === 'cargo.exe') {
    const cargoRule = checkCargoTokens(tokens);
    if (cargoRule) return cargoRule;
  }

  if (
    base === 'vox' ||
    base === 'vox.exe' ||
    base === 'vox-dev.sh' ||
    base === 'vox-dev.ps1'
  ) {
    const rest = tokens.slice(1);
    if (
      rest.includes('ci') &&
      rest.includes('pre-push') &&
      (rest.includes('--full') || rest.includes('--complete'))
    ) {
      return 'vox-pre-push-full';
    }
  }

  if (base === 'act') {
    return 'local-act';
  }

  const pkg = packageCommand(tokens);
  if (hasUntargetedVitestTokens(pkg)) return 'untargeted-vitest';
  if (hasUntargetedPlaywrightTokens(pkg)) return 'untargeted-playwright';

  return null;
}

/** `override` is set when only `FULL=1` or `CI=1` let the command through. */
export function evaluateCommand(command, env = process.env) {
  if (!command || typeof command !== 'string') return { allow: true };
  const hit = findViolation(command);
  if (!hit) return { allow: true };
  if (hit.bypass || env.FULL === '1' || env.CI === '1') {
    return { allow: true, override: { rule: hit.rule, command: hit.command } };
  }
  return { allow: false, reason: denyMessage(hit.rule), rule: hit.rule };
}

/** One JSON line per override. `command` has no assignments and no flag values. */
function logOverride({ rule, command }) {
  try {
    const file =
      process.env.VOX_FULL_LOG || path.join(os.homedir(), '.cache', 'vox', 'full-override.jsonl');
    const line = { time: new Date().toISOString(), repo: process.cwd(), rule, command: command.slice(0, 300) };
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.appendFileSync(file, `${JSON.stringify(line)}\n`, { mode: 0o600 });
  } catch {
    // The log is a trace, not a gate.
  }
}

export function formatDenyResponse(harness, reason) {
  if (harness === 'cursor') {
    return {
      exitCode: 0,
      stdout: JSON.stringify({
        block: true,
        permission: 'deny',
        decision: 'deny',
        reason,
        user_message: reason,
        agent_message: reason,
      }),
      stderr: '',
    };
  }
  if (harness === 'antigravity') {
    return {
      exitCode: 2,
      stdout: JSON.stringify({
        decision: 'deny',
        reason,
      }),
      stderr: `${reason}\n`,
    };
  }
  return {
    exitCode: 0,
    stdout: JSON.stringify({
      hookSpecificOutput: {
        hookEventName: 'PreToolUse',
        permissionDecision: 'deny',
        permissionDecisionReason: reason,
      },
    }),
    stderr: '',
  };
}

function main() {
  let raw = '';
  try {
    raw = fs.readFileSync(0, 'utf8');
  } catch {
    process.exit(0);
  }
  if (!raw || !raw.trim()) process.exit(0);

  let payload;
  try {
    payload = JSON.parse(raw);
  } catch {
    process.exit(0);
  }

  const toolName = extractToolName(payload);
  if (toolName && !SHELL_TOOL_NAME_RE.test(toolName)) {
    process.exit(0);
  }

  const command = extractCommand(payload);
  const verdict = evaluateCommand(command, process.env);
  if (verdict.allow) {
    if (verdict.override) logOverride(verdict.override);
    process.exit(0);
  }

  const harness = detectHarness(payload);
  const resp = formatDenyResponse(harness, verdict.reason);
  if (resp.stdout) process.stdout.write(`${resp.stdout}\n`);
  if (resp.stderr) process.stderr.write(resp.stderr);
  process.exit(resp.exitCode);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main();
}
