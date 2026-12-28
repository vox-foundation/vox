import { describe, it, expect, vi, beforeEach } from 'vitest';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import React from 'react';
import { OpenWikiDiffPane } from './OpenWikiDiffPane';
import { OpenWikiHealStudio } from './OpenWikiHealStudio';
import type { KbHealProposalDto } from './docReaderHelpers';

const mockInvokeMcpTool = vi.fn();

vi.mock('../../../transport', () => ({
  voxTransport: {
    invokeMcpTool: (...args: unknown[]) => mockInvokeMcpTool(...args),
  },
}));

describe('OpenWikiHealStudio & OpenWikiDiffPane', () => {
  let proposalStatus: string;

  beforeEach(() => {
    proposalStatus = 'pending';
    mockInvokeMcpTool.mockReset();
    mockInvokeMcpTool.mockImplementation((tool: string, args?: Record<string, unknown>) => {
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_heal_approve') {
        proposalStatus = 'approved';
        return Promise.resolve({
          is_error: false,
          result: { success: true, data: { status: 'approved', proposal_id: args.proposal_id } },
        });
      }
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_status') {
        return Promise.resolve({
          is_error: false,
          result: {
            success: true,
            data: {
              initialized: true,
              page_count: 6,
              total_pages: 6,
              auto_region_count: 6,
              legacy_mermaid_blocks: 0,
              stale_pages: ['interfaces-and-apis.md'],
              pages: [
                {
                  rel_path: 'README.md',
                  doc_path: 'docs/src/openwiki/README.md',
                  exists: true,
                },
                {
                  rel_path: 'interfaces-and-apis.md',
                  doc_path: 'docs/src/openwiki/interfaces-and-apis.md',
                  exists: true,
                },
              ],
            },
          },
        });
      }
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_heal_list') {
        return Promise.resolve({
          is_error: false,
          result: {
            success: true,
            data: {
              proposals: [
                {
                  id: 'heal-p1',
                  repository_id: 'vox-main',
                  doc_path: 'docs/src/openwiki/interfaces-and-apis.md',
                  tier: 2,
                  status: proposalStatus,
                  summary: 'Refresh endpoint signature citation in Layer 2.',
                  unified_diff:
                    '--- a/docs/src/openwiki/interfaces-and-apis.md\n+++ b/docs/src/openwiki/interfaces-and-apis.md\n@@ -1 +1 @@\n-old endpoint\n+new grounded endpoint',
                  original_hash: 'abc123',
                  patched_markdown: '# Interfaces\nnew grounded endpoint',
                  evidence_citations: ['[crates/vox-cli/src/lib.rs:L10-L24]'],
                  gate_report_json: {
                    rewrite_guard_passed: true,
                    doc_lint_passed: true,
                    diagram_check_passed: true,
                    doctest_passed: true,
                  },
                },
              ],
            },
          },
        });
      }
      return Promise.resolve({
        is_error: false,
        result: { success: true, data: {} },
      });
    });
  });

  it('renders VoxDiagram: FAIL when gate_report_json.diagram_check_passed === false', () => {
    const proposalWithDiagramFail: KbHealProposalDto = {
      id: 'prop-diag-fail',
      repository_id: 'vox-main',
      doc_path: 'docs/src/openwiki/architecture.md',
      tier: 2,
      status: 'pending',
      summary: 'Broken diagram check.',
      unified_diff: '--- a/doc\n+++ b/doc',
      original_hash: '123',
      patched_markdown: 'content',
      evidence_citations: [],
      gate_report_json: {
        rewrite_guard_passed: true,
        doc_lint_passed: true,
        diagram_check_passed: false,
        doctest_passed: true,
      },
    };

    render(
      <OpenWikiDiffPane
        proposal={proposalWithDiagramFail}
        editingMarkdown={null}
        busyAction={null}
        onChangeMarkdown={vi.fn()}
        onAction={vi.fn()}
      />,
    );

    expect(screen.getByText('VoxDiagram: FAIL')).toBeDefined();
    expect(screen.getByText('RewriteGuard: PASS')).toBeDefined();
    expect(screen.getByText('DocLint: PASS')).toBeDefined();
    expect(screen.getByText('Doctest: PASS')).toBeDefined();
  });

  it('routes page tile clicks via pg.doc_path, triggers wiki_heal_scan from Scan & Propose Heals, renders side-by-side diff columns, and invokes wiki_heal_apply, wiki_heal_demote (with superseded_by), and wiki_heal_reject', async () => {
    const onSelectDocPath = vi.fn();
    render(<OpenWikiHealStudio onSelectDocPath={onSelectDocPath} />);

    await waitFor(() => {
      expect(screen.getByTestId('openwiki-heal-studio')).toBeDefined();
      expect(screen.getByText('interfaces-and-apis.md')).toBeDefined();
    });

    // 1. Route tile click via pg.doc_path
    fireEvent.click(screen.getByText('interfaces-and-apis.md'));
    expect(onSelectDocPath).toHaveBeenCalledWith('docs/src/openwiki/interfaces-and-apis.md');

    // 2. Scan & Propose Heals calls wiki_heal_scan
    fireEvent.click(screen.getByTestId('openwiki-scan-propose-btn'));
    await waitFor(() => {
      expect(mockInvokeMcpTool).toHaveBeenCalledWith('vox_repo_catalog_refresh', {
        action: 'wiki_heal_scan',
      });
    });

    // 3. Side-by-side unified diff columns rendered; Apply Patch is disabled while pending
    expect(screen.getByText('Original / Removed')).toBeDefined();
    expect(screen.getByText('Proposed / Grounded Patch')).toBeDefined();
    expect(
      (screen.getByTestId('openwiki-apply-proposal-heal-p1') as HTMLButtonElement).disabled,
    ).toBe(true);

    // 4. Approve first (pending -> approved), then Apply Patch becomes enabled and calls wiki_heal_apply
    fireEvent.click(screen.getByTestId('openwiki-approve-proposal-heal-p1'));
    await waitFor(() => {
      expect(mockInvokeMcpTool).toHaveBeenCalledWith('vox_repo_catalog_refresh', {
        action: 'wiki_heal_approve',
        proposal_id: 'heal-p1',
      });
      expect(
        (screen.getByTestId('openwiki-apply-proposal-heal-p1') as HTMLButtonElement).disabled,
      ).toBe(false);
    });

    fireEvent.click(screen.getByTestId('openwiki-apply-proposal-heal-p1'));
    await waitFor(() => {
      expect(mockInvokeMcpTool).toHaveBeenCalledWith('vox_repo_catalog_refresh', {
        action: 'wiki_heal_apply',
        proposal_id: 'heal-p1',
      });
    });

    // 5. Demote to Legacy calls wiki_heal_demote with optional superseded_by
    const supersededInput = screen.getByPlaceholderText('superseded_by (optional)');
    fireEvent.change(supersededInput, { target: { value: 'docs/src/adr/045.md' } });
    fireEvent.click(screen.getByTestId('openwiki-demote-proposal-heal-p1'));
    await waitFor(() => {
      expect(mockInvokeMcpTool).toHaveBeenCalledWith('vox_repo_catalog_refresh', {
        action: 'wiki_heal_demote',
        proposal_id: 'heal-p1',
        superseded_by: 'docs/src/adr/045.md',
      });
    });

    // 6. Reject calls wiki_heal_reject
    fireEvent.click(screen.getByTestId('openwiki-reject-proposal-heal-p1'));
    await waitFor(() => {
      expect(mockInvokeMcpTool).toHaveBeenCalledWith('vox_repo_catalog_refresh', {
        action: 'wiki_heal_reject',
        proposal_id: 'heal-p1',
      });
    });
  });

  it('approves pending SectionRewriteTarget proposals via wiki_heal_approve and surfaces non-empty wiki_heal_scan errors[]', async () => {
    const baseImpl = mockInvokeMcpTool.getMockImplementation()!;
    mockInvokeMcpTool.mockImplementation((tool: string, args?: Record<string, unknown>) => {
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_heal_scan') {
        return Promise.resolve({
          is_error: false,
          result: {
            success: true,
            data: {
              action: 'wiki_heal_scan',
              scanned: true,
              proposals_staged: 1,
              errors: ['docs/src/guide.md:L14: evidence load failed: span L1-L999 out of range'],
            },
          },
        });
      }
      return baseImpl(tool, args);
    });

    const { unmount } = render(<OpenWikiHealStudio />);

    await waitFor(() => {
      expect(screen.getByTestId('openwiki-approve-proposal-heal-p1')).toBeDefined();
    });

    // (a) Pending proposal renders Approve button and dispatches wiki_heal_approve
    const approveBtn = screen.getByTestId('openwiki-approve-proposal-heal-p1');
    expect(approveBtn.textContent).toBe('Approve');
    expect((approveBtn as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(approveBtn);
    await waitFor(() => {
      expect(mockInvokeMcpTool).toHaveBeenCalledWith('vox_repo_catalog_refresh', {
        action: 'wiki_heal_approve',
        proposal_id: 'heal-p1',
      });
    });

    // (b) Non-empty wiki_heal_scan errors[] are surfaced alongside staged count
    fireEvent.click(screen.getByTestId('openwiki-scan-propose-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('openwiki-error-banner').textContent).toContain(
        'evidence load failed: span L1-L999 out of range',
      );
      expect(screen.getByTestId('openwiki-outcome-banner').textContent).toContain('1 staged');
    });

    // (c) Side-by-side diff columns render cleanly with zero '- Grounded heal note:' footer lines
    const diffInspector = screen.getByTestId('openwiki-diff-inspector');
    expect(diffInspector.textContent).toContain('old endpoint');
    expect(diffInspector.textContent).toContain('new grounded endpoint');
    expect(diffInspector.textContent).not.toContain('- Grounded heal note:');
    unmount();

    // Approved proposal renders disabled 'Approved' button
    const approvedProposal: KbHealProposalDto = {
      id: 'heal-p1',
      repository_id: 'vox-main',
      doc_path: 'docs/src/openwiki/interfaces-and-apis.md',
      tier: 2,
      status: 'approved',
      summary: 'Refresh endpoint signature citation in Layer 2.',
      unified_diff:
        '--- a/docs/src/openwiki/interfaces-and-apis.md\n+++ b/docs/src/openwiki/interfaces-and-apis.md\n@@ -1 +1 @@\n-old endpoint\n+new grounded endpoint',
      original_hash: 'abc123',
      patched_markdown: '# Interfaces\nnew grounded endpoint',
      evidence_citations: ['[crates/vox-cli/src/lib.rs:L10-L24]'],
      gate_report_json: {
        rewrite_guard_passed: true,
        doc_lint_passed: true,
        diagram_check_passed: true,
        doctest_passed: true,
      },
    };
    render(
      <OpenWikiDiffPane
        proposal={approvedProposal}
        editingMarkdown={null}
        busyAction={null}
        onChangeMarkdown={vi.fn()}
        onAction={vi.fn()}
      />,
    );
    const approvedBtn = screen.getByTestId('openwiki-approve-proposal-heal-p1') as HTMLButtonElement;
    expect(approvedBtn.textContent).toBe('Approved');
    expect(approvedBtn.disabled).toBe(true);
    const applyBtn = screen.getByTestId('openwiki-apply-proposal-heal-p1') as HTMLButtonElement;
    expect(applyBtn.disabled).toBe(false);
  });

  it('disables Approve for non-pending statuses, disables Apply Patch for non-approved statuses, clears lastOutcomeMsg on error, and merges loadStudio list errors with scan errors', async () => {
    const appliedProposal: KbHealProposalDto = {
      id: 'heal-applied',
      repository_id: 'vox-main',
      doc_path: 'docs/src/openwiki/interfaces-and-apis.md',
      tier: 2,
      status: 'applied',
      summary: 'Already applied proposal.',
      unified_diff: '--- a/doc\n+++ b/doc',
      original_hash: 'abc123',
      patched_markdown: '# Interfaces',
      evidence_citations: [],
    };
    const { unmount } = render(
      <OpenWikiDiffPane
        proposal={appliedProposal}
        editingMarkdown={null}
        busyAction={null}
        onChangeMarkdown={vi.fn()}
        onAction={vi.fn()}
      />,
    );
    expect(
      (screen.getByTestId('openwiki-approve-proposal-heal-applied') as HTMLButtonElement).disabled,
    ).toBe(true);
    expect(
      (screen.getByTestId('openwiki-apply-proposal-heal-applied') as HTMLButtonElement).disabled,
    ).toBe(true);
    unmount();

    const baseImpl = mockInvokeMcpTool.getMockImplementation()!;
    let failList = false;
    let failTier1 = false;
    mockInvokeMcpTool.mockImplementation((tool: string, args?: Record<string, unknown>) => {
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_heal_list' && failList) {
        return Promise.resolve({
          is_error: true,
          result: { success: false, error: 'db locked during wiki_heal_list' },
        });
      }
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_heal_scan') {
        failList = true;
        return Promise.resolve({
          is_error: false,
          result: {
            success: true,
            data: {
              action: 'wiki_heal_scan',
              proposals_staged: 1,
              errors: ['scan warning: stale span'],
            },
          },
        });
      }
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_heal_tier1' && failTier1) {
        return Promise.resolve({
          is_error: true,
          result: { success: false, error: 'tier1 failed hard' },
        });
      }
      return baseImpl(tool, args);
    });

    render(<OpenWikiHealStudio />);
    await waitFor(() => {
      expect(screen.getByTestId('openwiki-scan-propose-btn')).toBeDefined();
    });

    // Scan succeeds with scanErrors AND triggers reload where wiki_heal_list errors: BOTH errors must appear
    fireEvent.click(screen.getByTestId('openwiki-scan-propose-btn'));
    await waitFor(() => {
      const banner = screen.getByTestId('openwiki-error-banner').textContent ?? '';
      expect(banner).toContain('db locked during wiki_heal_list');
      expect(banner).toContain('scan warning: stale span');
      expect(screen.queryByTestId('openwiki-outcome-banner')).toBeNull();
    });

    // Subsequent action error must clear stale lastOutcomeMsg
    failTier1 = true;
    fireEvent.click(screen.getByTestId('openwiki-heal-tier1-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('openwiki-error-banner').textContent).toContain('tier1 failed hard');
      expect(screen.queryByTestId('openwiki-outcome-banner')).toBeNull();
    });
  });

  it('verifies static IPC boundary check over crates/vox-gui/src/ and crates/vox-gui/ui/src/ confirms 0 direct VoxDb::open, turso::, or rusqlite opens', () => {
    function scanDir(dir: string, banned: RegExp[]): string[] {
      const violations: string[] = [];
      const entries = readdirSync(dir);
      for (const entry of entries) {
        const fullPath = join(dir, entry);
        const st = statSync(fullPath);
        if (st.isDirectory()) {
          if (entry !== 'node_modules' && entry !== 'target' && entry !== 'dist') {
            violations.push(...scanDir(fullPath, banned));
          }
        } else if (
          st.isFile() &&
          !entry.endsWith('.test.tsx') &&
          !entry.endsWith('.test.ts') &&
          (entry.endsWith('.rs') || entry.endsWith('.ts') || entry.endsWith('.tsx'))
        ) {
          const content = readFileSync(fullPath, 'utf8');
          for (const pattern of banned) {
            if (pattern.test(content)) {
              violations.push(`${fullPath} matches banned pattern ${pattern}`);
            }
          }
        }
      }
      return violations;
    }

    const bannedPatterns = [/VoxDb::open/, /turso::/, /rusqlite::Connection::open/];
    const repoRoot = join(import.meta.dirname, '../../../../../../..');
    const guiSrc = join(repoRoot, 'crates/vox-gui/src');
    const guiUiSrc = join(repoRoot, 'crates/vox-gui/ui/src');

    const violations = [
      ...scanDir(guiSrc, bannedPatterns),
      ...scanDir(guiUiSrc, bannedPatterns),
    ];

    expect(violations).toEqual([]);
  });

  it('renders flywheel telemetry strip and Scaffold badge for scaffold proposals', async () => {
    mockInvokeMcpTool.mockImplementation((tool: string, args?: Record<string, unknown>) => {
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_status') {
        return Promise.resolve({
          is_error: false,
          result: {
            success: true,
            data: {
              initialized: true,
              page_count: 6,
              total_pages: 6,
              auto_region_count: 6,
              stale_pages: [],
              pages: [],
              reader_enrolled_anchors_pct: 84.5,
              reader_auto_regions_pct: 62.0,
              nli_decisive_rate_pct: 71.2,
              blast_radius_tier0_count: 4,
              scaffold_candidate_count: 2,
              open_draft_pr_count: 1,
            },
          },
        });
      }
      if (tool === 'vox_repo_catalog_refresh' && args?.action === 'wiki_heal_list') {
        return Promise.resolve({
          is_error: false,
          result: {
            success: true,
            data: {
              proposals: [
                {
                  id: 'scaffold-new-crate',
                  repository_id: 'vox-main',
                  doc_path: 'docs/src/reference/new-crate.md',
                  tier: 2,
                  status: 'pending',
                  proposal_kind: 'scaffold',
                  summary: 'Draft initial reference page for vox-new-crate.',
                  unified_diff: '--- /dev/null\n+++ b/docs/src/reference/new-crate.md\n+# New Crate',
                  original_hash: '',
                  patched_markdown: '# New Crate',
                  evidence_citations: [],
                  gate_report_json: {},
                },
              ],
            },
          },
        });
      }
      return Promise.resolve({ is_error: false, result: { success: true, data: {} } });
    });

    render(<OpenWikiHealStudio />);

    await waitFor(() => {
      expect(screen.getByTestId('openwiki-flywheel-telemetry')).toBeDefined();
    });

    const telemetryText = screen.getByTestId('openwiki-flywheel-telemetry').textContent ?? '';
    expect(telemetryText).toContain('Anchor Enrollment: 84.5%');
    expect(telemetryText).toContain('Living Region Coverage: 62%');
    expect(telemetryText).toContain('NLI Decisive Rate: 71.2%');
    expect(telemetryText).toContain('Tier-0 Queue: 4');
    expect(telemetryText).toContain('Scaffold Proposals: 2');
    expect(telemetryText).toContain('Open Draft PRs: 1');

    const proposalRow = screen.getByTestId('openwiki-proposal-row-scaffold-new-crate');
    expect(proposalRow.textContent).toContain('Scaffold');
  });
});
