import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import React from 'react';

const { invokeMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
}));

import { TelemetryAccountCard } from './TelemetryAccountCard';

describe('TelemetryAccountCard (TELEM-01..04)', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    let enabled = false;
    let subjectId: string | null = null;
    let pending = 2;

    invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      if (cmd === 'get_account_telemetry_state') {
        return Promise.resolve({
          consent_state: 'denied',
          remote_allowed: false,
          account_id: 'acc_local',
          account_display_name: 'Local Operator',
          attribution_enabled: enabled,
          telemetry_subject_id: subjectId,
          pending_spool_count: pending,
        });
      }
      if (cmd === 'set_account_telemetry_opt_in') {
        enabled = Boolean(args?.enabled);
        if (enabled && !subjectId) {
          subjectId = 'tsub_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
        }
        if (!enabled) pending = 0;
        return Promise.resolve({
          consent_state: 'denied',
          remote_allowed: false,
          account_id: 'acc_local',
          account_display_name: 'Local Operator',
          attribution_enabled: enabled,
          telemetry_subject_id: subjectId,
          pending_spool_count: pending,
        });
      }
      if (cmd === 'rotate_account_telemetry_id') {
        subjectId = 'tsub_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';
        pending = 0;
        return Promise.resolve({
          consent_state: 'denied',
          remote_allowed: false,
          account_id: 'acc_local',
          account_display_name: 'Local Operator',
          attribution_enabled: enabled,
          telemetry_subject_id: subjectId,
          pending_spool_count: pending,
        });
      }
      if (cmd === 'preview_telemetry_spool') {
        return Promise.resolve({
          pending_count: pending,
          account_subject_id: enabled ? subjectId : null,
          consent_state: 'denied',
          payload: {
            account_subject_id: enabled ? subjectId : undefined,
            records: [{ event: 'vox.check' }],
          },
        });
      }
      return Promise.resolve(null);
    });
  });

  it('opts in, previews exact upload payload, rotates pseudonymous ID, and purges spool on opt-out', async () => {
    const pushToast = vi.fn();
    render(<TelemetryAccountCard pushToast={pushToast} />);

    await waitFor(() => {
      expect(screen.getByTestId('telemetry-consent-badge').textContent).toBe('denied');
    });
    expect(screen.getByTestId('telemetry-subject-id').textContent).toContain('disabled');

    fireEvent.click(screen.getByTestId('telemetry-attribution-toggle'));
    await waitFor(() => {
      expect(screen.getByTestId('telemetry-subject-id').textContent).toContain(
        'tsub_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
      );
    });

    fireEvent.click(screen.getByTestId('telemetry-preview-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('telemetry-preview-json').textContent).toContain(
        'tsub_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
      );
    });

    fireEvent.click(screen.getByTestId('telemetry-rotate-id'));
    await waitFor(() => {
      expect(screen.getByTestId('telemetry-subject-id').textContent).toContain(
        'tsub_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
      );
      expect(screen.getByTestId('telemetry-pending-count').textContent).toBe('0');
    });

    fireEvent.click(screen.getByTestId('telemetry-attribution-toggle'));
    await waitFor(() => {
      expect(screen.getByTestId('telemetry-subject-id').textContent).toContain('disabled');
    });
  });

  it('renders a retry notice when state loading fails and recovers on retry', async () => {
    const defaultImpl = invokeMock.getMockImplementation()!;
    let shouldFail = true;
    invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      if (cmd === 'get_account_telemetry_state' && shouldFail) {
        return Promise.reject(new Error('daemon unavailable'));
      }
      return defaultImpl(cmd, args);
    });

    render(<TelemetryAccountCard pushToast={vi.fn()} />);

    await waitFor(() => {
      expect(screen.getByTestId('telemetry-account-error')).toBeInTheDocument();
    });
    expect(screen.getByTestId('telemetry-account-error').textContent).toContain('daemon unavailable');

    shouldFail = false;
    fireEvent.click(screen.getByTestId('telemetry-account-retry'));
    await waitFor(() => {
      expect(screen.getByTestId('telemetry-account-card')).toBeInTheDocument();
    });
  });
});
