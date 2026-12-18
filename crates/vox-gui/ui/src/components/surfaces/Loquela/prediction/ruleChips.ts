export interface PredictionChip {
  id: string;
  label: string;
  prompt: string;
  origin: 'rule' | 'model';
  kind?: 'error' | 'diff' | 'test' | 'next' | 'reply';
}

export interface RuleChipMessage {
  role: string;
  text?: string;
  status?: string;
  error?: string;
  events?: ReadonlyArray<{ kind?: string; summary?: string; verified?: boolean }>;
}

export interface RuleChipContext {
  messages?: ReadonlyArray<RuleChipMessage>;
  hasFailedTermBlocks?: boolean;
  taskInProgress?: boolean;
  draftText?: string;
}

const MAX_RULE_CHIPS = 3;

/**
 * Deterministic zero-LLM follow-up chips derived solely from conversation & terminal state.
 * Always tagged `origin: 'rule'`.
 */
export function deriveRuleChips(ctx: RuleChipContext): PredictionChip[] {
  if (ctx.taskInProgress || (ctx.draftText ?? '').trim().length > 0) {
    return [];
  }

  const messages = ctx.messages ?? [];
  const lastMsg = messages.length > 0 ? messages[messages.length - 1] : undefined;
  const lastAssistant = [...messages].reverse().find((m) => m.role === 'assistant');
  const inspectMsg = lastAssistant ?? lastMsg;
  const body = `${inspectMsg?.text ?? ''}\n${inspectMsg?.error ?? ''}`;

  const hasError =
    Boolean(ctx.hasFailedTermBlocks) ||
    lastMsg?.status === 'failed' ||
    Boolean(lastMsg?.error) ||
    /\b(error|failed|failure|panic|exception|exit code)\b/i.test(body);

  const hasDiff =
    /\b(diff|patch|changed|edited|modified|updated|commit)\b/i.test(body) ||
    Boolean(inspectMsg?.events?.some((ev) => ev.kind === 'tool_receipt' || ev.kind === 'file_edit'));

  const hasTests = /\b(test|tests|vitest|cargo test|playwright|spec|passing|passed)\b/i.test(body);

  const candidates: PredictionChip[] = [];
  const pushUnique = (chip: PredictionChip) => {
    if (!candidates.some((c) => c.id === chip.id)) {
      candidates.push(chip);
    }
  };

  if (hasError) {
    pushUnique({
      id: 'rule-explain-error',
      label: 'Explain failure & fix',
      prompt: 'Explain why this failed and propose a minimal fix.',
      origin: 'rule',
      kind: 'error',
    });
    pushUnique({
      id: 'rule-rerun-check',
      label: 'Re-run failing check',
      prompt: 'Re-run the failing check and show the full output.',
      origin: 'rule',
      kind: 'test',
    });
  }

  if (hasDiff) {
    pushUnique({
      id: 'rule-show-diff',
      label: 'Show me the diff',
      prompt: 'Show me the diff and summarize each change.',
      origin: 'rule',
      kind: 'diff',
    });
    pushUnique({
      id: 'rule-run-tests',
      label: 'Run tests',
      prompt: 'Run the relevant tests to verify these changes.',
      origin: 'rule',
      kind: 'test',
    });
  }

  if (hasTests) {
    pushUnique({
      id: 'rule-next-step',
      label: 'What next?',
      prompt: 'What is the next highest-priority step?',
      origin: 'rule',
      kind: 'next',
    });
  }

  if (
    candidates.length < 2 &&
    lastAssistant &&
    (lastAssistant.status === 'done' || (!lastAssistant.status && Boolean(lastAssistant.text?.trim())))
  ) {
    pushUnique({
      id: 'rule-run-tests',
      label: 'Run tests',
      prompt: 'Run the relevant tests to verify these changes.',
      origin: 'rule',
      kind: 'test',
    });
    pushUnique({
      id: 'rule-show-diff',
      label: 'Show me the diff',
      prompt: 'Show me the diff and summarize each change.',
      origin: 'rule',
      kind: 'diff',
    });
  }

  return candidates.slice(0, MAX_RULE_CHIPS);
}
