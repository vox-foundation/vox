import React from 'react';
import { Info } from 'lucide-react';
import { Tooltip } from '../ui/Tooltip';
import { cn } from '../../lib/cn';

export interface WhatWhyTooltipProps {
  /** Short name of the VCS, firewall, or scheduling concept. */
  term: string;
  /** Concise explanation of what the control or indicator does. */
  what: string;
  /** Rationale explaining why this safeguard or policy exists. */
  why: string;
  side?: 'top' | 'right' | 'bottom' | 'left';
  className?: string;
}

/**
 * Progressive-disclosure What & Why tooltip for VCS, Bookmark Firewall, lease,
 * dedup, and pity-timer controls. Uses crisp vector iconography (zero emojis).
 */
export function WhatWhyTooltip({
  term,
  what,
  why,
  side = 'top',
  className,
}: WhatWhyTooltipProps) {
  return (
    <Tooltip
      side={side}
      className="max-w-sm space-y-1.5 p-2.5 text-left"
      content={
        <div className="space-y-1">
          <div className="font-medium text-text-primary">{term}</div>
          <p className="text-[11px] leading-snug text-text-secondary">
            <span className="font-medium text-text-primary">What: </span>
            {what}
          </p>
          <p className="text-[11px] leading-snug text-text-secondary">
            <span className="font-medium text-text-primary">Why: </span>
            {why}
          </p>
        </div>
      }
    >
      <button
        type="button"
        aria-label={`About ${term}`}
        className={cn(
          'inline-flex size-4 shrink-0 items-center justify-center rounded-full text-text-muted transition-colors hover:text-text-primary focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
          className,
        )}
      >
        <Info className="size-3.5" strokeWidth={1.5} aria-hidden="true" />
      </button>
    </Tooltip>
  );
}
