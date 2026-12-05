#!/usr/bin/env node
/**
 * Cross-harness PreToolUse scope guard (`scripts/ci/test-scope-hook.mjs`)
 *
 * Enforces fast, crate-scoped local verification across Claude Code, Cursor,
 * and Antigravity by blocking workspace-wide Cargo/Nextest/Clippy, full/complete
 * `vox ci pre-push`, `act`, untargeted UI Vitest runs, and un-timeouted
 * `lockf ... local-ci.lock` commands unless `FULL=1` or `CI=1` is explicitly set.
 */

import fs from 'node:fs';
import process from 'node:process';
import { pathToFileURL } from 'node:url';

export const DENY_MESSAGE =
  "Blocked workspace-wide local run without FULL=1. Scope to touched crate ('cargo nextest run -p <crate>' / 'cargo check -p <crate>') or 'pnpm --dir crates/vox-gui/ui exec vitest related <files> --run'. Prefix FULL=1 only on explicit request.";

const SHELL_TOOL_NAMES = new Set([
  'Bash',
  'mcp__lean-ctx__ctx_shell',
  'Shell',
  'run_command',
  'shell',
  'ctx_shell',
]);

export function detectHarness(payload) {
  if (!payload || typeof payload !== 'object') return 'claude';
  if (
    payload.hook_event_name === 'preToolUse' ||
    typeof payload.cursor_version === 'string' ||
    payload.tool_name === 'Shell'
  ) {
    return 'cursor';
  }
  if (
    payload.tool_name === 'run_command' ||
    payload.toolName === 'run_command' ||
    typeof payload.CommandLine === 'string' ||
    typeof payload.tool_input?.CommandLine === 'string' ||
    typeof payload.input?.CommandLine === 'string'
  ) {
    return 'antigravity';
  }
  return 'claude';
}

export function extractToolName(payload) {
  if (!payload || typeof payload !== 'object') return '';
  return String(payload.tool_name ?? payload.toolName ?? '');
}

export function extractCommand(payload) {
  if (!payload || typeof payload !== 'object') return '';
  const cand = [
    payload.tool_input?.command,
    payload.tool_input?.CommandLine,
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
      segments.push(current.trim());
      current = '';
      i++;
      continue;
    }
    if (ch === ';' || ch === '|' || ch === '\n') {
      segments.push(current.trim());
      current = '';
      continue;
    }
    current += ch;
  }
  if (current.trim()) segments.push(current.trim());
  return segments;
}

function stripLeadingEnvAndWrappers(seg) {
  let s = seg.trim();
  while (/^[A-Za-z_][A-Za-z0-9_]*=(?:"[^"]*"|'[^']*'|\S+)\s+/.test(s)) {
    s = s.replace(/^[A-Za-z_][A-Za-z0-9_]*=(?:"[^"]*"|'[^']*'|\S+)\s+/, '');
  }
  const lockfMatch = s.match(/^(?:timeout\s+(?:-\S+\s+)*\S+\s+)?lockf\s+(?:-\S+\s+)*\S+\s+([\s\S]+)$/);
  if (lockfMatch) {
    s = lockfMatch[1].trim();
  }
  return s;
}

function isUntargetedVitestSegment(seg) {
  // pnpm [--dir ... | -C ...] test [args...]
  const pnpmTest = seg.match(
    /^pnpm\b(?:\s+(?:--dir|-C)\s+\S+|\s+-s)*\s+test(?:\s+([\s\S]*))?$/,
  );
  if (pnpmTest) {
    const rest = (pnpmTest[1] || '').trim();
    const tokens = rest ? rest.split(/\s+/) : [];
    const positional = tokens.filter((t) => !t.startsWith('-') && t !== '--');
    return positional.length === 0;
  }

  // vitest run ... (allow `vitest related` or explicit file/pattern positional arg)
  const vitestMatch = seg.match(
    /^(?:pnpm\b(?:\s+\S+)*?\s+(?:exec\s+)?|npx\s+)?vitest(?:\s+([\s\S]*))?$/,
  );
  if (!vitestMatch) return false;
  const rest = (vitestMatch[1] || '').trim();
  if (!rest) return true;
  const tokens = rest.split(/\s+/);
  if (tokens[0] === 'related') return false;
  const sub = tokens[0] === 'run' ? tokens.slice(1) : tokens;
  // Consume known value-taking flags so flag values are not mistaken for file args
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

export function evaluateCommand(command, env = process.env) {
  if (!command || typeof command !== 'string') return { allow: true };
  if (env.FULL === '1' || env.CI === '1') return { allow: true };
  if (/(?:^|[\s;&|])(?:FULL|CI)=1(?:\s|$)/.test(command)) return { allow: true };

  const segments = splitSegments(command);
  for (const rawSeg of segments) {
    // Check raw lockf ... local-ci.lock without timeout on this segment
    if (/\blockf\b[^\n]*local-ci\.lock\b/.test(rawSeg) && !/\btimeout\b/.test(rawSeg)) {
      return { allow: false, reason: DENY_MESSAGE, rule: 'lockf-without-timeout' };
    }

    const seg = stripLeadingEnvAndWrappers(rawSeg);
    if (!seg) continue;

    // Never block search/read/git metadata commands on quoted text
    if (/^(?:git|rg|grep|egrep|fgrep|echo|printf|cat|sed|awk|head|tail|node\s+-e)\b/.test(seg)) {
      continue;
    }

    if (/^cargo\s+(?:test|nextest\s+run|clippy|llvm-cov)\b[^\n]*\s--workspace(?:\s|$)/.test(seg)) {
      return { allow: false, reason: DENY_MESSAGE, rule: 'cargo-workspace' };
    }

    if (/^vox\s+ci\s+pre-push\b[^\n]*\s--(?:full|complete)(?:\s|$)/.test(seg)) {
      return { allow: false, reason: DENY_MESSAGE, rule: 'vox-pre-push-full' };
    }

    if (/^act(?:\s|$)/.test(seg)) {
      return { allow: false, reason: DENY_MESSAGE, rule: 'local-act' };
    }

    if (isUntargetedVitestSegment(seg)) {
      return { allow: false, reason: DENY_MESSAGE, rule: 'untargeted-vitest' };
    }
  }

  return { allow: true };
}

export function formatDenyResponse(harness, reason = DENY_MESSAGE) {
  if (harness === 'cursor') {
    return {
      exitCode: 0,
      stdout: JSON.stringify({
        permission: 'deny',
        decision: 'deny',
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
  // Claude Code PreToolUse JSON protocol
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
  if (toolName && !SHELL_TOOL_NAMES.has(toolName)) {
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
