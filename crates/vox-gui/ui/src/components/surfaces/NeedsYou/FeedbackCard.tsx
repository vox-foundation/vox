import React, { useState } from 'react';
import { Glass } from '../../ui/Glass';
import { Pill } from '../../ui/Pill';
import { Icon } from '../../ui/Icons';
import type { FeedbackRow } from '../../../transport';

interface Props {
  row: FeedbackRow;
  onResolve: (id: string, action: Record<string, any>) => void | Promise<void>;
  onOpenContext: (id: string) => void;
}

export function FeedbackCard({ row, onResolve, onOpenContext }: Props) {
  const [answering, setAnswering] = useState(false);
  const [draftAnswer, setDraftAnswer] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const submitFreeText = async () => {
    const trimmed = draftAnswer.trim();
    if (!trimmed || submitting) return;
    setSubmitting(true);
    try {
      await onResolve(row.feedbackId, { action: 'answer', option: null, text: trimmed });
      setDraftAnswer('');
      setAnswering(false);
    } finally {
      setSubmitting(false);
    }
  };

  if (row.kind === 'skill_proposal') {
    return (
      <Glass size="sm" className="border-b border-border-subtle">
        <div className="flex items-center gap-2 mb-1">
          <Pill phase="Clarification" label="Skill Proposal" />
          <span className="text-[10px] text-text-muted font-mono">{row.feedbackId}</span>
        </div>
        <p className="text-xs text-text-secondary mb-2">{row.prompt}</p>
        <div className="flex gap-1.5 flex-wrap">
          <button
            type="button"
            aria-label="Save as skill"
            className="text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-(--color-status-pass)/40 text-(--color-status-pass) bg-(--color-status-pass)/10 hover:bg-(--color-status-pass)/20"
            onClick={() => onResolve(row.feedbackId, { action: 'accept_skill' })}
          >
            Save as skill
          </button>
          <button
            type="button"
            aria-label="Dismiss this skill proposal"
            className="text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-border-subtle text-text-muted hover:bg-overlay-subtle"
            onClick={() => onResolve(row.feedbackId, { action: 'skip' })}
          >
            Dismiss
          </button>
        </div>
      </Glass>
    );
  }
  const isDoubt = row.kind === 'doubt';
  const isWithheld = row.surface === 'withheld' || row.autoSteered === true;
  const channelLabel = row.channel ?? 'clarification';
  const gainLabel = `${row.infoGainBits.toFixed(2)} bits`;
  return (
    <Glass size="sm" className="border-b border-border-subtle">
      <div className="flex flex-wrap items-center gap-2 mb-1">
        <Pill phase={isDoubt ? 'Doubted' : 'Verifying'} label={isDoubt ? 'Doubt' : 'Clarification'} />
        {isWithheld && (
          <span
            data-testid={`feedback-auto-steered-badge-${row.feedbackId}`}
            className="rounded border border-brass/35 bg-brass/10 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-brass"
          >
            [Auto-Steered]
          </span>
        )}
        <span className="text-[10px] text-text-muted font-mono">{row.feedbackId}</span>
        {isWithheld && (
          <span className="text-[10px] text-text-muted font-mono">
            {`${channelLabel}${row.pesterKind ? ` · ${row.pesterKind}` : ''} · ${gainLabel}`}
          </span>
        )}
        {row.gates.length > 0 && (
          <span className="text-[11px] text-text-muted">parks {row.gates.length} task{row.gates.length > 1 ? 's' : ''}</span>
        )}
      </div>
      <button
        type="button"
        className="text-xs text-text-secondary mb-2 text-left block w-full hover:underline"
        title="Open context"
        onClick={() => onOpenContext(row.feedbackId)}
      >
        {row.prompt}
      </button>
      {row.policyReason && isWithheld && (
        <p className="mb-2 font-mono text-[10px] text-text-muted">{`Policy: ${row.policyReason}`}</p>
      )}
      <div className="flex gap-1.5 flex-wrap">
        {isDoubt ? (
          <>
            <button
              type="button"
              aria-label="Overrule the doubt"
              className="text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-(--color-status-pass)/40 text-(--color-status-pass) bg-(--color-status-pass)/10 inline-flex items-center gap-1 hover:bg-(--color-status-pass)/20"
              onClick={() => onResolve(row.feedbackId, { action: 'overrule' })}
            >
              <Icon.gavel className="size-3.5" />Overrule
            </button>
            <button
              type="button"
              title="Let the agent verify"
              className="text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-border-subtle text-text-muted hover:bg-overlay-subtle"
              onClick={() => onResolve(row.feedbackId, { action: 'let_verify' })}
            >
              Let it verify
            </button>
          </>
        ) : (
          <>
            {row.options.map((opt, i) => (
              <button
                key={i}
                type="button"
                aria-label={`Answer: ${opt}`}
                className="text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-(--color-status-pass)/40 text-(--color-status-pass) bg-(--color-status-pass)/10 hover:bg-(--color-status-pass)/20"
                onClick={() => onResolve(row.feedbackId, { action: 'answer', option: i, text: null })}
              >
                {opt}
              </button>
            ))}
            {isWithheld ? (
              <>
                <button
                  type="button"
                  aria-label="Should have asked — Answer"
                  className="inline-flex items-center gap-1 text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-brass/45 text-brass bg-brass/10 hover:bg-brass/20"
                  onClick={() => setAnswering((prev) => !prev)}
                >
                  <Icon.penQuill className="size-3 shrink-0" aria-hidden="true" />
                  <span>Should have asked — Answer…</span>
                </button>
                <button
                  type="button"
                  aria-label="Confirm auto-steer suppression"
                  className="text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-border-subtle text-text-muted hover:bg-overlay-subtle"
                  onClick={() => onResolve(row.feedbackId, { action: 'skip' })}
                >
                  Good auto-steer (Keep suppressing)
                </button>
              </>
            ) : (
              <>
                <button
                  type="button"
                  aria-label="Answer in free text"
                  className="inline-flex items-center gap-1 text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-border-subtle text-text-muted hover:bg-overlay-subtle"
                  onClick={() => setAnswering((prev) => !prev)}
                >
                  <Icon.penQuill className="size-3 shrink-0" aria-hidden="true" />
                  <span>Answer…</span>
                </button>
                <button
                  type="button"
                  aria-label="Skip this question"
                  className="text-[11px] font-semibold px-2.5 py-1 rounded-sm border border-border-subtle text-text-muted hover:bg-overlay-subtle"
                  onClick={() => onResolve(row.feedbackId, { action: 'skip' })}
                >
                  Skip
                </button>
              </>
            )}
          </>
        )}
      </div>
      {!isDoubt && answering && (
        <div className="mt-2 flex flex-wrap items-center gap-1.5 border-t border-border-subtle pt-2">
          <input
            type="text"
            value={draftAnswer}
            onChange={(e) => setDraftAnswer(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                void submitFreeText();
              }
            }}
            aria-label="Clarification answer text"
            placeholder="Type answer for the agent..."
            disabled={submitting}
            className="min-w-0 flex-1 rounded-sm border border-border-subtle bg-bg-elevated px-2 py-1 font-mono text-[11px] text-text-primary focus:border-brass focus:outline-none disabled:opacity-60"
          />
          <button
            type="button"
            disabled={draftAnswer.trim().length === 0 || submitting}
            onClick={() => void submitFreeText()}
            className="rounded-sm border border-(--color-status-pass)/40 bg-(--color-status-pass)/10 px-2.5 py-1 text-[11px] font-semibold text-(--color-status-pass) hover:bg-(--color-status-pass)/20 disabled:opacity-50"
          >
            {submitting ? 'Sending…' : 'Send Answer'}
          </button>
        </div>
      )}
    </Glass>
  );
}
