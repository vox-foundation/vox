import { describe, it, expect, vi, beforeEach } from 'vitest';
import { renderHook, waitFor } from '@testing-library/react';
import { useWorkspaceIdentity } from './useWorkspaceIdentity';

const mockGetActiveAccount = vi.fn();

vi.mock('../transport', () => ({
  voxTransport: {
    getActiveAccount: () => mockGetActiveAccount(),
  },
}));

describe('useWorkspaceIdentity', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('defaults workspaceTitle to Operator before identity loads', () => {
    mockGetActiveAccount.mockReturnValue(new Promise(() => {}));
    const { result } = renderHook(() => useWorkspaceIdentity());
    expect(result.current.workspaceTitle).toBe('Operator');
  });

  it('uses display_name from get_active_account when available', async () => {
    mockGetActiveAccount.mockResolvedValue({ display_name: 'Alice' });
    const { result } = renderHook(() => useWorkspaceIdentity());
    await waitFor(() => expect(result.current.workspaceTitle).toBe('Alice'));
  });
});
