import React, { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  getSessionContextPins,
  setSessionContextPins,
  voxTransport,
  type SessionContextPinDto,
} from '../../../transport';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { unwrapMcpEnvelope } from '../../../lib/mcpToolResult';
import { unwrapMcpData } from '../../../transport/t3Wave3Shared';
import {
  compactChatNow,
  getChatCompactionSummary,
  getExcludedFacts,
  getSessionPromptOverlay,
  previewChatContextEnvelope,
  setChatCompactionSummary,
  setExcludedFacts,
  setSessionPromptOverlay,
  updateContextMemoryFact,
  type ContextEnvelopeFactDto,
  type ContextEnvelopePreviewDto,
  type ContextEnvelopeSectionDto,
} from '../../../transport/promptEnvelopeRpc';
import { Icon } from '../../ui/Icons';

export interface PromptEnvelopeInspectorModalProps {
  open: boolean;
  onClose: () => void;
  sessionId: string;
  projectId?: string | null;
  repositoryId?: string | null;
  repoRoot?: string | null;
  turnId?: string | null;
  draftPrompt?: string;
  activeFile?: string;
  onSaved?: () => void;
}

interface ProjectCapsuleRecord {
  project_id: string;
  slug: string;
  display_name: string;
  priority_tier: string;
  repo_bindings: unknown[];
  scoped_instructions: string;
  pinned_kb_shards: string[];
  protected_bookmarks: string[];
  created_at_ms: number;
  archived?: boolean;
}

const CANONICAL_SECTIONS: readonly { key: string; label: string }[] = [
  { key: 'system_rider', label: 'System Rider' },
  { key: 'scoped_instructions', label: 'Scoped Instructions' },
  { key: 'active_skills', label: 'Active Skills' },
  { key: 'pinned_context', label: 'Pinned Context' },
  { key: 'task_ledger_delta', label: 'Task Ledger Delta' },
  { key: 'memory_and_kb_facts', label: 'Memory & KB Facts' },
  { key: 'compaction_summary', label: 'Compaction Summary' },
  { key: 'message_window', label: 'Message Window' },
];

function extractErrorText(err: unknown): string {
  const sanitized = sanitizeErrorForToast(err instanceof Error ? err.message : err);
  if (sanitized && sanitized.trim()) return sanitized;
  return err instanceof Error ? err.message : String(err);
}

function finiteCount(value: unknown): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : 0;
}

function formatCount(value: unknown): string {
  return finiteCount(value).toLocaleString();
}

function normalizeSection(raw: unknown, fallbackKey?: string): ContextEnvelopeSectionDto | null {
  if (typeof raw === 'number' && fallbackKey) {
    return { key: fallbackKey, label: fallbackKey, tokens: finiteCount(raw), chars: 0, content: '' };
  }
  if (!raw || typeof raw !== 'object') return null;
  const rec = raw as Record<string, unknown>;
  const key = typeof rec.key === 'string' && rec.key.trim() ? rec.key : fallbackKey;
  if (!key) return null;
  const tokens = finiteCount(rec.tokens ?? rec.token_estimate);
  const content =
    typeof rec.content === 'string'
      ? rec.content
      : typeof rec.preview === 'string'
        ? rec.preview
        : '';
  const chars = rec.chars !== undefined || rec.char_count !== undefined
    ? finiteCount(rec.chars ?? rec.char_count)
    : content.length;
  return {
    key,
    label: typeof rec.label === 'string' ? rec.label : undefined,
    tokens,
    chars,
    content,
    ...(typeof rec.redacted === 'boolean' ? { redacted: rec.redacted } : {}),
    ...(typeof rec.editable === 'boolean' ? { editable: rec.editable } : {}),
    ...(Array.isArray(rec.facts) ? { facts: rec.facts as ContextEnvelopeFactDto[] } : {}),
    ...(Array.isArray(rec.items) ? { items: rec.items as string[] } : {}),
  };
}

function unwrapCapsulePayload(raw: unknown): ProjectCapsuleRecord | null {
  const unwrapped = unwrapMcpData<unknown>(raw) ?? unwrapMcpEnvelope(raw);
  if (!unwrapped || typeof unwrapped !== 'object') return null;
  const rec = unwrapped as Record<string, unknown>;
  const candidate =
    rec.capsule && typeof rec.capsule === 'object'
      ? (rec.capsule as Record<string, unknown>)
      : rec;
  if (typeof candidate.project_id !== 'string' || !candidate.project_id.trim()) {
    return null;
  }
  return {
    project_id: candidate.project_id,
    slug: typeof candidate.slug === 'string' ? candidate.slug : candidate.project_id,
    display_name:
      typeof candidate.display_name === 'string' ? candidate.display_name : candidate.project_id,
    priority_tier:
      typeof candidate.priority_tier === 'string'
        ? candidate.priority_tier
        : 'foreground_interactive',
    repo_bindings: Array.isArray(candidate.repo_bindings) ? candidate.repo_bindings : [],
    scoped_instructions:
      typeof candidate.scoped_instructions === 'string' ? candidate.scoped_instructions : '',
    pinned_kb_shards: Array.isArray(candidate.pinned_kb_shards)
      ? candidate.pinned_kb_shards.filter((s): s is string => typeof s === 'string')
      : [],
    protected_bookmarks: Array.isArray(candidate.protected_bookmarks)
      ? candidate.protected_bookmarks.filter((s): s is string => typeof s === 'string')
      : [],
    created_at_ms:
      typeof candidate.created_at_ms === 'number' && Number.isFinite(candidate.created_at_ms)
        ? candidate.created_at_ms
        : 0,
    ...(typeof candidate.archived === 'boolean' ? { archived: candidate.archived } : {}),
  };
}

export function PromptEnvelopeInspectorModal({
  open,
  onClose,
  sessionId,
  projectId,
  repositoryId,
  repoRoot,
  turnId,
  draftPrompt,
  activeFile,
  onSaved,
}: PromptEnvelopeInspectorModalProps) {
  const titleId = useId();
  const requestGenRef = useRef(0);
  const [loading, setLoading] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const [preview, setPreview] = useState<ContextEnvelopePreviewDto | null>(null);
  const [compactionText, setCompactionText] = useState('');
  const [overlayText, setOverlayText] = useState('');
  const [excludedFactIds, setExcludedFactIds] = useState<string[]>([]);
  const [editingFactId, setEditingFactId] = useState<string | null>(null);
  const [editingFactDraft, setEditingFactDraft] = useState('');
  const [pins, setPins] = useState<SessionContextPinDto[]>([]);
  const [newPinLabel, setNewPinLabel] = useState('');
  const [newPinValue, setNewPinValue] = useState('');
  const [capsule, setCapsule] = useState<ProjectCapsuleRecord | null>(null);
  const [scopedInstructions, setScopedInstructions] = useState('');
  const [capsuleLoadError, setCapsuleLoadError] = useState<string | null>(null);

  const trimmedSessionId = sessionId.trim();
  const trimmedProjectId = projectId?.trim() || '';

  const loadEnvelope = useCallback(async () => {
    const gen = ++requestGenRef.current;
    if (!trimmedSessionId) {
      setErrorMsg('sessionId is required to inspect the prompt envelope.');
      setLoading(false);
      return;
    }

    setLoading(true);
    setErrorMsg(null);
    setStatusMsg(null);
    setCapsuleLoadError(null);

    const scope = {
      sessionId: trimmedSessionId,
      projectId: trimmedProjectId || null,
      repositoryId: repositoryId?.trim() || null,
      repoRoot: repoRoot?.trim() || null,
    };

    try {
      const [envRes, compactRes, overlayRes, excludedRes, pinsRes] = await Promise.all([
        previewChatContextEnvelope({
          ...scope,
          draftPrompt,
          activeFile,
          turnId: turnId?.trim() || undefined,
        }),
        getChatCompactionSummary(scope),
        getSessionPromptOverlay(trimmedSessionId, trimmedProjectId || null),
        getExcludedFacts(trimmedSessionId, trimmedProjectId || null),
        getSessionContextPins(trimmedSessionId),
      ]);

      if (gen !== requestGenRef.current) return;

      setPreview(envRes);
      setCompactionText(compactRes.summary_text);
      setOverlayText(overlayRes);
      setExcludedFactIds(excludedRes);
      setPins(Array.isArray(pinsRes) ? pinsRes : []);

      if (trimmedProjectId) {
        try {
          const rawCapsule = await voxTransport.invokeMcpTool('vox_project_capsule_get', {
            project_id: trimmedProjectId,
          });
          if (gen !== requestGenRef.current) return;
          const parsed = unwrapCapsulePayload(rawCapsule);
          if (parsed) {
            setCapsule(parsed);
            setScopedInstructions(parsed.scoped_instructions);
          } else {
            setCapsule(null);
            setScopedInstructions('');
            setCapsuleLoadError(`No active capsule found for project "${trimmedProjectId}".`);
          }
        } catch (capErr) {
          if (gen !== requestGenRef.current) return;
          setCapsule(null);
          setScopedInstructions('');
          setCapsuleLoadError(extractErrorText(capErr));
        }
      } else {
        setCapsule(null);
        setScopedInstructions('');
      }
    } catch (err) {
      if (gen !== requestGenRef.current) return;
      setErrorMsg(extractErrorText(err));
    } finally {
      if (gen === requestGenRef.current) {
        setLoading(false);
      }
    }
  }, [
    trimmedSessionId,
    trimmedProjectId,
    repositoryId,
    repoRoot,
    turnId,
    draftPrompt,
    activeFile,
  ]);

  useEffect(() => {
    setEditingFactId(null);
    setEditingFactDraft('');
    setNewPinLabel('');
    setNewPinValue('');
  }, [open, trimmedSessionId, trimmedProjectId]);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    const run = async () => {
      if (cancelled) return;
      await loadEnvelope();
    };
    void run();
    return () => {
      cancelled = true;
      requestGenRef.current += 1;
    };
  }, [open, loadEnvelope]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  const mergedSections = useMemo<ContextEnvelopeSectionDto[]>(() => {
    const byKey = new Map<string, ContextEnvelopeSectionDto>();
    const rawSections = preview?.sections as unknown;
    const normalizedList: ContextEnvelopeSectionDto[] = [];
    if (Array.isArray(rawSections)) {
      for (const item of rawSections) {
        const norm = normalizeSection(item);
        if (norm) normalizedList.push(norm);
      }
    } else if (rawSections && typeof rawSections === 'object') {
      for (const [k, v] of Object.entries(rawSections as Record<string, unknown>)) {
        const norm = normalizeSection(v, k);
        if (norm) normalizedList.push(norm);
      }
    }
    for (const sec of normalizedList) {
      byKey.set(sec.key, sec);
    }
    const ordered: ContextEnvelopeSectionDto[] = CANONICAL_SECTIONS.map((canon) => {
      const existing = byKey.get(canon.key);
      if (existing) {
        byKey.delete(canon.key);
        return { ...existing, label: existing.label || canon.label };
      }
      return { key: canon.key, label: canon.label, tokens: 0, chars: 0, content: '' };
    });
    for (const extra of byKey.values()) {
      ordered.push(extra);
    }
    return ordered;
  }, [preview]);

  const allFacts = useMemo<ContextEnvelopeFactDto[]>(() => {
    const byId = new Map<string, ContextEnvelopeFactDto>();
    for (const fact of preview?.facts ?? []) {
      if (fact?.id) byId.set(fact.id, fact);
    }
    const memSection = mergedSections.find((s) => s.key === 'memory_and_kb_facts');
    for (const fact of memSection?.facts ?? []) {
      if (fact?.id && !byId.has(fact.id)) byId.set(fact.id, fact);
    }
    return Array.from(byId.values());
  }, [preview, mergedSections]);

  const scopeParams = () => ({
    sessionId: trimmedSessionId,
    projectId: trimmedProjectId || null,
    repositoryId: repositoryId?.trim() || null,
    repoRoot: repoRoot?.trim() || null,
  });

  const handleSaveCompaction = async () => {
    setBusyAction('compaction_save');
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const updated = await setChatCompactionSummary({
        ...scopeParams(),
        summaryText: compactionText,
        reset: false,
      });
      setCompactionText(updated.summary_text);
      setStatusMsg('Compaction summary saved.');
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleResetCompaction = async () => {
    setBusyAction('compaction_reset');
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const updated = await setChatCompactionSummary({
        ...scopeParams(),
        reset: true,
      });
      setCompactionText(updated.summary_text);
      setStatusMsg('Compaction summary reset.');
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleCompactNow = async () => {
    setBusyAction('compact_now');
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      await compactChatNow({
        ...scopeParams(),
        summary: compactionText.trim() ? compactionText : undefined,
      });
      setStatusMsg('Compaction triggered.');
      onSaved?.();
      await loadEnvelope();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleSaveOverlay = async () => {
    setBusyAction('overlay_save');
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      await setSessionPromptOverlay(trimmedSessionId, overlayText, trimmedProjectId || null);
      setStatusMsg('Session prompt overlay saved.');
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleAddPin = async () => {
    const label = newPinLabel.trim();
    if (!label) return;
    setBusyAction('pin_add');
    setErrorMsg(null);
    setStatusMsg(null);
    const value = newPinValue.trim() || label;
    const nextPin: SessionContextPinDto = {
      id: `pin:${label.toLowerCase().replace(/[^a-z0-9_-]+/g, '-')}:${Date.now()}`,
      label,
      kind: 'manual',
      scope: 'session',
      value,
    };
    try {
      const updated = await setSessionContextPins(trimmedSessionId, [...pins, nextPin]);
      setPins(Array.isArray(updated) ? updated : [...pins, nextPin]);
      setNewPinLabel('');
      setNewPinValue('');
      setStatusMsg('Context pin added.');
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleRemovePin = async (pinId: string) => {
    setBusyAction(`pin_rm:${pinId}`);
    setErrorMsg(null);
    setStatusMsg(null);
    const next = pins.filter((p) => p.id !== pinId);
    try {
      const updated = await setSessionContextPins(trimmedSessionId, next);
      setPins(Array.isArray(updated) ? updated : next);
      setStatusMsg('Context pin removed.');
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handlePinFact = async (fact: ContextEnvelopeFactDto) => {
    setBusyAction(`fact_pin:${fact.id}`);
    setErrorMsg(null);
    setStatusMsg(null);
    const pinId = `fact:${fact.id}`;
    if (pins.some((p) => p.id === pinId)) {
      setBusyAction(null);
      setStatusMsg(`Fact "${fact.label}" is already pinned.`);
      return;
    }
    const next: SessionContextPinDto[] = [
      ...pins,
      {
        id: pinId,
        label: fact.label,
        kind: fact.source ?? 'fact',
        scope: 'session',
        value: fact.content ?? fact.label,
      },
    ];
    try {
      const updated = await setSessionContextPins(trimmedSessionId, next);
      setPins(Array.isArray(updated) ? updated : next);
      setStatusMsg(`Pinned fact "${fact.label}".`);
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleToggleExcludeFact = async (factId: string) => {
    setBusyAction(`fact_excl:${factId}`);
    setErrorMsg(null);
    setStatusMsg(null);
    const isExcluded = excludedFactIds.includes(factId);
    const next = isExcluded
      ? excludedFactIds.filter((id) => id !== factId)
      : [...excludedFactIds, factId];
    try {
      await setExcludedFacts(trimmedSessionId, next, trimmedProjectId || null);
      setExcludedFactIds(next);
      setStatusMsg(isExcluded ? 'Fact included in prompt envelope.' : 'Fact excluded from prompt envelope.');
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleSaveFact = async (fact: ContextEnvelopeFactDto) => {
    setBusyAction(`fact_edit:${fact.id}`);
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      await updateContextMemoryFact({
        key: fact.label || fact.id,
        value: editingFactDraft,
        projectId: trimmedProjectId || null,
        repositoryId: repositoryId?.trim() || null,
      });
      setEditingFactId(null);
      setEditingFactDraft('');
      setStatusMsg(`Updated fact "${fact.label}".`);
      onSaved?.();
      await loadEnvelope();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleSaveScopedInstructions = async () => {
    if (!capsule) return;
    setBusyAction('capsule_save');
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const raw = await voxTransport.invokeMcpTool('vox_project_capsule_upsert', {
        ...capsule,
        scoped_instructions: scopedInstructions,
      });
      const saved = unwrapCapsulePayload(raw);
      setCapsule(saved ?? { ...capsule, scoped_instructions: scopedInstructions });
      setStatusMsg('Project scoped instructions saved.');
      onSaved?.();
    } catch (err) {
      setErrorMsg(extractErrorText(err));
    } finally {
      setBusyAction(null);
    }
  };

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-(--z-modal) flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        data-testid="prompt-envelope-inspector-modal"
        className="flex max-h-[90vh] w-full max-w-4xl flex-col overflow-hidden rounded-xl border border-border-strong bg-bg-elevated text-text-primary shadow-2xl"
      >
        <div className="flex items-center justify-between gap-3 border-b border-border-subtle px-4 py-3">
          <div className="min-w-0">
            <h2 id={titleId} className="font-display text-sm font-semibold text-text-primary">
              Prompt Envelope Inspector
            </h2>
            <p className="mt-0.5 truncate font-mono text-[11px] text-text-muted">
              session:{trimmedSessionId || 'missing'}
              {trimmedProjectId ? ` · project:${trimmedProjectId}` : ''}
              {repositoryId?.trim() ? ` · repo:${repositoryId.trim()}` : ''}
              {preview ? ` · ${formatCount(preview.total_tokens)} tok / ${formatCount(preview.total_chars)} chars` : ''}
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void loadEnvelope()}
              disabled={loading || busyAction !== null}
              className="rounded-md border border-border-subtle bg-overlay-subtle px-2.5 py-1 text-[11px] font-medium text-text-secondary hover:text-text-primary disabled:opacity-50"
            >
              Refresh
            </button>
            <button
              type="button"
              aria-label="Close prompt envelope inspector"
              onClick={onClose}
              className="rounded-md border border-border-subtle bg-overlay-subtle p-1.5 text-text-secondary hover:text-text-primary"
            >
              <Icon.x className="size-4" aria-hidden="true" />
            </button>
          </div>
        </div>

        <div className="flex-1 space-y-4 overflow-y-auto p-4">
          {errorMsg && (
            <div
              role="alert"
              data-testid="envelope-error-banner"
              className="rounded-lg border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 px-3 py-2 text-xs text-(--color-status-fail)"
            >
              {errorMsg}
            </div>
          )}
          {statusMsg && (
            <div
              role="status"
              data-testid="envelope-status-banner"
              className="rounded-lg border border-(--color-status-pass)/40 bg-(--color-status-pass)/10 px-3 py-2 text-xs text-(--color-status-pass)"
            >
              {statusMsg}
            </div>
          )}
          {loading && (
            <div className="text-xs text-text-muted">Loading prompt envelope preview...</div>
          )}

          {/* Assembled Sections */}
          <section className="space-y-2">
            <h3 className="font-display text-[11px] font-semibold uppercase tracking-[0.12em] text-text-muted">
              Assembled Envelope Sections
            </h3>
            <div className="grid gap-2">
              {mergedSections.map((sec) => (
                <div
                  key={sec.key}
                  data-testid={`envelope-section-${sec.key}`}
                  className="rounded-lg border border-border-subtle bg-bg-surface p-2.5"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-xs font-semibold text-text-primary">
                      {sec.label || sec.key}
                    </span>
                    <span className="font-mono text-[11px] tabular-nums text-text-muted">
                      {formatCount(sec.tokens)} tok · {formatCount(sec.chars)} chars
                      {sec.redacted ? ' · redacted' : ''}
                    </span>
                  </div>
                  {sec.content ? (
                    <pre className="mt-1.5 max-h-32 overflow-y-auto whitespace-pre-wrap break-words rounded border border-border-subtle bg-bg-base p-2 font-mono text-[11px] text-text-secondary">
                      {sec.content}
                    </pre>
                  ) : (
                    <p className="mt-1 text-[11px] text-text-muted">Empty for this turn.</p>
                  )}
                </div>
              ))}
            </div>
          </section>

          {/* Rolling Compaction Summary */}
          <section className="space-y-2 rounded-lg border border-border-subtle bg-bg-surface p-3">
            <div className="flex items-center justify-between gap-2">
              <h3 className="font-display text-[11px] font-semibold uppercase tracking-[0.12em] text-text-muted">
                Rolling Compaction Summary
              </h3>
              <div className="flex flex-wrap items-center gap-1.5">
                <button
                  type="button"
                  disabled={busyAction !== null}
                  onClick={() => void handleSaveCompaction()}
                  className="rounded-md border border-brass/50 bg-brass/15 px-2.5 py-1 text-[11px] font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
                >
                  Save Summary
                </button>
                <button
                  type="button"
                  disabled={busyAction !== null}
                  onClick={() => void handleResetCompaction()}
                  className="rounded-md border border-border-subtle bg-overlay-subtle px-2.5 py-1 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                >
                  Reset
                </button>
                <button
                  type="button"
                  disabled={busyAction !== null}
                  onClick={() => void handleCompactNow()}
                  className="rounded-md border border-border-subtle bg-overlay-subtle px-2.5 py-1 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                >
                  Compact Now
                </button>
              </div>
            </div>
            <textarea
              data-testid="envelope-compaction-textarea"
              aria-label="Rolling compaction summary"
              value={compactionText}
              onChange={(e) => setCompactionText(e.target.value)}
              rows={4}
              placeholder="No rolling compaction summary recorded yet."
              className="w-full rounded-md border border-border-subtle bg-bg-base p-2 font-mono text-xs text-text-primary focus:border-brass/60 focus:outline-none"
            />
          </section>

          {/* Session Prompt Overlay */}
          <section className="space-y-2 rounded-lg border border-border-subtle bg-bg-surface p-3">
            <div className="flex items-center justify-between gap-2">
              <h3 className="font-display text-[11px] font-semibold uppercase tracking-[0.12em] text-text-muted">
                Session Prompt Overlay
              </h3>
              <button
                type="button"
                disabled={busyAction !== null}
                onClick={() => void handleSaveOverlay()}
                className="rounded-md border border-brass/50 bg-brass/15 px-2.5 py-1 text-[11px] font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
              >
                Save Overlay
              </button>
            </div>
            <textarea
              data-testid="envelope-overlay-textarea"
              aria-label="Session prompt overlay"
              value={overlayText}
              onChange={(e) => setOverlayText(e.target.value)}
              rows={3}
              placeholder="Optional session-scoped instructions appended to the prompt envelope."
              className="w-full rounded-md border border-border-subtle bg-bg-base p-2 font-mono text-xs text-text-primary focus:border-brass/60 focus:outline-none"
            />
          </section>

          {/* Context Pins */}
          <section className="space-y-2 rounded-lg border border-border-subtle bg-bg-surface p-3">
            <h3 className="font-display text-[11px] font-semibold uppercase tracking-[0.12em] text-text-muted">
              Context Pins ({pins.length})
            </h3>
            {pins.length === 0 ? (
              <p className="text-[11px] text-text-muted">No pinned items in this session.</p>
            ) : (
              <ul className="space-y-1.5">
                {pins.map((pin) => (
                  <li
                    key={pin.id}
                    className="flex items-center justify-between gap-2 rounded-md border border-border-subtle bg-bg-base px-2.5 py-1.5 text-xs"
                  >
                    <div className="min-w-0">
                      <span className="font-mono font-medium text-text-primary">{pin.label}</span>
                      {pin.value && pin.value !== pin.label && (
                        <span className="ml-2 font-mono text-[11px] text-text-muted">{pin.value}</span>
                      )}
                    </div>
                    <button
                      type="button"
                      disabled={busyAction !== null}
                      onClick={() => void handleRemovePin(pin.id)}
                      className="shrink-0 rounded border border-border-subtle bg-overlay-subtle px-2 py-0.5 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                    >
                      Remove
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <input
                type="text"
                aria-label="New context pin label"
                value={newPinLabel}
                onChange={(e) => setNewPinLabel(e.target.value)}
                placeholder="Pin label"
                className="min-w-[10rem] flex-1 rounded-md border border-border-subtle bg-bg-base px-2 py-1 font-mono text-xs text-text-primary"
              />
              <input
                type="text"
                aria-label="New context pin value"
                value={newPinValue}
                onChange={(e) => setNewPinValue(e.target.value)}
                placeholder="Path or value (optional)"
                className="min-w-[10rem] flex-1 rounded-md border border-border-subtle bg-bg-base px-2 py-1 font-mono text-xs text-text-primary"
              />
              <button
                type="button"
                disabled={busyAction !== null || !newPinLabel.trim()}
                onClick={() => void handleAddPin()}
                className="rounded-md border border-brass/50 bg-brass/15 px-2.5 py-1 text-[11px] font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
              >
                Add Pin
              </button>
            </div>
          </section>

          {/* Memory & KB Facts */}
          <section className="space-y-2 rounded-lg border border-border-subtle bg-bg-surface p-3">
            <h3 className="font-display text-[11px] font-semibold uppercase tracking-[0.12em] text-text-muted">
              Memory & KB Facts ({allFacts.length})
            </h3>
            {allFacts.length === 0 ? (
              <p className="text-[11px] text-text-muted">No memory or KB facts injected for this preview.</p>
            ) : (
              <ul className="space-y-1.5">
                {allFacts.map((fact) => {
                  const excluded = excludedFactIds.includes(fact.id);
                  const isEditingFact = editingFactId === fact.id;
                  return (
                    <li
                      key={fact.id}
                      data-testid={`envelope-fact-${fact.id}`}
                      className="flex flex-col gap-1.5 rounded-md border border-border-subtle bg-bg-base px-2.5 py-1.5 text-xs"
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <div className={`font-mono font-medium ${excluded ? 'text-text-muted line-through' : 'text-text-primary'}`}>
                            {fact.label}
                          </div>
                          {!isEditingFact && fact.content && (
                            <p className="mt-0.5 text-[11px] text-text-secondary">{fact.content}</p>
                          )}
                        </div>
                        <div className="flex shrink-0 items-center gap-1.5">
                          <button
                            type="button"
                            data-testid={`envelope-edit-fact-${fact.id}`}
                            disabled={busyAction !== null}
                            onClick={() => {
                              setEditingFactId(fact.id);
                              setEditingFactDraft(fact.content ?? '');
                            }}
                            className="rounded border border-border-subtle bg-overlay-subtle px-2 py-0.5 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                          >
                            Edit Fact
                          </button>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() => void handlePinFact(fact)}
                            className="rounded border border-border-subtle bg-overlay-subtle px-2 py-0.5 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                          >
                            Pin
                          </button>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() => void handleToggleExcludeFact(fact.id)}
                            className="rounded border border-border-subtle bg-overlay-subtle px-2 py-0.5 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                          >
                            {excluded ? 'Include' : 'Exclude'}
                          </button>
                        </div>
                      </div>
                      {isEditingFact && (
                        <div className="flex flex-wrap items-center gap-1.5 pt-1">
                          <input
                            type="text"
                            data-testid={`envelope-edit-fact-input-${fact.id}`}
                            aria-label={`Edit fact ${fact.label}`}
                            value={editingFactDraft}
                            onChange={(e) => setEditingFactDraft(e.target.value)}
                            className="min-w-[12rem] flex-1 rounded-md border border-brass/50 bg-bg-elevated px-2 py-1 font-mono text-[11px] text-text-primary focus:outline-none"
                          />
                          <button
                            type="button"
                            data-testid={`envelope-save-fact-${fact.id}`}
                            disabled={busyAction !== null || !editingFactDraft.trim()}
                            onClick={() => void handleSaveFact(fact)}
                            className="rounded border border-brass/50 bg-brass/15 px-2 py-0.5 text-[11px] font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
                          >
                            Save Fact
                          </button>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() => {
                              setEditingFactId(null);
                              setEditingFactDraft('');
                            }}
                            className="rounded border border-border-subtle bg-overlay-subtle px-2 py-0.5 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                          >
                            Cancel
                          </button>
                        </div>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
          </section>

          {/* Project Scoped Instructions */}
          <section className="space-y-2 rounded-lg border border-border-subtle bg-bg-surface p-3">
            <div className="flex items-center justify-between gap-2">
              <h3 className="font-display text-[11px] font-semibold uppercase tracking-[0.12em] text-text-muted">
                Project Scoped Instructions
              </h3>
              {capsule && (
                <button
                  type="button"
                  disabled={busyAction !== null}
                  onClick={() => void handleSaveScopedInstructions()}
                  className="rounded-md border border-brass/50 bg-brass/15 px-2.5 py-1 text-[11px] font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
                >
                  Save Scoped Instructions
                </button>
              )}
            </div>
            {!trimmedProjectId ? (
              <p data-testid="envelope-capsule-readonly-note" className="text-[11px] text-text-muted">
                No active project capsule is attached to this session. Attach a project capsule to edit scoped instructions.
              </p>
            ) : capsuleLoadError ? (
              <p data-testid="envelope-capsule-readonly-note" className="text-[11px] text-text-muted">
                {capsuleLoadError}
              </p>
            ) : (
              <textarea
                data-testid="envelope-scoped-instructions-textarea"
                aria-label="Project scoped instructions"
                value={scopedInstructions}
                onChange={(e) => setScopedInstructions(e.target.value)}
                rows={3}
                className="w-full rounded-md border border-border-subtle bg-bg-base p-2 font-mono text-xs text-text-primary focus:border-brass/60 focus:outline-none"
              />
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
