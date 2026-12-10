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
  beforeEach(() => {
    mockInvokeMcpTool.mockReset();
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
                  status: 'pending',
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

    // 3. Side-by-side unified diff columns rendered
    expect(screen.getByText('Original / Removed')).toBeDefined();
    expect(screen.getByText('Proposed / Grounded Patch')).toBeDefined();

    // 4. Apply patch calls wiki_heal_apply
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
});
