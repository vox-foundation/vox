import React, { useCallback, useEffect, useState } from 'react';
import { invokeCmd } from '../../../transport';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { Glass } from '../../ui/Glass';
import { GateBadge, parseGateFlag } from './GateBadge';

/** Mirror of `vox_populi::mens::cell_scorecard` as served by `mens_cell_scorecard`. */
type Verdict =
  | 'not_trained'
  | 'no_receipt'
  | 'passed'
  | 'failed'
  | 'inconclusive'
  | 'needs_re_gate'
  | 'unknown';

const VERDICTS: readonly string[] = [
  'not_trained',
  'no_receipt',
  'passed',
  'failed',
  'inconclusive',
  'needs_re_gate',
  'unknown',
];

interface Attempts {
  counted: number;
  cap: number;
  logged: number;
}

interface Diagnosis {
  class: string;
  cause_fields: string[];
  summary: string;
}

type GateFlagValue = Exclude<ReturnType<typeof parseGateFlag>, 'malformed'>;

interface CellRowView {
  spoke: string;
  size: string;
  verdict: Verdict;
  reason: string | null;
  attempts: Attempts | null;
  ended: boolean;
  exhausted: boolean;
  diagnosis: Diagnosis | null;
  latest_kind: string | null;
  /** Why a `passed` verdict is not a plain pass (capped, incomplete, regate, ended, unverified); null otherwise. */
  provisional: string | null;
  gate_flag: GateFlagValue;
}

export interface CellScorecardView {
  spokes: string[];
  sizes: string[];
  rows: CellRowView[];
}

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null;
const isStrArray = (v: unknown): v is string[] => Array.isArray(v) && v.every((s) => typeof s === 'string');
const isCount = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v) && v >= 0;

function parseRow(value: unknown): CellRowView | 'malformed' {
  if (!isObj(value)) return 'malformed';
  const { spoke, size, verdict, reason, attempts, ended, exhausted, diagnosis, latest_kind, provisional, gate_flag } =
    value;
  if (typeof spoke !== 'string' || typeof size !== 'string') return 'malformed';
  let att: Attempts | null = null;
  if (attempts !== null && attempts !== undefined) {
    if (!isObj(attempts) || !isCount(attempts.counted) || !isCount(attempts.cap) || !isCount(attempts.logged)) {
      return 'malformed';
    }
    att = { counted: attempts.counted, cap: attempts.cap, logged: attempts.logged };
  }
  let diag: Diagnosis | null = null;
  if (diagnosis !== null && diagnosis !== undefined) {
    if (!isObj(diagnosis) || typeof diagnosis.class !== 'string' || !isStrArray(diagnosis.cause_fields)) {
      return 'malformed';
    }
    diag = {
      class: diagnosis.class,
      cause_fields: diagnosis.cause_fields,
      summary: typeof diagnosis.summary === 'string' ? diagnosis.summary : '',
    };
  }
  const flag = parseGateFlag(gate_flag);
  const reasonText = typeof reason === 'string' ? reason : null;
  // Fail closed: an unrecognised verdict or an unreadable gate flag is `unknown`, never a pass.
  let v: Verdict;
  let why = reasonText;
  if (typeof verdict !== 'string' || !VERDICTS.includes(verdict)) {
    v = 'unknown';
    why = 'unrecognised verdict';
  } else if (flag === 'malformed') {
    v = 'unknown';
    why = 'gate data is missing or unreadable';
  } else if (provisional !== null && provisional !== undefined && typeof provisional !== 'string') {
    v = 'unknown';
    why = 'run qualifier is unreadable';
  } else {
    v = verdict as Verdict;
  }
  return {
    spoke,
    size,
    verdict: v,
    reason: why,
    attempts: att,
    ended: ended === true,
    exhausted: exhausted === true,
    diagnosis: diag,
    latest_kind: typeof latest_kind === 'string' ? latest_kind : null,
    provisional: typeof provisional === 'string' && provisional !== '' ? provisional : null,
    // A downgraded row drops its flag so the cell shows the unknown fallback, not a stale green state.
    gate_flag: flag === 'malformed' || v !== verdict ? null : flag,
  };
}

/** Validates the IPC payload field by field; anything off is `'malformed'`, never a partial grid. */
export function parseCellScorecard(value: unknown): CellScorecardView | 'malformed' {
  if (!isObj(value) || value.schema !== 'vox_mens_cell_scorecard_v1') return 'malformed';
  if (!isStrArray(value.spokes) || !isStrArray(value.sizes) || !Array.isArray(value.rows)) return 'malformed';
  const rows: CellRowView[] = [];
  for (const raw of value.rows) {
    const row = parseRow(raw);
    if (row === 'malformed') return 'malformed';
    rows.push(row);
  }
  return { spokes: value.spokes, sizes: value.sizes, rows };
}

const NOT_COUNTED_KINDS = ['capped', 'regate', 'incomplete'];

/** What a provisional pass says; an unrecognised qualifier still reads as not counted, never as a plain pass. */
const PROVISIONAL_TEXT: Record<string, string> = {
  capped: 'pass (capped run, not counted)',
  incomplete: 'pass (incomplete run, not counted)',
  regate: 'pass (re-gate only, not counted)',
  ended: 'pass (cell ended by a capacity limit)',
};
const provisionalText = (p: string) => PROVISIONAL_TEXT[p] ?? 'pass (unverified run, not counted)';

function Cell({ row }: { row: CellRowView }) {
  if (row.verdict === 'not_trained') {
    return <span className="text-text-muted">not trained</span>;
  }
  const a = row.attempts;
  const flagForBadge = row.gate_flag ?? {
    state: 'unknown',
    spoke: row.spoke,
    reason: row.reason ?? 'gate data is missing or unreadable',
  };
  return (
    <div className="flex flex-col items-start gap-0.5">
      {row.verdict === 'passed' && !row.provisional && (
        <span className="font-semibold text-(--color-status-pass)">Gate: pass</span>
      )}
      {row.verdict === 'passed' && row.provisional && (
        <span
          data-testid="cell-scorecard-provisional"
          title="The gate reads pass, but the adapter did not come from a complete counted run."
          className="font-semibold text-(--color-status-warn)"
        >
          {provisionalText(row.provisional)}
        </span>
      )}
      {row.verdict === 'no_receipt' && <span title={row.reason ?? undefined}>no receipt</span>}
      {(row.verdict === 'failed' ||
        row.verdict === 'inconclusive' ||
        row.verdict === 'needs_re_gate' ||
        row.verdict === 'unknown') && <GateBadge reports={{ gate_flag: flagForBadge }} />}
      {a && (
        <span className="text-text-secondary">
          {a.counted}/{a.cap}
          {a.logged > 0 ? ` · ${a.logged} logged (not counted)` : ''}
        </span>
      )}
      {a && row.exhausted && <span className="font-semibold">{`EXHAUSTED: ${a.cap}/${a.cap}`}</span>}
      {row.ended && <span className="font-semibold">ENDED: capacity limit</span>}
      {row.latest_kind && NOT_COUNTED_KINDS.includes(row.latest_kind) && (
        <span className="text-text-secondary">{`latest run: ${row.latest_kind} (not counted)`}</span>
      )}
      {!a && row.reason && <span className="text-text-secondary">{row.reason}</span>}
      {row.diagnosis && (
        <span title={row.diagnosis.summary} className="text-text-secondary">
          {`diagnosis: ${row.diagnosis.class}`}
          {row.diagnosis.cause_fields.length > 0 ? ` (${row.diagnosis.cause_fields.join(', ')})` : ''}
        </span>
      )}
    </div>
  );
}

const TITLE = 'Spoke × size scorecard';

type State =
  | { kind: 'loading' }
  | { kind: 'error'; message: string }
  | { kind: 'ok'; data: CellScorecardView };

export function CellScorecard({ reloadToken }: { reloadToken?: number }) {
  const [state, setState] = useState<State>({ kind: 'loading' });
  const [manual, setManual] = useState(0);

  useEffect(() => {
    let alive = true;
    setState({ kind: 'loading' });
    invokeCmd<unknown>('mens_cell_scorecard')
      .then((raw) => {
        if (!alive) return;
        const data = parseCellScorecard(raw);
        setState(
          data === 'malformed'
            ? { kind: 'error', message: 'the backend sent an unreadable scorecard' }
            : { kind: 'ok', data },
        );
      })
      .catch((e: unknown) => {
        if (alive) setState({ kind: 'error', message: sanitizeErrorForToast(e instanceof Error ? e.message : e) });
      });
    return () => {
      alive = false;
    };
  }, [reloadToken, manual]);

  const refresh = useCallback(() => setManual((n) => n + 1), []);

  return (
    <Glass size="sm" data-testid="cell-scorecard">
      <div className="mb-2 flex items-center justify-between">
        <h3 className="font-display text-[12px] tracking-wider uppercase text-text-secondary">{TITLE}</h3>
        <button
          type="button"
          onClick={refresh}
          className="rounded-lg border border-border-subtle px-2 py-0.5 text-[11px] text-text-secondary hover:text-text-primary"
        >
          Refresh
        </button>
      </div>
      {state.kind === 'loading' && <p className="text-[11px] text-text-muted">Loading scorecard…</p>}
      {state.kind === 'error' && (
        <p role="alert" className="text-[11px] text-(--color-status-fail)">
          {`Scorecard unavailable: ${state.message}`}
        </p>
      )}
      {state.kind === 'ok' && (
        <div className="overflow-x-auto">
          <table aria-label={TITLE} className="w-full border-collapse text-left font-mono text-[11px]">
            <thead>
              <tr className="border-b border-border-subtle text-text-secondary">
                <th scope="col" className="py-1 pr-2">
                  Size
                </th>
                {state.data.spokes.map((sp) => (
                  <th key={sp} scope="col" className="border-l border-border-subtle/35 px-2 py-1">
                    {sp}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-border-subtle/50">
              {state.data.sizes.map((size) => (
                <tr key={size}>
                  <th scope="row" className="py-1 pr-2 font-semibold">
                    {size}
                  </th>
                  {state.data.spokes.map((sp) => {
                    const row = state.data.rows.find((r) => r.spoke === sp && r.size === size);
                    return (
                      <td
                        key={sp}
                        data-testid={`cell-scorecard-cell-${sp}-${size}`}
                        className="border-l border-border-subtle/35 px-2 py-1 align-top"
                      >
                        {row ? <Cell row={row} /> : <span className="text-text-muted">not trained</span>}
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Glass>
  );
}
