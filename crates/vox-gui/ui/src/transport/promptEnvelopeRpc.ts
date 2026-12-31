/**
 * Typed RPC helpers for inspecting and editing the assembled chat prompt envelope,
 * rolling compaction summary, session prompt overlay, and excluded memory/KB facts.
 *
 * Strictly rejects blank `sessionId` values (never defaults to `'default'`) and
 * propagates real backend/envelope errors via `unwrapMcpData`.
 */

import { voxTransport } from '../transport';
import { toSanitizedRpcError, unwrapMcpData } from './t3Wave3Shared';

export interface EnvelopeScopeParams {
  sessionId: string;
  projectId?: string | null;
  repositoryId?: string | null;
  repoRoot?: string | null;
}

export interface ContextEnvelopeFactDto {
  id: string;
  label: string;
  source?: string;
  content?: string;
  excluded?: boolean;
  pinned?: boolean;
}

export interface ContextEnvelopeSectionDto {
  key: string;
  label?: string;
  tokens: number;
  chars: number;
  content?: string;
  redacted?: boolean;
  editable?: boolean;
  facts?: ContextEnvelopeFactDto[];
  items?: string[];
}

export interface ContextEnvelopePreviewDto {
  session_id: string;
  turn_id?: string | null;
  total_tokens: number;
  total_chars: number;
  sections: ContextEnvelopeSectionDto[];
  facts?: ContextEnvelopeFactDto[];
  project_id?: string | null;
  repository_id?: string | null;
  repo_root?: string | null;
}

export interface CompactionSummaryDto {
  session_id: string;
  summary_text: string;
  compact_message_index?: number | null;
  updated_at_ms?: number | null;
  token_count?: number | null;
}

export interface PreviewContextEnvelopeParams extends EnvelopeScopeParams {
  draftPrompt?: string;
  activeFile?: string;
  contextFiles?: string[];
  taskLedgerDelta?: string;
  turnId?: string;
}

export interface SetCompactionSummaryParams extends EnvelopeScopeParams {
  summaryText?: string;
  reset?: boolean;
}

export interface CompactChatNowParams extends EnvelopeScopeParams {
  summary?: string;
}

export function requireSessionId(sessionId: string | null | undefined): string {
  const trimmed = typeof sessionId === 'string' ? sessionId.trim() : '';
  if (!trimmed) {
    throw new Error('sessionId is required');
  }
  return trimmed;
}

function buildScopeArgs(params: EnvelopeScopeParams): Record<string, unknown> {
  const sessionId = requireSessionId(params.sessionId);
  const args: Record<string, unknown> = { session_id: sessionId };
  if (params.projectId?.trim()) args.project_id = params.projectId.trim();
  if (params.repositoryId?.trim()) args.repository_id = params.repositoryId.trim();
  if (params.repoRoot?.trim()) args.repo_root = params.repoRoot.trim();
  return args;
}

function finiteNumber(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function normalizeTimestampMs(raw: Record<string, unknown>): number | null {
  const ms = finiteNumber(raw.updated_at_ms);
  if (ms !== null) return ms;
  const ts = finiteNumber(raw.updated_at);
  if (ts === null) return null;
  return ts > 1_000_000_000_000 ? ts : ts * 1000;
}

function normalizeSectionRecord(
  fallbackKey: string,
  obj: Record<string, unknown>,
): ContextEnvelopeSectionDto | null {
  const rawKey = typeof obj.key === 'string' && obj.key.trim() ? obj.key.trim() : fallbackKey;
  if (!rawKey) return null;
  const content =
    typeof obj.content === 'string'
      ? obj.content
      : typeof obj.preview === 'string'
        ? obj.preview
        : undefined;
  const tokens = finiteNumber(obj.tokens) ?? finiteNumber(obj.token_estimate) ?? 0;
  const chars =
    finiteNumber(obj.chars) ??
    finiteNumber(obj.char_count) ??
    (content !== undefined ? content.length : 0);
  const section: ContextEnvelopeSectionDto = {
    key: rawKey,
    label: typeof obj.label === 'string' && obj.label.trim() ? obj.label : rawKey,
    tokens,
    chars,
  };
  if (content !== undefined) section.content = content;
  if (typeof obj.redacted === 'boolean') section.redacted = obj.redacted;
  if (typeof obj.editable === 'boolean') section.editable = obj.editable;
  if (Array.isArray(obj.facts)) section.facts = obj.facts as ContextEnvelopeFactDto[];
  if (Array.isArray(obj.items)) {
    section.items = obj.items.filter((item): item is string => typeof item === 'string');
  }
  return section;
}

function normalizeSections(raw: unknown): ContextEnvelopeSectionDto[] {
  if (Array.isArray(raw)) {
    const sections: ContextEnvelopeSectionDto[] = [];
    for (const item of raw) {
      if (item && typeof item === 'object' && !Array.isArray(item)) {
        const normalized = normalizeSectionRecord('', item as Record<string, unknown>);
        if (normalized) sections.push(normalized);
      }
    }
    return sections;
  }
  if (raw && typeof raw === 'object') {
    const sections: ContextEnvelopeSectionDto[] = [];
    for (const [key, value] of Object.entries(raw as Record<string, unknown>)) {
      if (typeof value === 'number' && Number.isFinite(value)) {
        sections.push({ key, label: key, tokens: value, chars: 0, content: '' });
      } else if (typeof value === 'string') {
        sections.push({ key, label: key, tokens: 0, chars: value.length, content: value });
      } else if (value && typeof value === 'object' && !Array.isArray(value)) {
        const normalized = normalizeSectionRecord(key, value as Record<string, unknown>);
        if (normalized) sections.push(normalized);
      } else {
        sections.push({ key, label: key, tokens: 0, chars: 0, content: '' });
      }
    }
    return sections;
  }
  throw new Error('vox_chat_preview_context_envelope returned malformed sections');
}

function normalizeCompactionSummary(
  raw: Record<string, unknown>,
  sid: string,
  fallbackText: string,
): CompactionSummaryDto {
  const summaryText =
    typeof raw.summary_text === 'string'
      ? raw.summary_text
      : typeof raw.summary === 'string'
        ? raw.summary
        : fallbackText;
  return {
    session_id: typeof raw.session_id === 'string' && raw.session_id.trim() ? raw.session_id : sid,
    summary_text: summaryText,
    compact_message_index: finiteNumber(raw.compact_message_index),
    updated_at_ms: normalizeTimestampMs(raw),
    token_count: finiteNumber(raw.token_count) ?? finiteNumber(raw.token_estimate),
  };
}

function scopedPrefKey(prefix: string, sessionId: string, projectId?: string | null): string {
  const sid = requireSessionId(sessionId);
  const pid = typeof projectId === 'string' ? projectId.trim() : '';
  return pid ? `${prefix}.${pid}.${sid}` : `${prefix}.${sid}`;
}

function sessionOverlayPrefKey(sessionId: string, projectId?: string | null): string {
  return scopedPrefKey('gui.session_prompt_overlay', sessionId, projectId);
}

function excludedFactsPrefKey(sessionId: string, projectId?: string | null): string {
  return scopedPrefKey('gui.session_excluded_facts', sessionId, projectId);
}

async function invokeEnvelopeTool<T>(tool: string, args: Record<string, unknown>): Promise<T> {
  try {
    const raw = await voxTransport.invokeMcpTool(tool, args);
    const payload = unwrapMcpData<T>(raw);
    if (payload === null || payload === undefined) {
      throw new Error(`${tool} returned an empty payload`);
    }
    return payload;
  } catch (err) {
    throw toSanitizedRpcError(err);
  }
}

export async function previewChatContextEnvelope(
  params: PreviewContextEnvelopeParams,
): Promise<ContextEnvelopePreviewDto> {
  const args = buildScopeArgs(params);
  if (params.draftPrompt !== undefined) args.draft_prompt = params.draftPrompt;
  if (params.activeFile?.trim()) args.active_file = params.activeFile.trim();
  if (params.contextFiles && params.contextFiles.length > 0) {
    args.context_files = params.contextFiles;
  }
  if (params.taskLedgerDelta !== undefined) args.task_ledger_delta = params.taskLedgerDelta;
  if (params.turnId?.trim()) args.turn_id = params.turnId.trim();

  const data = await invokeEnvelopeTool<Record<string, unknown>>(
    'vox_chat_preview_context_envelope',
    args,
  );
  const sections = normalizeSections(data.sections);
  const sid = requireSessionId(params.sessionId);
  const totalTokens =
    finiteNumber(data.total_tokens) ??
    finiteNumber(data.total_estimated_tokens) ??
    sections.reduce((acc, s) => acc + s.tokens, 0);
  const totalChars =
    finiteNumber(data.total_chars) ??
    sections.reduce((acc, s) => acc + s.chars, 0);
  return {
    session_id: typeof data.session_id === 'string' && data.session_id.trim() ? data.session_id : sid,
    turn_id: (data.turn_id as string | null | undefined) ?? params.turnId ?? null,
    total_tokens: totalTokens,
    total_chars: totalChars,
    sections,
    facts: Array.isArray(data.facts) ? (data.facts as ContextEnvelopeFactDto[]) : undefined,
    project_id: (data.project_id as string | null | undefined) ?? params.projectId ?? null,
    repository_id: (data.repository_id as string | null | undefined) ?? params.repositoryId ?? null,
    repo_root: (data.repo_root as string | null | undefined) ?? params.repoRoot ?? null,
  };
}

export async function getChatCompactionSummary(
  params: EnvelopeScopeParams,
): Promise<CompactionSummaryDto> {
  const args = buildScopeArgs(params);
  const data = await invokeEnvelopeTool<Record<string, unknown>>(
    'vox_chat_compaction_get',
    args,
  );
  return normalizeCompactionSummary(data, requireSessionId(params.sessionId), '');
}

export async function setChatCompactionSummary(
  params: SetCompactionSummaryParams,
): Promise<CompactionSummaryDto> {
  const args = buildScopeArgs(params);
  if (params.summaryText !== undefined) args.summary_text = params.summaryText;
  if (params.reset !== undefined) args.reset = params.reset;
  const data = await invokeEnvelopeTool<Record<string, unknown>>(
    'vox_chat_compaction_set',
    args,
  );
  return normalizeCompactionSummary(
    data,
    requireSessionId(params.sessionId),
    params.reset ? '' : params.summaryText ?? '',
  );
}

export async function compactChatNow(params: CompactChatNowParams): Promise<unknown> {
  const args = buildScopeArgs(params);
  if (params.summary !== undefined) args.summary = params.summary;
  return invokeEnvelopeTool<unknown>('vox_chat_compact_up_to', args);
}

export async function getSessionPromptOverlay(
  sessionId: string,
  projectId?: string | null,
): Promise<string> {
  const key = sessionOverlayPrefKey(sessionId, projectId);
  const raw = await voxTransport.getGuiPreference(key);
  return typeof raw === 'string' ? raw : '';
}

export async function setSessionPromptOverlay(
  sessionId: string,
  overlay: string,
  projectId?: string | null,
): Promise<void> {
  const key = sessionOverlayPrefKey(sessionId, projectId);
  await voxTransport.setGuiPreference(key, overlay);
}

export async function getExcludedFacts(
  sessionId: string,
  projectId?: string | null,
): Promise<string[]> {
  const key = excludedFactsPrefKey(sessionId, projectId);
  const raw = await voxTransport.getGuiPreference(key);
  if (raw == null || raw.trim() === '') return [];
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (err) {
    throw new Error(
      `Malformed excluded facts preference: ${err instanceof Error ? err.message : String(err)}`,
    );
  }
  if (!Array.isArray(parsed)) {
    throw new Error('Malformed excluded facts preference: expected array');
  }
  return Array.from(
    new Set(
      parsed
        .filter((item): item is string => typeof item === 'string')
        .map((item) => item.trim())
        .filter((item) => item.length > 0),
    ),
  );
}

export async function setExcludedFacts(
  sessionId: string,
  factIds: string[],
  projectId?: string | null,
): Promise<void> {
  const key = excludedFactsPrefKey(sessionId, projectId);
  const normalized = Array.from(
    new Set(factIds.map((id) => id.trim()).filter((id) => id.length > 0)),
  );
  await voxTransport.setGuiPreference(key, JSON.stringify(normalized));
}

export async function updateContextMemoryFact(params: {
  key: string;
  value: string;
  projectId?: string | null;
  repositoryId?: string | null;
  agentId?: number;
}): Promise<void> {
  const key = params.key.trim();
  const value = params.value.trim();
  if (!key) throw toSanitizedRpcError('Fact key is required.');
  if (!value) throw toSanitizedRpcError('Fact value cannot be empty.');
  const payload: Record<string, unknown> = {
    agent_id: params.agentId ?? 0,
    key,
    value,
  };
  if (params.projectId?.trim()) payload.project_id = params.projectId.trim();
  if (params.repositoryId?.trim()) payload.repository_id = params.repositoryId.trim();
  try {
    const res = await voxTransport.invokeMcpTool('vox_memory_store', payload);
    unwrapMcpData(res);
  } catch (err) {
    throw toSanitizedRpcError(err);
  }
}
