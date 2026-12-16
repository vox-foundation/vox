#!/usr/bin/env node
/**
 * Cross-harness PreToolUse scope guard (`scripts/ci/test-scope-hook.mjs`)
 *
 * Enforces fast, crate-scoped local verification across Claude Code, Cursor,
 * and Antigravity by blocking workspace-wide Cargo/Nextest/Clippy/check/build/doc,
 * full/complete `vox ci pre-push`, `act`, untargeted UI Vitest runs, and
 * un-timeouted `lockf`/`flock` `local-ci.lock` commands unless `FULL=1` or `CI=1`
 * is explicitly set as a leading env assignment on the command segment.
 */

import fs from 'node:fs';
import process from 'node:process';
import { pathToFileURL } from 'node:url';

export const DENY_MESSAGE =
  "Blocked workspace-wide local run without FULL=1. Scope to touched crate ('cargo nextest run -p <crate>' / 'cargo check -p <crate>') or 'pnpm --dir crates/vox-gui/ui exec vitest related <files> --run'. Prefix FULL=1 only on explicit request.";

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

function unwrapSegmentTokens(tokens, inheritedBypass = false) {
  let idx = 0;
  let bypass = inheritedBypass;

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

function hasUntargetedVitestTokens(tokens) {
  const cmdBase = tokens[0]?.split('/').pop() || '';
  if (cmdBase === 'pnpm' || cmdBase === 'pnpx' || cmdBase === 'npx') {
    let i = 1;
    while (i < tokens.length) {
      const t = tokens[i];
      if (t === '--dir' || t === '-C' || t === '--filter') {
        i += 2;
        continue;
      }
      if (t.startsWith('--dir=') || t.startsWith('-C=') || t.startsWith('-')) {
        i++;
        continue;
      }
      break;
    }
    if (i >= tokens.length) return false;
    let sub = tokens[i];
    if (sub === 'run' || sub === 'exec') {
      i++;
      if (i >= tokens.length) return false;
      sub = tokens[i];
    }
    if (sub === 'test') {
      const rest = tokens.slice(i + 1);
      const positional = rest.filter((t) => !t.startsWith('-') && t !== '--');
      return positional.length === 0;
    }
    if (sub === 'vitest') {
      return isVitestArgsUntargeted(tokens.slice(i + 1));
    }
    return false;
  }

  if (cmdBase === 'vitest') {
    return isVitestArgsUntargeted(tokens.slice(1));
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
  const positional = [];
  for (let i = 0; i < sub.length; i++) {
    const tok = sub[i];
    if (tok === '--') {
      positional.push(...sub.slice(i + 1));
      break;
    }
    if (tok.startsWith('-')) {
      if (!tok.includes('=') && valueFlags.has(tok) && i + 1 < sub.length) {
        i++;
      }
      continue;
    }
    positional.push(tok);
  }
  return positional.length === 0;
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

function checkSegment(rawSeg, env) {
  const rawTokens = tokenize(rawSeg);
  if (rawTokens.length === 0) return { allow: true };

  if (!hasTimeoutBeforeLockf(rawTokens)) {
    return { allow: false, reason: DENY_MESSAGE, rule: 'lockf-without-timeout' };
  }

  const { tokens, bypass } = unwrapSegmentTokens(rawTokens, env.FULL === '1' || env.CI === '1');
  if (bypass || tokens.length === 0) return { allow: true };

  const cmd = tokens[0];
  const base = cmd.split('/').pop();

  // Never block plain git/grep/echo metadata commands
  if (
    base === 'git' ||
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
    return { allow: true };
  }

  // Shell wrappers: recursively check inner script string
  if (base === 'bash' || base === 'sh' || base === 'zsh' || base === 'dash' || base === 'ksh') {
    for (let i = 1; i < tokens.length; i++) {
      if ((tokens[i] === '-c' || tokens[i] === '-lc' || tokens[i] === '-ec') && i + 1 < tokens.length) {
        return evaluateCommand(tokens[i + 1], env);
      }
    }
  }
  if (base === 'pwsh' || base === 'powershell' || base === 'powershell.exe') {
    for (let i = 1; i < tokens.length; i++) {
      const low = tokens[i].toLowerCase();
      if ((low === '-command' || low === '-c') && i + 1 < tokens.length) {
        return evaluateCommand(tokens.slice(i + 1).join(' '), env);
      }
      if (low === '-file' && i + 1 < tokens.length && tokens[i + 1].endsWith('vox-dev.ps1')) {
        const rest = tokens.slice(i + 2);
        if (rest.includes('ci') && rest.includes('pre-push') && (rest.includes('--full') || rest.includes('--complete'))) {
          return { allow: false, reason: DENY_MESSAGE, rule: 'vox-pre-push-full' };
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
        return { allow: false, reason: DENY_MESSAGE, rule: 'inline-script-spawn' };
      }
      return { allow: true };
    }
  }

  if (base === 'cargo' || base === 'cargo.exe') {
    const cargoRule = checkCargoTokens(tokens);
    if (cargoRule) return { allow: false, reason: DENY_MESSAGE, rule: cargoRule };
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
      return { allow: false, reason: DENY_MESSAGE, rule: 'vox-pre-push-full' };
    }
  }

  if (base === 'act') {
    return { allow: false, reason: DENY_MESSAGE, rule: 'local-act' };
  }

  if (hasUntargetedVitestTokens(tokens)) {
    return { allow: false, reason: DENY_MESSAGE, rule: 'untargeted-vitest' };
  }

  return { allow: true };
}

export function evaluateCommand(command, env = process.env) {
  if (!command || typeof command !== 'string') return { allow: true };
  if (env.FULL === '1' || env.CI === '1') return { allow: true };

  const segments = splitSegments(command);
  for (const rawSeg of segments) {
    const res = checkSegment(rawSeg, env);
    if (!res.allow) return res;
  }

  return { allow: true };
}

export function formatDenyResponse(harness, reason = DENY_MESSAGE) {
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
