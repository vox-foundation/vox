export interface GhostAcceptKeyParams {
  key: string;
  ghost: string;
  value: string;
  selectionStart: number | null | undefined;
  selectionEnd: number | null | undefined;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  shiftKey?: boolean;
  isComposing?: boolean;
}

export type GhostKeyDecision = 'accept' | 'dismiss' | 'ignore';

/**
 * Pure key-handling predicate for inline ghost completions:
 * - `Tab` accepts whenever `ghost` is non-empty (unmodified).
 * - `ArrowRight` accepts ONLY when the caret is collapsed at the end of `value`
 *   (`selectionStart === selectionEnd && selectionEnd === value.length`) and `ghost` is non-empty.
 * - `Enter` NEVER accepts bare ghost text.
 */
export function isGhostAcceptKey(params: GhostAcceptKeyParams): boolean {
  const {
    key,
    ghost,
    value,
    selectionStart,
    selectionEnd,
    ctrlKey = false,
    metaKey = false,
    altKey = false,
    shiftKey = false,
    isComposing = false,
  } = params;
  if (!ghost || isComposing || ctrlKey || metaKey || altKey || shiftKey) {
    return false;
  }
  if (key === 'Tab') {
    return true;
  }
  if (key === 'ArrowRight') {
    return (
      typeof selectionStart === 'number' &&
      typeof selectionEnd === 'number' &&
      selectionStart === selectionEnd &&
      selectionEnd === value.length
    );
  }
  return false;
}

/**
 * Pure key-handling predicate for dismissing active ghost text with `Escape`.
 */
export function isGhostDismissKey(params: {
  key: string;
  ghost: string;
  isComposing?: boolean;
}): boolean {
  return Boolean(params.ghost) && !params.isComposing && params.key === 'Escape';
}

export function resolveGhostKeyDecision(params: GhostAcceptKeyParams): GhostKeyDecision {
  if (isGhostAcceptKey(params)) return 'accept';
  if (isGhostDismissKey(params)) return 'dismiss';
  return 'ignore';
}
