import React, { useEffect } from 'react';
import { recordGamifyGuiEvent } from '../../../lib/gamifyGuiEvents';
import { HarnessRiverPanel, type HarnessRiverPanelProps } from './HarnessRiverPanel';
import { HarnessRiver } from './HarnessRiver';

export type HarnessRedirectProps = HarnessRiverPanelProps;

/**
 * Axis Harness River surface — serves both the dockable 'harness' panel in ChatSurface
 * and the full Workspace -> Harness view while preserving composer focus actions.
 * Includes live event feed for free-pool/risk/task receipts (v12.0 RIV).
 */
export function HarnessRedirect(props: HarnessRedirectProps) {
  const { gamifyEnabled } = props;
  useEffect(() => {
    void recordGamifyGuiEvent('harness_redirect_viewed', undefined, { enabled: gamifyEnabled });
  }, [gamifyEnabled]);

  return (
    <div data-testid="harness-redirect-with-river" className="flex h-full min-h-0 flex-col">
      <div className="min-h-0 flex-1 overflow-auto">
        <HarnessRiverPanel {...props} />
      </div>
      <div className="max-h-48 shrink-0 border-t border-border-subtle">
        <HarnessRiver />
      </div>
    </div>
  );
}
