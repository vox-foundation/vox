import React, { useEffect, useId, useMemo, useRef, useState } from 'react';
import { Popover as PopoverPrimitive } from 'radix-ui';
import type { ChatTurnProvenanceDto, TurnEventDto } from '../../../types/dashboard';
import { Icon } from '../../ui/Icons';
import {
  ProvenanceHoverPopover,
  resolveTurnProvenance,
  type ResolvedTurnProvenance,
} from './ProvenanceHoverPopover';

export { resolveTurnProvenance, type ResolvedTurnProvenance };

export interface TurnProvenancePillProps {
  messageId: string;
  provenance?: ChatTurnProvenanceDto | null;
  events?: TurnEventDto[];
  modelId?: string;
  selectionReason?: string;
  latencyMs?: number;
  hoverOpenDelayMs?: number;
  hoverCloseDelayMs?: number;
}

export function TurnProvenancePill({
  messageId,
  provenance,
  events,
  modelId,
  selectionReason,
  latencyMs,
  hoverOpenDelayMs = 120,
  hoverCloseDelayMs = 160,
}: TurnProvenancePillProps) {
  const resolved = useMemo(
    () => resolveTurnProvenance({ provenance, events, modelId, selectionReason, latencyMs }),
    [provenance, events, modelId, selectionReason, latencyMs],
  );
  const [open, setOpen] = useState(false);
  const popoverId = useId();
  const openTimerRef = useRef<number | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const pointerDownRef = useRef(false);
  const suppressFocusOpenRef = useRef(false);

  const clearTimers = () => {
    if (openTimerRef.current !== null) {
      window.clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
  };

  useEffect(() => clearTimers, []);

  const scheduleOpen = () => {
    clearTimers();
    if (hoverOpenDelayMs <= 0) {
      setOpen(true);
      return;
    }
    openTimerRef.current = window.setTimeout(() => setOpen(true), hoverOpenDelayMs);
  };

  const scheduleClose = () => {
    clearTimers();
    closeTimerRef.current = window.setTimeout(() => setOpen(false), hoverCloseDelayMs);
  };

  const dismiss = () => {
    clearTimers();
    suppressFocusOpenRef.current = true;
    setOpen(false);
  };

  const Glyph =
    resolved.tierKey === 'local'
      ? Icon.cpu
      : resolved.tierKey === 'mesh'
        ? Icon.flow
        : Icon.globe;

  return (
    <PopoverPrimitive.Root open={open} onOpenChange={setOpen}>
      <PopoverPrimitive.Trigger asChild>
        <button
          type="button"
          data-slot="provenance-pill"
          data-testid="turn-provenance-pill"
          data-message-id={messageId}
          data-tier={resolved.tierKey}
          data-resolved-from={resolved.resolvedFrom ?? 'legacy'}
          aria-expanded={open}
          aria-controls={open ? popoverId : undefined}
          aria-label={`Provenance: ${resolved.tierLabel} · ${resolved.modelLabel}`}
          onPointerDown={() => {
            pointerDownRef.current = true;
          }}
          onClick={() => {
            pointerDownRef.current = false;
            suppressFocusOpenRef.current = false;
            clearTimers();
          }}
          onMouseEnter={scheduleOpen}
          onMouseLeave={scheduleClose}
          onFocus={() => {
            if (!pointerDownRef.current && !suppressFocusOpenRef.current) {
              clearTimers();
              setOpen(true);
            }
          }}
          onBlur={() => {
            pointerDownRef.current = false;
            suppressFocusOpenRef.current = false;
          }}
          onKeyDown={(e) => {
            if (e.key === 'Escape' && open) {
              e.preventDefault();
              e.stopPropagation();
              dismiss();
            }
          }}
          className="inline-flex max-w-full items-center gap-1.5 rounded-full border border-border-subtle bg-bg-elevated px-2 py-0.5 font-mono text-[11px] normal-case tracking-normal text-text-primary transition hover:border-brass/50 focus-visible:border-brass focus-visible:outline-none"
        >
          <Glyph className="size-3 shrink-0 text-brass" aria-hidden="true" />
          <span className="truncate">
            {resolved.tierLabel} · {resolved.modelLabel}
          </span>
          {resolved.viaGateway && (
            <span
              data-slot="provenance-gateway-badge"
              data-testid="turn-provenance-gateway-badge"
              className="shrink-0 rounded border border-brass/35 bg-brass/10 px-1 text-[11px] text-text-secondary"
            >
              via {resolved.viaGateway}
            </span>
          )}
        </button>
      </PopoverPrimitive.Trigger>
      <ProvenanceHoverPopover
        id={popoverId}
        provenance={resolved}
        onPointerEnter={clearTimers}
        onPointerLeave={scheduleClose}
        onDismiss={dismiss}
      />
    </PopoverPrimitive.Root>
  );
}
