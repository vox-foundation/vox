import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const UI_SRC = resolve(__dirname, '../../..');

describe('no silent swallows, default session fallbacks, or unscoped terminal snapshots (SEAM-06)', () => {
  it('ChatTranscript contains zero sessionId ?? default fallbacks and zero empty .catch(() => {}) swallows', () => {
    const src = readFileSync(resolve(UI_SRC, 'components/surfaces/Chat/ChatTranscript.tsx'), 'utf8');
    expect(src).not.toMatch(/sessionId\s*\?\?\s*['"]default['"]/);
    expect(src).not.toMatch(/\.catch\(\(\)\s*=>\s*\{\s*\}\)/);
  });

  it('terminalBridge accepts explicit projectId on getTerminalBridgeState, publishTerminalSnapshot, and triggerManualTakeover', () => {
    const src = readFileSync(resolve(UI_SRC, 'lib/terminalBridge.ts'), 'utf8');
    expect(src).toMatch(/export function getTerminalBridgeState\(projectId\?:\s*string\s*\|\s*null\)/);
    expect(src).toMatch(/export function publishTerminalSnapshot\([\s\S]*?projectId\?:\s*string\s*\|\s*null/);
    expect(src).toMatch(/export function triggerManualTakeover\([\s\S]*?projectId\?:\s*string\s*\|\s*null/);
    expect(src).toMatch(/if\s*\(\s*targetKey\s*===\s*activeProjectKey\s*\)/);
    expect(src).not.toMatch(/\.catch\(\(\)\s*=>\s*\{\s*\}\)/);
  });

  it('prompt envelope and orchestration views contain zero default session fallbacks and zero empty .catch swallows', () => {
    const strictFiles = [
      'transport/promptEnvelopeRpc.ts',
      'components/surfaces/Chat/PromptEnvelopeInspectorModal.tsx',
      'components/surfaces/Chat/ChatSurface.tsx',
      'components/surfaces/Chat/ChatTerminalBlockCard.tsx',
      'components/surfaces/Concilium/ConciliumView.tsx',
      'components/surfaces/SubAgents/SubAgentsView.tsx',
      'components/surfaces/Activity/ActivitySurface.tsx',
      'components/surfaces/Tasks/TasksView.tsx',
      'components/surfaces/Approvals/ApprovalsView.tsx',
      'components/surfaces/Runs/RunsView.tsx',
      'components/surfaces/Flow/AgentFlow.tsx',
    ];
    for (const relPath of strictFiles) {
      const src = readFileSync(resolve(UI_SRC, relPath), 'utf8');
      expect(src, `${relPath} must not fall back to default session`).not.toMatch(
        /sessionId\s*\?\?\s*['"]default['"]/,
      );
      expect(src, `${relPath} must not swallow promise rejections`).not.toMatch(
        /\.catch\(\(\)\s*=>\s*\{\s*\}\)/,
      );
    }
  });
});
