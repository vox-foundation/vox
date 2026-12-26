import React, { useState } from 'react';
import type { Agent } from '../../../types/dashboard';
import { voxTransport } from '../../../transport';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { ConciliumView } from '../Concilium/ConciliumView';

export interface GraphNode {
  id: string;
  label: string;
  phase: string;
  x: number;
  y: number;
}

export interface GraphEdge {
  from: string;
  to: string;
  flow: number;
}

export interface AgentGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface AgentFlowProps {
  agents: Agent[];
  graph?: AgentGraph;
  onSelect?: (id: string) => void;
  selectedId?: string;
}

/**
 * Durable Workflows (`vox workflow {ls, preview, signal, drain}`) + Agent Swimlanes (`ConciliumView`).
 * Phase 709 (`SURF-01`): restores honest durable workflow inspection alongside the sub-agent swimlane link.
 */
export function AgentFlow({ agents, onSelect, selectedId }: AgentFlowProps) {
  const [tab, setTab] = useState<'workflows' | 'swimlanes'>('swimlanes');
  const [output, setOutput] = useState<string>('');
  const [workflowRef, setWorkflowRef] = useState<string>('');
  const [signalName, setSignalName] = useState<string>('');
  const [busy, setBusy] = useState(false);

  const runWorkflow = async (label: string, path: string[], argv: string[] = []) => {
    setBusy(true);
    try {
      const res = await voxTransport.executeCommand(path, { __argv: argv });
      const text = [res?.stdout, res?.stderr].filter(Boolean).join('\n').trim();
      setOutput(text || `${label} exited with code ${res?.exit_code ?? 0}`);
    } catch (err) {
      setOutput(`${label} failed: ${sanitizeErrorForToast(err)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3" data-testid="flow-surface">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2">
        <div className="inline-flex items-center gap-1 rounded-lg border border-border-subtle bg-bg-elevated p-0.5">
          <button
            type="button"
            tabIndex={0}
            data-testid="flow-tab-workflows"
            aria-pressed={tab === 'workflows'}
            onClick={() => setTab('workflows')}
            className={`rounded-md px-3 py-1 font-display text-xs font-semibold ${
              tab === 'workflows' ? 'bg-brass/20 text-text-primary' : 'text-text-secondary hover:text-text-primary'
            }`}
          >
            Durable Workflows
          </button>
          <button
            type="button"
            tabIndex={0}
            data-testid="flow-tab-swimlanes"
            aria-pressed={tab === 'swimlanes'}
            onClick={() => setTab('swimlanes')}
            className={`rounded-md px-3 py-1 font-display text-xs font-semibold ${
              tab === 'swimlanes' ? 'bg-brass/20 text-text-primary' : 'text-text-secondary hover:text-text-primary'
            }`}
          >
            Sub-Agent Swimlanes
          </button>
        </div>
        <span className="font-mono text-[11px] text-text-muted">vox workflow ls</span>
      </div>

      {tab === 'swimlanes' ? (
        <ConciliumView
          initialFocus="swimlanes"
          legacyAgents={agents}
          selectedAgentId={selectedId}
          onSelectAgent={onSelect}
        />
      ) : (
        <div className="space-y-3 rounded-lg border border-border-subtle bg-bg-surface p-3" data-testid="durable-workflows-panel">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={() => void runWorkflow('workflow ls', ['workflow', 'ls'])}
              className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-xs font-semibold text-text-primary hover:border-brass disabled:opacity-50"
            >
              List Workflows
            </button>
            <input
              type="text"
              value={workflowRef}
              onChange={(e) => setWorkflowRef(e.target.value)}
              placeholder="workflow hash / run id"
              aria-label="Workflow hash or run id"
              className="h-7 rounded-md border border-border-subtle bg-bg-elevated px-2 font-mono text-xs text-text-primary"
            />
            <button
              type="button"
              disabled={busy || !workflowRef.trim()}
              onClick={() => void runWorkflow('workflow preview', ['workflow', 'preview'], [workflowRef.trim()])}
              className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-xs font-semibold text-text-primary hover:border-brass disabled:opacity-50"
            >
              Preview
            </button>
            <button
              type="button"
              disabled={busy || !workflowRef.trim()}
              onClick={() => void runWorkflow('workflow drain', ['workflow', 'drain'], [workflowRef.trim()])}
              className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-xs font-semibold text-text-primary hover:border-brass disabled:opacity-50"
            >
              Drain
            </button>
            <input
              type="text"
              value={signalName}
              onChange={(e) => setSignalName(e.target.value)}
              placeholder="signal name"
              aria-label="Workflow signal name"
              className="h-7 w-32 rounded-md border border-border-subtle bg-bg-elevated px-2 font-mono text-xs text-text-primary"
            />
            <button
              type="button"
              disabled={busy || !workflowRef.trim() || !signalName.trim()}
              onClick={() =>
                void runWorkflow('workflow signal', ['workflow', 'signal'], [workflowRef.trim(), signalName.trim()])
              }
              className="rounded-md border border-brass/50 bg-brass/15 px-2.5 py-1 text-xs font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
            >
              Send Signal
            </button>
          </div>
          <pre
            data-testid="durable-workflows-output"
            className="max-h-80 overflow-auto rounded-md border border-border-subtle bg-bg-base p-2.5 font-mono text-[11px] text-text-secondary whitespace-pre-wrap"
          >
            {output || 'Click "List Workflows" to inspect durable workflow content-hashes and drain state.'}
          </pre>
        </div>
      )}
    </div>
  );
}
