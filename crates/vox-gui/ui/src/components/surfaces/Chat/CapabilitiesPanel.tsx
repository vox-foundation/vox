import React, { useState } from 'react';
import { Icon } from '../../ui/Icons';

export type CapabilityPrecedence = 'gsd_primary' | 'brainstorm_upstream' | 'standard' | 'shadowed_by_gsd';
export type CapabilityTriggerMode = 'auto_trigger' | 'pinned_on' | 'manual_slash_only' | 'disabled';
export type CapabilitySyncState = 'in_sync' | 'pull_available' | 'push_candidate' | 'conflict' | 'local_only';

export interface CapabilitySkillItem {
  id: string;
  name: string;
  precedence: CapabilityPrecedence;
  triggerMode: CapabilityTriggerMode;
  syncState: CapabilitySyncState;
  active: boolean;
  estimatedTokens: number;
  passRateLiftPct?: number | null;
  suggestedTweak?: string | null;
  instructions: string;
  scopeFilter?: string;
}

export interface CapabilityMcpItem {
  id: string;
  name: string;
  toolCount: number;
  estimatedTokens: number;
  active: boolean;
}

export interface CapabilitySpokeItem {
  id: string;
  vramMb: number;
  active: boolean;
  prewarmed?: boolean;
}

export interface CapabilitiesPanelProps {
  skills: CapabilitySkillItem[];
  mcpServers: CapabilityMcpItem[];
  spokes: CapabilitySpokeItem[];
  onUnloadSkill?: (id: string) => void;
  onTriggerModeChange?: (id: string, mode: CapabilityTriggerMode) => void;
  onSaveOverlay?: (id: string, instructions: string, scopeFilter: string) => void;
  onUnloadMcp?: (id: string) => void;
  onEvictSpoke?: (id: string) => void;
  defaultExpanded?: boolean;
}

const PRECEDENCE_LABEL: Record<CapabilityPrecedence, string> = {
  gsd_primary: 'GSD Primary',
  brainstorm_upstream: 'Brainstorm Pre-GSD',
  standard: 'Standard',
  shadowed_by_gsd: 'Shadowed',
};

const SYNC_LABEL: Record<CapabilitySyncState, string> = {
  in_sync: 'Synced',
  pull_available: 'Update ready',
  push_candidate: 'Ready to share',
  conflict: 'Conflict',
  local_only: 'Local',
};

const TRIGGER_OPTIONS: Array<{ value: CapabilityTriggerMode; label: string }> = [
  { value: 'auto_trigger', label: 'Auto-Trigger' },
  { value: 'pinned_on', label: 'Pinned On' },
  { value: 'manual_slash_only', label: 'Manual / Slash Only' },
  { value: 'disabled', label: 'Disabled' },
];

/**
 * Collapsible Capabilities & Skills panel docked inside the Chat Tab rail.
 * Obeys zero-emoji, plain-English tooltip ("What it is" & "Why it exists"), and
 * narrow-split wrapping standards.
 */
export function CapabilitiesPanel({
  skills,
  mcpServers,
  spokes,
  onUnloadSkill,
  onTriggerModeChange,
  onSaveOverlay,
  onUnloadMcp,
  onEvictSpoke,
  defaultExpanded = false,
}: CapabilitiesPanelProps) {
  const [expanded, setExpanded] = useState(defaultExpanded);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftInstructions, setDraftInstructions] = useState('');
  const [draftScope, setDraftScope] = useState('');

  const activeSkillsCount = skills.filter((s) => s.active).length;
  const activeMcpCount = mcpServers.filter((m) => m.active).length;
  const activeSpokeCount = spokes.filter((sp) => sp.active).length;

  const startEdit = (skill: CapabilitySkillItem) => {
    setEditingId(skill.id);
    setDraftInstructions(skill.instructions);
    setDraftScope(skill.scopeFilter ?? '');
  };

  const commitEdit = (id: string) => {
    onSaveOverlay?.(id, draftInstructions, draftScope);
    setEditingId(null);
  };

  return (
    <section
      data-testid="chat-capabilities-panel"
      aria-label="Capabilities and skills"
      className="flex min-w-0 flex-col rounded-lg border border-border-subtle bg-overlay-subtle"
    >
      <button
        type="button"
        data-testid="chat-capabilities-toggle"
        aria-expanded={expanded}
        title="What it is: Controls active skills, connected tool servers, and local specialist adapters. Why it exists: Keeps your context window lean and lets you override automatic routing."
        onClick={() => setExpanded((v) => !v)}
        className="flex w-full min-w-0 items-center justify-between gap-2 px-2 py-1.5 text-left text-[11px] font-medium text-text-primary transition hover:bg-overlay-subtle"
      >
        <span className="flex min-w-0 items-center gap-1.5">
          {expanded ? (
            <Icon.chevronDown width={12} height={12} aria-hidden="true" />
          ) : (
            <Icon.chevronUp width={12} height={12} className="rotate-90" aria-hidden="true" />
          )}
          <span className="truncate">Capabilities &amp; Skills</span>
        </span>
        <span className="shrink-0 font-mono text-[11px] text-text-muted">
          {activeSkillsCount}S · {activeMcpCount}M · {activeSpokeCount}A
        </span>
      </button>

      {expanded && (
        <div className="flex min-w-0 flex-col gap-2 border-t border-border-subtle p-2 text-[11px]">
          {/* Skills list */}
          <div className="flex min-w-0 flex-col gap-1.5">
            <div
              className="flex items-center justify-between text-[11px] uppercase tracking-[0.06em] text-text-muted"
              title="What it is: Task guidance modules available to this chat. Why it exists: GSD leads execution while Brainstorm stays available before planning."
            >
              <span>Skills</span>
              <span className="font-mono">{skills.length}</span>
            </div>

            {skills.length === 0 ? (
              <p className="text-text-muted">No skills loaded yet.</p>
            ) : (
              skills.map((skill) => {
                const isEditing = editingId === skill.id;
                const usefulnessText =
                  skill.passRateLiftPct == null
                    ? 'Unproven'
                    : `${skill.passRateLiftPct >= 0 ? '+' : ''}${Math.round(skill.passRateLiftPct)}% pass lift`;

                return (
                  <div
                    key={skill.id}
                    data-testid={`capability-skill-${skill.id}`}
                    className="flex min-w-0 flex-col gap-1 rounded-md border border-border-subtle bg-surface-primary/40 p-1.5"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-1">
                      <span className="truncate font-mono font-semibold text-text-primary">
                        {skill.name}
                      </span>
                      <div className="flex flex-wrap items-center gap-1">
                        <span
                          title="What it is: Priority rule when workflows overlap. Why it exists: Prevents competing instructions between GSD and older workflows."
                          className="rounded border border-border-subtle bg-overlay-subtle px-1 py-0.5 text-[10px] text-text-secondary"
                        >
                          {PRECEDENCE_LABEL[skill.precedence]}
                        </span>
                        <span
                          title="What it is: Sync state with your shared brPrompts library. Why it exists: Keeps portable prompts aligned without overwriting local rules."
                          className="rounded border border-border-subtle bg-overlay-subtle px-1 py-0.5 text-[10px] text-text-muted"
                        >
                          {SYNC_LABEL[skill.syncState]}
                        </span>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-1 text-[10px] text-text-muted">
                      <span
                        title="What it is: Measured impact on first-try task success. Why it exists: Unproven skills show honestly until real outcomes are logged."
                        className="font-mono"
                      >
                        {usefulnessText} · {skill.estimatedTokens.toLocaleString()} tok
                      </span>
                      <div className="flex flex-wrap items-center gap-1">
                        <select
                          aria-label={`Trigger mode for ${skill.name}`}
                          data-testid={`capability-trigger-${skill.id}`}
                          value={skill.triggerMode}
                          title="What it is: Controls when this skill loads. Why it exists: Prevents irrelevant skills from consuming context space."
                          onChange={(e) =>
                            onTriggerModeChange?.(skill.id, e.target.value as CapabilityTriggerMode)
                          }
                          className="rounded border border-border-subtle bg-overlay-subtle px-1 py-0.5 text-[10px] text-text-primary"
                        >
                          {TRIGGER_OPTIONS.map((opt) => (
                            <option key={opt.value} value={opt.value}>
                              {opt.label}
                            </option>
                          ))}
                        </select>
                        <button
                          type="button"
                          data-testid={`capability-edit-${skill.id}`}
                          title="What it is: Local overlay editor. Why it exists: Lets you tailor instructions for this repo without dirtying shared upstream prompts."
                          onClick={() => (isEditing ? setEditingId(null) : startEdit(skill))}
                          className="rounded border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 text-[10px] text-text-secondary hover:text-text-primary"
                        >
                          {isEditing ? 'Cancel' : 'Edit'}
                        </button>
                        {skill.active && onUnloadSkill && (
                          <button
                            type="button"
                            data-testid={`capability-unload-skill-${skill.id}`}
                            title="What it is: Unloads this active skill lease. Why it exists: Immediately frees context tokens when a task phase finishes."
                            onClick={() => onUnloadSkill(skill.id)}
                            className="rounded border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 text-[10px] text-text-secondary hover:text-text-primary"
                          >
                            Unload
                          </button>
                        )}
                      </div>
                    </div>

                    {skill.suggestedTweak && (
                      <div className="rounded border border-brass/30 bg-brass/10 px-1.5 py-0.5 text-[10px] text-text-secondary">
                        Suggested tweak: {skill.suggestedTweak}
                      </div>
                    )}

                    {isEditing && (
                      <div className="flex flex-col gap-1 border-t border-border-subtle pt-1">
                        <input
                          type="text"
                          aria-label={`Scope filter for ${skill.name}`}
                          value={draftScope}
                          onChange={(e) => setDraftScope(e.target.value)}
                          placeholder="Repo or domain scope filter (optional)"
                          className="rounded border border-border-subtle bg-overlay-subtle px-1.5 py-1 text-[10px] text-text-primary"
                        />
                        <textarea
                          aria-label={`Overlay instructions for ${skill.name}`}
                          value={draftInstructions}
                          onChange={(e) => setDraftInstructions(e.target.value)}
                          rows={3}
                          className="rounded border border-border-subtle bg-overlay-subtle px-1.5 py-1 font-mono text-[10px] text-text-primary"
                        />
                        <div className="flex justify-end gap-1">
                          <button
                            type="button"
                            data-testid={`capability-save-${skill.id}`}
                            onClick={() => commitEdit(skill.id)}
                            className="rounded border border-brass/50 bg-brass/15 px-2 py-0.5 text-[10px] font-semibold text-text-primary"
                          >
                            Save Overlay
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>

          {/* MCP servers */}
          <div className="flex min-w-0 flex-col gap-1 border-t border-border-subtle pt-1.5">
            <div
              className="flex items-center justify-between text-[11px] uppercase tracking-[0.06em] text-text-muted"
              title="What it is: Connected external tool servers. Why it exists: Tool schemas stay deferred until needed so they do not bloat the context window."
            >
              <span>Tool Servers</span>
              <span className="font-mono">{mcpServers.length}</span>
            </div>
            {mcpServers.length === 0 ? (
              <p className="text-text-muted">No external tool servers active.</p>
            ) : (
              mcpServers.map((mcp) => (
                <div
                  key={mcp.id}
                  data-testid={`capability-mcp-${mcp.id}`}
                  className="flex flex-wrap items-center justify-between gap-1 rounded border border-border-subtle px-1.5 py-1"
                >
                  <span className="truncate font-mono text-text-primary">{mcp.name}</span>
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-[10px] text-text-muted">
                      {mcp.toolCount} tools · {mcp.estimatedTokens.toLocaleString()} tok
                    </span>
                    {mcp.active && onUnloadMcp && (
                      <button
                        type="button"
                        data-testid={`capability-unload-mcp-${mcp.id}`}
                        title="What it is: Unloads this server's tool schemas. Why it exists: Reclaims context space immediately."
                        onClick={() => onUnloadMcp(mcp.id)}
                        className="rounded border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 text-[10px] text-text-secondary hover:text-text-primary"
                      >
                        Unload
                      </button>
                    )}
                  </div>
                </div>
              ))
            )}
          </div>

          {/* Local specialist adapters (VoxMens spokes) */}
          <div className="flex min-w-0 flex-col gap-1 border-t border-border-subtle pt-1.5">
            <div
              className="flex items-center justify-between text-[11px] uppercase tracking-[0.06em] text-text-muted"
              title="What it is: Local specialist adapters loaded on your GPU or unified memory. Why it exists: Evicting unused adapters frees memory and prevents swapping stalls."
            >
              <span>Local Adapters</span>
              <span className="font-mono">{spokes.length}</span>
            </div>
            {spokes.length === 0 ? (
              <p className="text-text-muted">Running base model only.</p>
            ) : (
              spokes.map((sp) => (
                <div
                  key={sp.id}
                  data-testid={`capability-spoke-${sp.id}`}
                  className="flex flex-wrap items-center justify-between gap-1 rounded border border-border-subtle px-1.5 py-1"
                >
                  <span className="truncate font-mono text-text-primary">{sp.id}</span>
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-[10px] text-text-muted">
                      {sp.vramMb.toLocaleString()} MB{sp.prewarmed ? ' · Ready' : ''}
                    </span>
                    {sp.active && onEvictSpoke && (
                      <button
                        type="button"
                        data-testid={`capability-evict-spoke-${sp.id}`}
                        title="What it is: Evicts this adapter from memory. Why it exists: Frees GPU/unified memory for other models."
                        onClick={() => onEvictSpoke(sp.id)}
                        className="rounded border border-border-subtle bg-overlay-subtle px-1.5 py-0.5 text-[10px] text-text-secondary hover:text-text-primary"
                      >
                        Evict
                      </button>
                    )}
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </section>
  );
}
