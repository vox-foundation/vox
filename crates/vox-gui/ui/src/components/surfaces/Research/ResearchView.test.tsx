import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, cleanup, waitFor, fireEvent, act } from '@testing-library/react';
import React from 'react';

const SESSIONS = [
  { id: 1, status: 'completed', query_text: 'What is Vox?', started_at_ms: 0, finished_at_ms: 1 },
];

const DETAIL_NO_CLAIMS = {
  session: SESSIONS[0],
  report_markdown: 'The sky is blue.',
  artifact_json: null,
};

const DETAIL_WITH_CLAIMS = {
  session: SESSIONS[0],
  report_markdown: 'The sky is blue.',
  artifact_json: null,
  confidence_tier: 'DeepResearch',
  source_count: 3,
  citation_precision: 1.0,
  claims: [
    {
      claim_id: 'c1',
      text: 'The sky is blue.',
      verdict: 'Supported',
      confidence: 0.9,
      resample_stability: 0.8,
      citation_urls: ['https://example.com/a'],
      corroboration_count: 1,
    },
  ],
};

let detailResponse: unknown = DETAIL_NO_CLAIMS;

const DEFAULT_ENGINE_STATUS = {
  active_lane: 'fast',
  fast_timeout_ms: 2500,
  deep_timeout_ms: 15000,
  providers: [
    { id: 'wikipedia', name: 'Wikipedia', is_keyless: true, is_enabled: true, has_key: false },
    { id: 'openalex', name: 'OpenAlex', is_keyless: true, is_enabled: true, has_key: false },
    { id: 'arxiv', name: 'arXiv', is_keyless: true, is_enabled: true, has_key: false },
    { id: 'searxng', name: 'SearXNG', is_keyless: true, is_enabled: true, has_key: false },
    { id: 'tavily', name: 'Tavily', is_keyless: false, is_enabled: true, has_key: true, quota_usage: { units_spent: 160, units_limit: 1000, last_synced_at: '2026-09-18' } },
  ],
  free_key_offers: [
    {
      provider_id: 'tavily',
      name: 'Tavily Search',
      signup_url: 'https://app.tavily.com/sign-up',
      free_tier_description: '1,000 queries/month free web search for AI agents and LLMs.',
      quota_summary: '1,000 searches/mo',
      requires_credit_card: false,
      secret_id: 'tavily_api_key',
    }
  ],
};

const defaultInvokeHandler = (cmd: string) => {
  if (cmd === 'list_research_sessions') return Promise.resolve(SESSIONS);
  if (cmd === 'get_research_session_detail') return Promise.resolve(detailResponse);
  if (cmd === 'get_research_engine_status') return Promise.resolve(DEFAULT_ENGINE_STATUS);
  if (cmd === 'start_research_async') return Promise.resolve({ session_id: 2, task_id: 't2', status: 'running' });
  if (cmd === 'save_research_session_to_kb') return Promise.resolve(3);
  return Promise.resolve(null);
};

const invokeMock = vi.fn(defaultInvokeHandler);
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => invokeMock(cmd, args),
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn().mockResolvedValue(() => {}),
}));

import { LanguageProvider } from '../../../hooks/useLanguage';
import { ResearchView } from './ResearchView';
import { MultiWaveProgressTimeline } from './MultiWaveProgressTimeline';

describe('ResearchView', () => {
  beforeEach(() => {
    cleanup();
    invokeMock.mockReset();
    invokeMock.mockImplementation(defaultInvokeHandler);
    detailResponse = DETAIL_NO_CLAIMS;
  });

  it('renders the Research heading', () => {
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    expect(screen.getByText('Research')).toBeTruthy();
  });

  it('every button carries an explicit type="button"', async () => {
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    for (const b of screen.getAllByRole('button')) {
      expect(b.getAttribute('type')).toBe('button');
    }
  });

  it('the research query input is labeled', () => {
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    expect(screen.getByLabelText('Research question')).toBeTruthy();
  });

  it('exposes the session history as role=list', async () => {
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getAllByRole('list').length).toBeGreaterThan(0));
    expect(screen.getAllByRole('listitem').length).toBe(SESSIONS.length);
  });

  it('renders the raw report only when the detail has no claim/citation data (current backend shape)', async () => {
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();
    await waitFor(() => expect(screen.getByText('The sky is blue.')).toBeTruthy());
    expect(screen.queryByText(/High confidence/i)).toBeNull();
    expect(screen.queryByText(/claims verified/i)).toBeNull();
  });

  it('renders the headline banner and claim accordion when the detail carries claim/citation data', async () => {
    detailResponse = DETAIL_WITH_CLAIMS;
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();
    await waitFor(() => expect(screen.getByText(/Preliminary — Awaiting evidence corroboration/i)).toBeTruthy());
    expect(screen.getByText(/1 claim verified · 0 contested · 3 sources/i)).toBeTruthy();
    // The fixture's single citation has corroboration_count: 1 (< 2, so it
    // reads as uncorroborated) — the banner's "N corroborating sources"
    // figure reflects that (0), so it correctly shows Preliminary instead of false High confidence.
    expect(screen.getByText('The sky is blue.')).toBeTruthy();
  });

  it('counts only citations backed by real corroboration data in the headline banner and requires 2+ for high confidence', async () => {
    detailResponse = {
      ...DETAIL_WITH_CLAIMS,
      claims: [
        {
          claim_id: 'c1',
          text: 'A well-corroborated claim.',
          verdict: 'Supported',
          confidence: 0.9,
          resample_stability: 1.0,
          citation_urls: ['https://example.com/a', 'https://example.com/b'],
          corroboration_count: 3,
        },
      ],
    };
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();
    await waitFor(() => expect(screen.getByText(/High confidence/i)).toBeTruthy());
    expect(screen.getByText(/High confidence — 2 corroborating sources, no contested claims/i)).toBeTruthy();
  });

  it('renders refuted warning banner when claims are contradicted', async () => {
    detailResponse = {
      ...DETAIL_WITH_CLAIMS,
      claims: [
        {
          claim_id: 'c1',
          text: 'A refuted claim.',
          verdict: 'Refuted',
          confidence: 0.9,
          resample_stability: 1.0,
          citation_urls: ['https://example.com/a', 'https://example.com/b'],
          corroboration_count: 3,
        },
      ],
    };
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();
    await waitFor(() => expect(screen.getByText(/Refuted by Evidence/i)).toBeTruthy());
    expect(screen.getByText(/Refuted by Evidence — 1 of 1 claims contradicted by sources/i)).toBeTruthy();
  });

  it('clicking a citation button in the report highlights the matching claim row', async () => {
    detailResponse = {
      ...DETAIL_WITH_CLAIMS,
      report_markdown: 'The sky is blue [1].',
      claims: [
        {
          claim_id: 'c1',
          text: 'The sky is blue.',
          verdict: 'Supported',
          confidence: 0.9,
          resample_stability: 1.0,
          citation_urls: ['https://example.com/a', 'https://example.com/b'],
          corroboration_count: 3,
        },
      ],
    };
    const { container } = render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();

    const citeButton = await screen.findByRole('button', { name: 'Citation 1' });
    expect(citeButton).toBeTruthy();
    citeButton.click();

    await waitFor(() => {
      const claimEl = container.querySelector('#claim-c1');
      expect(claimEl).toBeTruthy();
      expect(claimEl?.className).toContain('ring-2 ring-brass');
    });
  });

  it('renders epistemic DAG canvas and opens Sandbox REPL modal from detail view', async () => {
    detailResponse = DETAIL_WITH_CLAIMS;
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();

    await waitFor(() => {
      expect(screen.getByRole('region', { name: /epistemic research dag/i })).toBeTruthy();
    });

    const replButton = screen.getByRole('button', { name: /sandbox repl/i });
    expect(replButton).toBeTruthy();
    replButton.click();

    await waitFor(() => {
      expect(screen.getByText('Sandbox REPL Probe')).toBeTruthy();
      expect(screen.getByRole('button', { name: /run compiler probe/i })).toBeTruthy();
    });
  }, 20_000);

  it('toggles Diagnostic Prober when clicking toggle-diagnostics-btn', async () => {
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);

    expect(screen.queryByTestId('live-source-prober')).toBeNull();

    const toggleBtn = screen.getByTestId('toggle-diagnostics-btn');
    expect(toggleBtn.getAttribute('type')).toBe('button');
    toggleBtn.click();

    await waitFor(() => {
      expect(screen.getByTestId('live-source-prober')).toBeTruthy();
    });

    toggleBtn.click();
    await waitFor(() => {
      expect(screen.queryByTestId('live-source-prober')).toBeNull();
    });
  });

  it('toggles Judge Inspector when clicking toggle-judge-btn in session detail', async () => {
    detailResponse = DETAIL_WITH_CLAIMS;
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();

    await waitFor(() => {
      expect(screen.getByTestId('toggle-judge-btn')).toBeTruthy();
    });

    expect(screen.queryByTestId('judge-inspector')).toBeNull();

    const judgeBtn = screen.getByTestId('toggle-judge-btn');
    expect(judgeBtn.getAttribute('type')).toBe('button');
    judgeBtn.click();

    await waitFor(() => {
      expect(screen.getByTestId('judge-inspector')).toBeTruthy();
      expect(screen.getByTestId('metric-confidence-tier').textContent).toBe('DeepResearch');
      expect(screen.getByTestId('metric-source-count').textContent).toBe('3');
      expect(screen.getByTestId('count-supported').textContent).toBe('1');
    });

    judgeBtn.click();
    await waitFor(() => {
      expect(screen.queryByTestId('judge-inspector')).toBeNull();
    });
  });

  it('opens misguidance modal when Flag Citation button is clicked and submits flag', async () => {
    detailResponse = DETAIL_WITH_CLAIMS;
    render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
    await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
    screen.getByText('What is Vox?').closest('button')!.click();

    const flagBtn = await screen.findByTestId('flag-citation-misleading');
    expect(flagBtn.getAttribute('type')).toBe('button');
    fireEvent.click(flagBtn);

    expect(await screen.findByText(/Flag Misleading Research/i)).toBeTruthy();
    const selector = screen.getByTestId('defect-class-selector');
    expect(selector).toBeTruthy();
    expect(selector).toHaveTextContent('Inelegant Code');
    fireEvent.click(selector);
    expect(screen.getByRole('option', { name: 'Inelegant Code' })).toBeTruthy();
    expect(screen.getByRole('option', { name: 'Fails to Run' })).toBeTruthy();
    expect(screen.getByRole('option', { name: 'User Corrected' })).toBeTruthy();
    fireEvent.click(screen.getByRole('option', { name: 'Inelegant Code' }));

    const submitBtn = screen.getByRole('button', { name: /Submit Flag/i });
    expect(submitBtn.getAttribute('type')).toBe('button');
    fireEvent.click(submitBtn);

    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'flag_research_misleading',
        expect.objectContaining({
          params: expect.objectContaining({
            session_id: 1,
            defect_class: 'inelegant_code',
            culprit_url: 'https://example.com/a',
          }),
        })
      );
    });
  });

  describe('ResearchView Lane Switch & Honesty Guard', () => {
    it('renders Fast Lane by default and switches to Deep Lane on click', () => {
      render(<ResearchView />);
      const fastBtn = screen.getByTestId('lane-switch-fast');
      const deepBtn = screen.getByTestId('lane-switch-deep');
      expect(fastBtn).toHaveAttribute('aria-selected', 'true');

      fireEvent.click(deepBtn);
      expect(deepBtn).toHaveAttribute('aria-selected', 'true');
      expect(fastBtn).toHaveAttribute('aria-selected', 'false');
    });

    it('renders empty-results-notice when research has low evidence', () => {
      render(<ResearchView initialLowEvidence={true} />);
      expect(screen.getByTestId('empty-results-notice')).toBeInTheDocument();
    });

    it('clicking rerun-deep-lane-btn switches active lane to deep and starts research', async () => {
      invokeMock.mockImplementation((cmd: string) => {
        if (cmd === 'list_research_sessions') return Promise.resolve(SESSIONS);
        if (cmd === 'get_research_session_detail') return Promise.resolve(DETAIL_NO_CLAIMS);
        if (cmd === 'start_research_async') return Promise.resolve({ session_id: 2, task_id: 't2', status: 'running' });
        return Promise.resolve(null);
      });

      render(<ResearchView initialLowEvidence={true} />);
      const input = screen.getByLabelText('Research question');
      fireEvent.change(input, { target: { value: 'quantum supremacy' } });

      const rerunBtn = screen.getByTestId('rerun-deep-lane-btn');
      fireEvent.click(rerunBtn);

      await waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith(
          'start_research_async',
          expect.objectContaining({
            query: 'quantum supremacy',
            lane: 'deep',
          })
        );
        expect(screen.getByTestId('lane-switch-deep')).toHaveAttribute('aria-selected', 'true');
        expect(screen.queryByTestId('empty-results-notice')).toBeNull();
      });
    });

    it('renders active provider quota badges and keyless indicators', async () => {
      render(<ResearchView />);
      await waitFor(() => {
        expect(screen.getByTestId('provider-badge-strip')).toBeInTheDocument();
      });
      expect(screen.getByText(/Wikipedia/i)).toBeInTheDocument();
      expect(screen.getByText(/OpenAlex/i)).toBeInTheDocument();
      expect(screen.getByText(/arXiv/i)).toBeInTheDocument();
      expect(screen.getByText(/Tavily/i)).toBeInTheDocument();
      expect(screen.getByText(/840\/1000/i)).toBeInTheDocument();
    });

    it('renders free tier offer action pill when provider is not keyed and offer matches', async () => {
      invokeMock.mockImplementation((cmd: string) => {
        if (cmd === 'list_research_sessions') return Promise.resolve(SESSIONS);
        if (cmd === 'get_research_session_detail') return Promise.resolve(DETAIL_NO_CLAIMS);
        if (cmd === 'get_research_engine_status') {
          return Promise.resolve({
            active_lane: 'fast',
            fast_timeout_ms: 2500,
            deep_timeout_ms: 15000,
            providers: [
              { id: 'tavily', name: 'Tavily', is_keyless: false, is_enabled: false, has_key: false },
            ],
            free_key_offers: [
              {
                provider_id: 'tavily',
                name: 'Tavily Search',
                signup_url: 'https://app.tavily.com/sign-up',
                free_tier_description: '1,000 queries/month free web search for AI agents and LLMs.',
                quota_summary: '1,000 searches/mo',
                requires_credit_card: false,
                secret_id: 'tavily_api_key',
              },
            ],
          });
        }
        return Promise.resolve(null);
      });

      render(<ResearchView />);
      await waitFor(() => {
        expect(screen.getByText(/\+ Tavily \(1,000 searches\/mo available\)/i)).toBeInTheDocument();
      });
    });

    it('clears low-evidence notice when switching to a healthy session', async () => {
      detailResponse = DETAIL_WITH_CLAIMS;
      render(<ResearchView initialLowEvidence={true} />);
      expect(screen.getByTestId('empty-results-notice')).toBeInTheDocument();

      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
      screen.getByText('What is Vox?').closest('button')!.click();

      await waitFor(() => {
        expect(screen.queryByTestId('empty-results-notice')).toBeNull();
      });
    });

    it('opens ResearchEngineDrawer when configure-engines-btn is clicked', async () => {
      render(<ResearchView />);
      await waitFor(() => {
        expect(screen.getByTestId('configure-engines-btn')).toBeInTheDocument();
      });

      expect(screen.queryByTestId('research-engine-drawer')).toBeNull();
      fireEvent.click(screen.getByTestId('configure-engines-btn'));

      await waitFor(() => {
        expect(screen.getByTestId('research-engine-drawer')).toBeInTheDocument();
        expect(screen.getByText(/Zero-Key Guarantee/i)).toBeInTheDocument();
      });
    });
  });

  describe('Phase 1 Observability & UX Enhancements', () => {
    it('renders degraded-setup-banner when Tavily has no key and SearXNG is disabled (P1.2)', async () => {
      invokeMock.mockImplementation((cmd: string) => {
        if (cmd === 'get_research_engine_status') {
          return Promise.resolve({
            active_lane: 'fast',
            fast_timeout_ms: 2500,
            deep_timeout_ms: 15000,
            providers: [
              { id: 'wikipedia', name: 'Wikipedia', is_keyless: true, is_enabled: true, has_key: false },
              { id: 'searxng', name: 'SearXNG', is_keyless: true, is_enabled: false, has_key: false },
              { id: 'tavily', name: 'Tavily', is_keyless: false, is_enabled: true, has_key: false },
            ],
            free_key_offers: [],
          });
        }
        if (cmd === 'list_research_sessions') return Promise.resolve([]);
        return Promise.resolve(null);
      });

      render(<ResearchView />);
      await waitFor(() => {
        expect(screen.getByTestId('degraded-setup-banner')).toBeInTheDocument();
        expect(screen.getByText(/Research quality degraded/i)).toBeInTheDocument();
      });
    });

    it('pre-fills query input when clicking re-run button on a past session (P1.8)', async () => {
      render(<ResearchView />);
      await waitFor(() => expect(screen.getByTestId('rerun-session-1')).toBeInTheDocument());

      const input = screen.getByLabelText('Research question') as HTMLInputElement;
      expect(input.value).toBe('');

      fireEvent.click(screen.getByTestId('rerun-session-1'));
      expect(input.value).toBe('What is Vox?');
    });

    it('renders metadata statistics (subqueries, waves, stability) in detail header (P1.3)', async () => {
      detailResponse = {
        session: SESSIONS[0],
        report_markdown: 'Full findings on Vox architecture.',
        artifact_json: JSON.stringify({
          result: {
            research_metadata: {
              wave_count: 3,
              subquery_count: 6,
              wave_stability: 0.85,
            },
          },
        }),
      };

      render(<ResearchView />);
      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeInTheDocument());
      fireEvent.click(screen.getByText('What is Vox?'));

      await waitFor(() => {
        const stats = screen.getByTestId('session-metadata-stats');
        expect(stats).toBeInTheDocument();
        expect(stats).toHaveTextContent(/6 subqueries · 3 waves · stability 85%/i);
      });
    });

    it('renders planner-degraded-chip when planner_degraded is true in artifact_json (P1.6)', async () => {
      detailResponse = {
        session: SESSIONS[0],
        report_markdown: 'Report content',
        artifact_json: JSON.stringify({
          result: {
            research_metadata: {
              planner_degraded: true,
            },
          },
        }),
      };

      render(<ResearchView />);
      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeInTheDocument());
      fireEvent.click(screen.getByText('What is Vox?'));

      await waitFor(() => {
        expect(screen.getByTestId('planner-degraded-chip')).toBeInTheDocument();
        expect(screen.getByText(/Planner degraded/i)).toBeInTheDocument();
      });
    });

    it('renders dropped-source-count in Citations & Sources header (P1.4)', async () => {
      detailResponse = {
        session: SESSIONS[0],
        report_markdown: 'Report with citations',
        citations: [{ url: 'https://example.com/one' }],
        artifact_json: JSON.stringify({
          result: {
            research_metadata: {
              retrieval_diagnostics: {
                dropped_source_count: 4,
              },
            },
          },
        }),
      };

      render(<ResearchView />);
      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeInTheDocument());
      fireEvent.click(screen.getByText('What is Vox?'));

      await waitFor(() => {
        const droppedChip = screen.getByTestId('dropped-source-count');
        expect(droppedChip).toBeInTheDocument();
        expect(droppedChip).toHaveTextContent(/4 sources filtered by novelty/i);
      });
    });

    it('calls save_research_session_to_kb and toasts on clicking Save to KB (P2.4)', async () => {
      detailResponse = {
        session: SESSIONS[0],
        report_markdown: 'Report with citations',
        citations: [{ url: 'https://example.com/one' }],
      };

      const pushToast = vi.fn();
      render(<ResearchView pushToast={pushToast} />);
      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeInTheDocument());
      fireEvent.click(screen.getByText('What is Vox?'));

      await waitFor(() => expect(screen.getByTestId('save-to-kb-button')).toBeInTheDocument());
      fireEvent.click(screen.getByTestId('save-to-kb-button'));

      await waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith('save_research_session_to_kb', { sessionId: 1 });
        expect(pushToast).toHaveBeenCalledWith(expect.objectContaining({
          tone: 'ok',
          title: 'Filed for review',
          body: expect.stringMatching(/3 source\(s\) filed for review/),
          cause: 'backend-ok',
        }));
      });
    });

    it('forwards domainMode, scope, waves, and siteScope from power control bar (Phase 54)', async () => {
      render(<ResearchView />);
      fireEvent.click(screen.getByTestId('domain-mode-shopping'));
      fireEvent.click(screen.getByTestId('research-scope-web'));
      fireEvent.click(screen.getByTestId('research-waves-3'));
      fireEvent.change(screen.getByTestId('research-site-scope-input'), {
        target: { value: 'docs.rs, arxiv.org' },
      });

      const input = screen.getByLabelText('Research question');
      fireEvent.change(input, { target: { value: 'best rust http client' } });
      fireEvent.keyDown(input, { key: 'Enter' });

      await waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith(
          'start_research_async',
          expect.objectContaining({
            query: 'best rust http client',
            domainMode: 'shopping',
            scope: 'web',
            waves: 3,
            siteScope: 'docs.rs, arxiv.org',
          }),
        );
      });
    });

    it('renders ShoppingDecisionCard, CodeGenVerificationCard, and telemetry ribbon in detail view (Phase 54)', async () => {
      detailResponse = {
        session: SESSIONS[0],
        report_markdown: 'Comparison complete.',
        wave_count: 2,
        wave_stability: 0.91,
        quality_score: 5,
        synthesis_model: 'gemini-pro',
        shopping_decision: {
          query: 'best rust http client',
          recommended_option: 'Reqwest',
          confidence: 0.92,
          criteria: ['Ergonomics', 'Async'],
          options: [
            {
              name: 'Reqwest',
              overall_score: 0.92,
              pros: ['Ecosystem standard'],
              cons: ['Compile time'],
              criteria_scores: { Ergonomics: 0.95, Async: 0.9 },
              citation_urls: ['https://docs.rs/reqwest'],
            },
          ],
        },
        codegen_verification: {
          passed: true,
          compiler_exit_code: 0,
          snippet_count: 2,
          diagnostics: ['vox check: 0 errors, 0 warnings'],
          verified_symbols: ['vox_search::pipeline'],
        },
      };

      render(<ResearchView />);
      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeInTheDocument());
      fireEvent.click(screen.getByText('What is Vox?'));

      await waitFor(() => {
        expect(screen.getByTestId('research-telemetry-ribbon')).toBeInTheDocument();
        expect(screen.getByTestId('shopping-decision-card')).toBeInTheDocument();
        expect(screen.getByTestId('codegen-verification-card')).toBeInTheDocument();
        expect(screen.getByTestId('detail-multi-wave-timeline')).toBeInTheDocument();
        expect(screen.getByTestId('promote-to-scientia-btn')).toBeInTheDocument();
      });
    });
  });

  describe('Phase 449 STRM-04 Virtualization, Dynamic Waves, Scholarly Mode & SSE Resync', () => {
    afterEach(() => {
      vi.unstubAllGlobals();
    });

    it('supports scholarly domain mode and 1..=5 waves selector', async () => {
      render(<ResearchView />);
      for (const mode of ['general', 'shopping', 'codegen', 'scholarly']) {
        expect(screen.getByTestId(`domain-mode-${mode}`)).toBeInTheDocument();
      }
      for (const w of [1, 2, 3, 4, 5]) {
        expect(screen.getByTestId(`research-waves-${w}`)).toBeInTheDocument();
      }

      fireEvent.click(screen.getByTestId('domain-mode-scholarly'));
      fireEvent.click(screen.getByTestId('research-waves-5'));

      const input = screen.getByLabelText('Research question');
      fireEvent.change(input, { target: { value: 'transformer scaling laws arxiv' } });
      fireEvent.keyDown(input, { key: 'Enter' });

      await waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith(
          'start_research_async',
          expect.objectContaining({
            query: 'transformer scaling laws arxiv',
            domainMode: 'scholarly',
            waves: 5,
          }),
        );
      });
    });

    it('renders dynamic 1..=5 wave stages in MultiWaveProgressTimeline', () => {
      render(<MultiWaveProgressTimeline currentWave={4} totalWaves={5} stabilityScore={0.78} />);
      expect(screen.getByTestId('multi-wave-counter')).toHaveTextContent('Wave 4 of 5');
      expect(screen.getByTestId('wave-stage-1')).toHaveAttribute('data-status', 'completed');
      expect(screen.getByTestId('wave-stage-3')).toHaveAttribute('data-status', 'completed');
      expect(screen.getByTestId('wave-stage-4')).toHaveAttribute('data-status', 'running');
      expect(screen.getByTestId('wave-stage-5')).toHaveAttribute('data-status', 'pending');
    });

    it('virtualizes 5,000 claims so only the visible viewport slice mounts in DOM', async () => {
      const claims = Array.from({ length: 5000 }, (_, i) => ({
        claim_id: `c-${i}`,
        text: `Empirical claim number ${i} corroborated across primary sources.`,
        verdict: i % 10 === 0 ? 'Contradicted' : 'Supported',
        confidence: 0.91,
        resample_stability: 0.88,
        citation_urls: [`https://example.com/src-${i % 20}`],
        corroboration_count: 2,
      }));
      detailResponse = {
        session: SESSIONS[0],
        report_markdown: 'Large synthesis report.',
        artifact_json: null,
        source_count: 20,
        claims_total: 5000,
        claims,
      };

      render(<ResearchView />);
      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeInTheDocument());
      fireEvent.click(screen.getByText('What is Vox?'));

      await waitFor(() => {
        expect(screen.getByTestId('virtualized-claims-table')).toBeInTheDocument();
      });

      const renderedRows = screen.getAllByTestId('virtualized-claim-row');
      expect(renderedRows.length).toBeGreaterThan(0);
      expect(renderedRows.length).toBeLessThan(50);

      fireEvent.click(screen.getByTestId('claims-filter-contradicted'));
      expect(screen.getByText(/Showing 500 of 5000/i)).toBeInTheDocument();
    });

    it('virtualizes 5,000 frame chunk rows and streams next chunk on demand', async () => {
      const rows = Array.from({ length: 5000 }, (_, i) => [i, `metric_${i}`, i * 1.5]);
      detailResponse = {
        session: SESSIONS[0],
        report_markdown: 'Tabular telemetry summary.',
        artifact_json: null,
        frame_stream_id: 'stream-1',
        frame_chunk: {
          stream_id: 'stream-1',
          columns: ['id', 'metric', 'value'],
          rows,
          offset: 0,
          limit: 5000,
          has_more: true,
          total_rows: 5002,
        },
      };

      const fetchMock = vi.fn().mockResolvedValue({
        ok: true,
        json: async () => ({
          ok: true,
          data: {
            stream_id: 'stream-1',
            columns: ['id', 'metric', 'value'],
            rows: [
              [5000, 'metric_5000', 7500],
              [5001, 'metric_5001', 7501.5],
            ],
            offset: 5000,
            limit: 100,
            has_more: false,
            total_rows: 5002,
          },
        }),
      });
      vi.stubGlobal('fetch', fetchMock);

      render(<ResearchView />);
      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeInTheDocument());
      fireEvent.click(screen.getByText('What is Vox?'));

      await waitFor(() => {
        expect(screen.getByTestId('virtualized-frame-chunk-table')).toBeInTheDocument();
      });

      const renderedFrameRows = screen.getAllByTestId('virtualized-frame-row');
      expect(renderedFrameRows.length).toBeGreaterThan(0);
      expect(renderedFrameRows.length).toBeLessThan(50);

      fireEvent.click(screen.getByTestId('frame-chunk-load-more'));
      await waitFor(() => {
        expect(fetchMock).toHaveBeenCalledWith(
          '/api/v2/research/frame-chunks/stream-1?offset=5000&limit=5000',
        );
        expect(screen.getByText('5002 loaded / 5002 total')).toBeInTheDocument();
      });
    });

    it('subscribes to ?from_seq= SSE deltas, updates live wave, and recovers on resync_required', async () => {
      const instances: MockEventSource[] = [];
      class MockEventSource {
        url: string;
        onmessage: ((ev: MessageEvent) => void) | null = null;
        listeners = new Map<string, Array<(ev: MessageEvent) => void>>();
        closed = false;
        constructor(url: string) {
          this.url = url;
          instances.push(this);
        }
        addEventListener(type: string, fn: (ev: MessageEvent) => void) {
          const list = this.listeners.get(type) ?? [];
          list.push(fn);
          this.listeners.set(type, list);
        }
        emit(type: string, data: unknown) {
          const ev = { data: JSON.stringify(data) } as MessageEvent;
          if (type === 'message') this.onmessage?.(ev);
          for (const fn of this.listeners.get(type) ?? []) fn(ev);
        }
        close() {
          this.closed = true;
        }
      }
      vi.stubGlobal('EventSource', MockEventSource);

      invokeMock.mockImplementation((cmd: string) => {
        if (cmd === 'list_research_sessions') return Promise.resolve(SESSIONS);
        if (cmd === 'get_research_session_detail') return Promise.resolve(DETAIL_WITH_CLAIMS);
        if (cmd === 'start_research_async') return Promise.resolve({ session_id: 42, task_id: 't42', status: 'running' });
        return Promise.resolve(null);
      });

      render(<ResearchView />);
      fireEvent.click(screen.getByTestId('research-waves-5'));
      const input = screen.getByLabelText('Research question');
      fireEvent.change(input, { target: { value: 'live streaming test' } });
      fireEvent.keyDown(input, { key: 'Enter' });

      await waitFor(() => {
        expect(instances).toHaveLength(1);
        expect(instances[0]!.url).toBe('/api/v2/research/sessions/42/events?from_seq=0');
      });

      act(() => {
        instances[0]!.emit('message', {
          seq: 7,
          session_id: '42',
          event: { event_type: 'WaveStarted', wave: 3, max_waves: 5 },
        });
      });

      await waitFor(() => {
        expect(screen.getByTestId('multi-wave-counter')).toHaveTextContent('Wave 3 of 5');
      });

      act(() => {
        instances[0]!.emit('resync_required', {
          type: 'resync_required',
          session_id: '42',
          oldest_available_seq: 20,
          latest_seq: 25,
        });
      });

      await waitFor(() => {
        expect(screen.getByTestId('research-resync-banner')).toBeInTheDocument();
        expect(invokeMock).toHaveBeenCalledWith('get_research_session_detail', { sessionId: 42 });
      });
    });

    it('toggles inline Before / After Audit Inspector when clicking toggle-audit-inspector-btn (Phase 452 AUDT-03)', async () => {
      render(<ResearchView />);

      expect(screen.queryByTestId('before-after-audit-inspector')).toBeNull();
      const toggleBtn = screen.getByTestId('toggle-audit-inspector-btn');
      expect(toggleBtn).toHaveAttribute('type', 'button');
      expect(toggleBtn).toHaveAttribute('aria-expanded', 'false');

      fireEvent.click(toggleBtn);
      await waitFor(() => {
        expect(screen.getByTestId('before-after-audit-inspector')).toBeInTheDocument();
        expect(screen.getByTestId('audit-bug-closure-pill')).toHaveTextContent(
          '9/9 Live Bugs Closed',
        );
      });
      expect(toggleBtn).toHaveAttribute('aria-expanded', 'true');

      fireEvent.click(toggleBtn);
      await waitFor(() => {
        expect(screen.queryByTestId('before-after-audit-inspector')).toBeNull();
      });
    });

    it('configures lane/mode/scope/waves via 4 statistical archetypes, shows interactive Confidence Gate, and deduplicates wax seals (v8.4)', async () => {
      render(<ResearchView />);

      expect(screen.getByTestId('research-archetype-launchpad')).toBeInTheDocument();
      expect(screen.getAllByText('Citation Verified').length).toBe(1);

      const empiricalBtn = screen.getByTestId('archetype-empirical-arxiv');
      fireEvent.click(empiricalBtn);
      expect(screen.getByTestId('lane-switch-deep')).toHaveAttribute('aria-selected', 'true');
      expect(screen.getByTestId('domain-mode-scholarly')).toHaveAttribute('aria-pressed', 'true');
      expect(screen.getByTestId('research-scope-both')).toHaveAttribute('aria-pressed', 'true');
      expect(screen.getByTestId('research-waves-4')).toHaveAttribute('aria-pressed', 'true');
      expect((screen.getByLabelText('Research question') as HTMLInputElement).value).toContain(
        'Quantitative empirical evaluation',
      );

      fireEvent.click(screen.getByTestId('archetype-claim-check'));
      expect(screen.getByTestId('lane-switch-fast')).toHaveAttribute('aria-selected', 'true');
      expect(screen.getByTestId('domain-mode-general')).toHaveAttribute('aria-pressed', 'true');
      expect(screen.getByTestId('research-scope-web')).toHaveAttribute('aria-pressed', 'true');
      expect(screen.getByTestId('research-waves-2')).toHaveAttribute('aria-pressed', 'true');

      expect(screen.getByTestId('confidence-gate-status')).toHaveTextContent('Observed');
      expect(screen.getByLabelText('Minimum confidence gate')).toBeInTheDocument();
    });

    it('runs debounced KB prior-art preflight and launches gap synthesis via vox_search_query (v8.4)', async () => {
      invokeMock.mockImplementation((cmd: string) => {
        if (cmd === 'vox_search_query') {
          return Promise.resolve({
            hits: [
              {
                source: 'docs/src/architecture/unified-research-kb-publication-flywheel-ssot-2026.md',
                path: 'docs/src/architecture/unified-research-kb-publication-flywheel-ssot-2026.md',
                snippet: 'Closed-loop flywheel SSOT',
                score: 0.91,
              },
            ],
          });
        }
        return defaultInvokeHandler(cmd);
      });

      render(<ResearchView />);
      const input = screen.getByLabelText('Research question');
      fireEvent.change(input, { target: { value: 'federated flywheel' } });

      await waitFor(
        () => {
          expect(screen.getByTestId('run-kb-gap-synthesis-btn')).toBeInTheDocument();
        },
        { timeout: 2000 },
      );

      fireEvent.click(screen.getByTestId('run-kb-gap-synthesis-btn'));
      await waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith(
          'start_research_async',
          expect.objectContaining({
            lane: 'deep',
            scope: 'both',
          }),
        );
      });
    });

    it('collapses completed timeline, scopes direct KB indexing, and steers next refinement wave (v8.5)', async () => {
      detailResponse = DETAIL_WITH_CLAIMS;
      render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);

      await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
      expect(screen.queryByTestId('flywheel-journey-strip')).toBeNull();

      screen.getByText('What is Vox?').closest('button')!.click();
      await waitFor(() => {
        expect(screen.getByTestId('research-completed-summary-pill')).toBeInTheDocument();
      });

      expect(screen.getByTestId('research-process-control-strip')).toBeInTheDocument();
      expect(screen.getByTestId('research-storage-control-bar')).toBeInTheDocument();

      const scopeToggle = screen.getByTestId('research-storage-scope-toggle');
      expect(scopeToggle.textContent).toContain('Repo-Local KB');
      fireEvent.click(scopeToggle);
      expect(scopeToggle.textContent).toContain('Global Library');

      fireEvent.click(screen.getByTestId('direct-index-kb-btn'));
      await waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith(
          'ingest_text',
          expect.objectContaining({
            title: 'What is Vox?',
            content: 'The sky is blue.',
            sourceUrl: 'https://example.com/a',
            targetScope: 'global_library',
          }),
        );
      });

      const steerInput = screen.getByTestId('research-steer-input');
      fireEvent.change(steerInput, { target: { value: 'focus benchmarks' } });
      fireEvent.click(screen.getByTestId('research-steer-wave-btn'));

      await waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith(
          'start_research_async',
          expect.objectContaining({
            query: 'What is Vox? [Refine: focus benchmarks]',
            lane: 'deep',
            waves: 2,
          }),
        );
      });
    });

    it('cycles 1-click Domain Mode pill and filters past research sessions by keyword (v8.6)', async () => {
      render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);

      const modePill = screen.getByTestId('research-domain-mode-pill');
      expect(modePill.textContent).toContain('Mode: General');
      fireEvent.click(modePill);
      expect(modePill.textContent).toContain('Mode: CodeGen');
      fireEvent.click(modePill);
      expect(modePill.textContent).toContain('Mode: Scholarly');

      await waitFor(() => expect(screen.getByTestId('research-history-filter-input')).toBeInTheDocument());
      const filterInput = screen.getByTestId('research-history-filter-input');
      fireEvent.change(filterInput, { target: { value: 'nonexistent-topic' } });
      expect(screen.getByText(/No saved research sessions match/i)).toBeInTheDocument();

      fireEvent.change(filterInput, { target: { value: 'Vox' } });
      expect(screen.getByText('What is Vox?')).toBeInTheDocument();
    });

    it('seeds synthesized session drafts into non-modal Doc Dock via vox://open-doc (v8.7)', async () => {
      // Quotes and a backslash must survive into the YAML frontmatter title.
      const query = 'What is "Vox\\"?';
      detailResponse = { ...DETAIL_WITH_CLAIMS, session: { ...DETAIL_WITH_CLAIMS.session, query_text: query } };
      const docEvents: CustomEvent[] = [];
      const onOpenDoc = (e: Event) => docEvents.push(e as CustomEvent);
      window.addEventListener('vox://open-doc', onOpenDoc);
      try {
        render(<LanguageProvider><ResearchView pushToast={vi.fn()} /></LanguageProvider>);
        await waitFor(() => expect(screen.getByText('What is Vox?')).toBeTruthy());
        screen.getByText('What is Vox?').closest('button')!.click();
        await waitFor(() => expect(screen.getByTestId('open-synthesis-in-doc-dock-btn')).toBeInTheDocument());

        fireEvent.click(screen.getByTestId('open-synthesis-in-doc-dock-btn'));
        expect(docEvents.length).toBe(1);
        expect(docEvents[0]!.detail?.path).toBe('docs/src/architecture/what-is-vox-findings-2026.md');
        expect(docEvents[0]!.detail?.initialMode).toBe('split');
        expect(docEvents[0]!.detail?.initialContent).toContain('<!-- kb:summary -->');
        expect(docEvents[0]!.detail?.initialContent).toContain('The sky is blue.');
        expect(docEvents[0]!.detail?.initialContent).toContain(`title: ${JSON.stringify(query)}\n`);
      } finally {
        window.removeEventListener('vox://open-doc', onOpenDoc);
      }
    });
  });
});
