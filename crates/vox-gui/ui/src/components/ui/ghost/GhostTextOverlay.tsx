import React from 'react';

export interface GhostTextOverlayProps {
  /** Ghost completion suffix to display. */
  ghost: string;
  /** Draft prefix rendered invisibly in `overlay` mode so `ghost` aligns right after typed text. */
  prefix?: string;
  /**
   * - `inline`: renders only the `<span data-testid="ghost">` inside an existing highlight mirror.
   * - `overlay`: renders an absolute pointer-events-none mirror container over/behind a plain textarea.
   */
  mode?: 'inline' | 'overlay';
  /** Keep the inline span mounted even when empty (preserves Console highlight mirror DOM). */
  keepMounted?: boolean;
  /** Controls visibility independently of `ghost` (e.g. caret-at-end check). */
  visible?: boolean;
  testId?: string;
  className?: string;
  overlayClassName?: string;
  overlayRef?: React.Ref<HTMLDivElement>;
  style?: React.CSSProperties;
}

export function GhostTextOverlay({
  ghost,
  prefix = '',
  mode = 'inline',
  keepMounted = false,
  visible = true,
  testId = 'ghost',
  className = 'text-text-muted opacity-60',
  overlayClassName = 'pointer-events-none absolute inset-0 overflow-hidden whitespace-pre-wrap break-words',
  overlayRef,
  style,
}: GhostTextOverlayProps) {
  const active = visible && ghost.length > 0;

  if (mode === 'inline') {
    if (!keepMounted && !active) return null;
    return (
      <span data-testid={testId} aria-hidden="true" className={className}>
        {active ? ghost : ''}
      </span>
    );
  }

  if (!active) return null;

  return (
    <div ref={overlayRef} aria-hidden="true" style={style} className={overlayClassName}>
      <span className="invisible">{prefix}</span>
      <span data-testid={testId} className={className}>
        {ghost}
      </span>
    </div>
  );
}
