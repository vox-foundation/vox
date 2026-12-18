/**
 * Phases 641 + 646 — Authentic 16:10 (1440x900 @ DSF=2 -> 2880x1800) Live Vox Axis GUI capture,
 * driven by `docs-astro/src/data/tour-manifest.v1.json` `shots[]` (the one screenshot list), plus
 * the in-app Pass-1/Pass-2 CV Flywheel pair (`CAPTURE-01`, `CAPTURE-02`).
 *
 * Run (all shots, or `VOX_TOUR_ONLY=harness,hero` for a subset):
 *   env VOX_TOUR_CAPTURE=1 pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/frontpage-tour-capture.spec.ts --project=chromium
 */

import { test, expect, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { addRichMockInitScript } from '../lib/tauriMockRich';
import { auditDomQualityInPage, auditIconsInPage, auditOverflowInPage, type DomQualityReport } from './audits';
import {
  computeRgbaFrameCvMetrics,
  evaluateGuiSurfaceRubric,
  type VisionRubricScores,
} from '../../src/lib/cvFlywheel';

const RUN_TOUR = process.env.VOX_TOUR_CAPTURE === '1';

/** Screenshot SSOT (phase 646): viewport, dpr and the shot list come from the manifest. */
interface ManifestShot {
  id: string;
  view: string;
  state: string;
  themes: Array<'light' | 'dark' | 'travertine' | 'high-contrast'>;
}
const MANIFEST_PATH = resolve(
  dirname(fileURLToPath(import.meta.url)),
  '../../../../../docs-astro/src/data/tour-manifest.v1.json',
);
const MANIFEST = JSON.parse(readFileSync(MANIFEST_PATH, 'utf8')) as {
  capture: { viewport: { width: number; height: number }; dpr: number };
  shots: ManifestShot[];
};
const GUI_THEME = {
  light: 'arcane',
  dark: 'slate',
  travertine: 'travertine',
  'high-contrast': 'high-contrast',
} as const;
const OUT_DIR =
  process.env.VOX_TOUR_OUT_DIR ?? join(process.cwd(), 'tour-captures'); // NOT under test-results/: Playwright wipes that every run, which would erase the masters a --only run does not recapture

interface CvStage1Finding {
  kind: string;
  code: string;
  selector: string;
  message: string;
}

interface CvStage1FailureInput {
  viewport: string;
  theme: string;
  overflow_x_px: number;
  empty_box_count: number;
  contrast_failures: number;
  occlusion_count: number;
  findings: CvStage1Finding[];
}

interface CompactFinding {
  c: string;
  s: string;
  m: string;
}

interface CvStage1RepairDigest {
  schema_version: number;
  stage: number;
  viewport: string;
  theme: string;
  counts: [number, number, number, number];
  top_findings: CompactFinding[];
  truncated: number;
}

/**
 * Exact TypeScript mirror of `vox_codegen::cv_digest::count_compact_tokens` (`TOK-04`).
 */
function countCompactTokens(text: string): number {
  let tokens = 0;
  let asciiRunLen = 0;
  const isAsciiAlnum = (code: number) =>
    (code >= 48 && code <= 57) || (code >= 65 && code <= 90) || (code >= 97 && code <= 122);
  const isAsciiWhitespace = (code: number) =>
    code === 32 || code === 9 || code === 10 || code === 13 || code === 12;

  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0;
    if (code < 128 && isAsciiAlnum(code)) {
      asciiRunLen += 1;
    } else {
      if (asciiRunLen > 0) {
        tokens += Math.ceil(asciiRunLen / 4);
        asciiRunLen = 0;
      }
      if (code >= 128 || !isAsciiWhitespace(code)) {
        tokens += 1;
      }
    }
  }
  if (asciiRunLen > 0) {
    tokens += Math.ceil(asciiRunLen / 4);
  }
  return tokens;
}

function truncateChars(s: string, max: number): string {
  const chars = Array.from(s);
  if (chars.length <= max) return s;
  return `${chars.slice(0, max).join('')}...`;
}

/**
 * Exact TypeScript mirror of `vox_codegen::cv_digest::serialize_stage1_repair_digest_json` (`TOK-04`).
 */
function serializeStage1RepairDigestJson(input: CvStage1FailureInput): {
  raw: string;
  digest: CvStage1RepairDigest;
  tokens: number;
} {
  const MAX_TOKENS = 250;
  const maxItems = Math.min(input.findings.length, 6);
  for (let takeN = maxItems; takeN >= 0; takeN--) {
    const msgLimit = takeN > 3 ? 48 : 72;
    const compact: CompactFinding[] = input.findings.slice(0, takeN).map((f) => ({
      c: truncateChars(f.code, 28),
      s: truncateChars(f.selector, 32),
      m: truncateChars(f.message, msgLimit),
    }));
    const digest: CvStage1RepairDigest = {
      schema_version: 1,
      stage: 1,
      viewport: truncateChars(input.viewport, 20),
      theme: truncateChars(input.theme, 12),
      counts: [
        Math.max(0, Math.round(input.overflow_x_px)),
        input.empty_box_count,
        input.contrast_failures,
        input.occlusion_count,
      ],
      top_findings: compact,
      truncated: Math.max(0, input.findings.length - takeN),
    };
    const raw = JSON.stringify(digest);
    const tokens = countCompactTokens(raw);
    if (tokens <= MAX_TOKENS) {
      return { raw, digest, tokens };
    }
  }
  const fallback: CvStage1RepairDigest = {
    schema_version: 1,
    stage: 1,
    viewport: '',
    theme: '',
    counts: [
      Math.max(0, Math.round(input.overflow_x_px)),
      input.empty_box_count,
      input.contrast_failures,
      input.occlusion_count,
    ],
    top_findings: [],
    truncated: input.findings.length,
  };
  const raw = JSON.stringify(fallback);
  return { raw, digest: fallback, tokens: countCompactTokens(raw) };
}

function computeWeightedRubricScore(r: VisionRubricScores): number {
  return Number(
    (
      0.25 * r.technicalQuality +
      0.3 * r.promptAdherence +
      0.2 * r.anatomicalAccuracy +
      0.15 * r.compositionQuality +
      0.1 * r.styleConsistency
    ).toFixed(4),
  );
}

function installTourMockOverrides(): void {
  const internals = (window as any).__TAURI_INTERNALS__;
  if (!internals || typeof internals.invoke !== 'function') return;
  const prevInvoke: (cmd: string, args?: any) => Promise<unknown> = internals.invoke;

  // Synthesize crisp base64 raster thumbnails for `<ChatCvFlywheelReceipt>` (`SEC-C10`).
  const buildMiniCvFrameDataUri = (pass: 'before' | 'after'): string => {
    try {
      const c = document.createElement('canvas');
      c.width = 320;
      c.height = 72;
      const ctx = c.getContext('2d');
      if (!ctx) return '';
      ctx.fillStyle = '#f5efe2';
      ctx.fillRect(0, 0, 320, 72);
      ctx.strokeStyle = '#c59b27';
      ctx.lineWidth = 2;
      ctx.strokeRect(1, 1, 318, 70);

      // Top deck bar
      ctx.fillStyle = '#efe6d5';
      ctx.fillRect(8, 8, 304, 16);
      ctx.fillStyle = '#8c6825';
      ctx.fillRect(12, 13, 84, 6);

      if (pass === 'before') {
        // Cramped overflowing filter bar + empty right/lower region
        ctx.fillStyle = '#9e2b25';
        ctx.fillRect(8, 28, 308, 10);
        ctx.fillStyle = '#cfc7b8';
        ctx.fillRect(8, 42, 164, 8);
      } else {
        // Repaired 58/42 Bento split with emerald pass indicators
        ctx.fillStyle = '#e5d9c3';
        ctx.fillRect(8, 28, 178, 36);
        ctx.fillRect(192, 28, 120, 36);
        ctx.strokeStyle = '#1b6b3a';
        ctx.lineWidth = 1.5;
        ctx.strokeRect(8, 28, 178, 36);
        ctx.strokeRect(192, 28, 120, 36);
        ctx.fillStyle = '#1b6b3a';
        ctx.fillRect(14, 35, 118, 6);
        ctx.fillRect(14, 46, 152, 6);
        ctx.fillRect(198, 35, 96, 8);
        ctx.fillRect(198, 48, 82, 6);
      }
      return c.toDataURL('image/png');
    } catch {
      return '';
    }
  };

  const beforeThumbUri = buildMiniCvFrameDataUri('before');
  const afterThumbUri = buildMiniCvFrameDataUri('after');

  const tourSearchResponse = {
    hits: [
      {
        source: 'chunk',
        kind: 'doc',
        path: 'docs/src/architecture/search-ssot.md',
        title: 'Hybrid RRF + HippoRAG Search SSOT',
        snippet:
          'RRF (k=60) fuses Tantivy BM25 lexical recall, HNSW dense vectors, and HippoRAG PPR.',
        score: 0.964,
        provenance: ['bm25', 'vector', 'ppr'],
        locator: { kind: 'file', value: 'docs/src/architecture/search-ssot.md' },
      },
      {
        source: 'repo',
        kind: 'code',
        path: 'crates/vox-search/src/rrf.rs',
        title: 'Reciprocal Rank Fusion Scorer',
        snippet:
          'fuse_ranked_lists(lists, k=60) merges multi-shard retrieval scores deterministically.',
        score: 0.921,
        provenance: ['ast', 'bm25'],
        locator: { kind: 'file', value: 'crates/vox-search/src/rrf.rs' },
      },
    ],
    facets_by_source: [
      { value: 'chunk', count: 1 },
      { value: 'repo', count: 1 },
    ],
    facets_by_kind: [
      { value: 'doc', count: 1 },
      { value: 'code', count: 1 },
    ],
    total: 2,
    next_cursor: null,
    corpora: ['memory', 'documentchunks', 'repoinventory'],
  };

  const FIXED_NOW_MS = 1_765_281_600_000;

  const tourResearchSessions = [
    {
      id: 1,
      status: 'completed',
      query_text: 'HippoRAG + Tantivy BM25 vs. Dense HNSW',
      started_at_ms: FIXED_NOW_MS - 3_600_000,
      finished_at_ms: FIXED_NOW_MS - 1_200_000,
    },
    {
      id: 2,
      status: 'completed',
      query_text: 'Socrates epistemic calibration across waves',
      started_at_ms: FIXED_NOW_MS - 7_200_000,
      finished_at_ms: FIXED_NOW_MS - 5_400_000,
    },
    {
      id: 3,
      status: 'completed',
      query_text: 'Zero-stub arXiv LaTeX + BibTeX verification',
      started_at_ms: FIXED_NOW_MS - 10_800_000,
      finished_at_ms: FIXED_NOW_MS - 9_000_000,
    },
    {
      id: 4,
      status: 'completed',
      query_text: 'OpenWiki Tier-1 AST anchor repair determinism',
      started_at_ms: FIXED_NOW_MS - 14_400_000,
      finished_at_ms: FIXED_NOW_MS - 12_600_000,
    },
  ];

  const tourResearchDetail = {
    session: tourResearchSessions[0],
    report_markdown: [
      'Fusing **Tantivy BM25** exact token recall with **HNSW dense vectors** and **HippoRAG Personalized PageRank (PPR)** via RRF (`k=60`) outperforms single-retriever pipelines:',
      '',
      '- **Multi-Hop Accuracy:** Graph-guided PPR boosts cross-file retrieval (`+18.4%` MRR@10) with zero extra LLM turns.',
      '- **Sub-12ms Lexical Gating:** Block-WAND pruning eliminates missed symbol tokens in pure cosine search.',
      '- **3-Layer Isolation:** `KbScopeMask` enforces deterministic separation across `Repo-Local`, `Global Library`, and `Vox Canon`.',
    ].join('\n'),
    artifact_json: '{}',
    confidence_tier: 'DeepResearch',
    source_count: 6,
    citation_precision: 0.98,
    wave_count: 3,
    wave_stability: 0.96,
    quality_score: 0.96,
    synthesis_model: 'anthropic/claude-sonnet',
    claims: [
      {
        claim_id: 'c1',
        text: 'BM25 block-WAND recovers exact .vox symbol tokens missed by cosine search.',
        verdict: 'Supported',
        confidence: 0.97,
        resample_stability: 0.95,
        citation_urls: [
          'https://arxiv.org/abs/2405.14831',
          'https://github.com/vox-foundation/vox/blob/main/docs/src/reference/ref-search.md',
        ],
        corroboration_count: 3,
      },
      {
        claim_id: 'c2',
        text: 'RRF + HippoRAG PPR lifts multi-hop recall by +18.4% over dense HNSW alone.',
        verdict: 'Supported',
        confidence: 0.95,
        resample_stability: 0.93,
        citation_urls: [
          'https://arxiv.org/abs/2405.14831',
          'https://dl.acm.org/doi/10.1145/1571941.1572114',
        ],
        corroboration_count: 3,
      },
      {
        claim_id: 'c3',
        text: 'KbScopeMask + BLAKE3 hashing isolate multi-repo shards cleanly.',
        verdict: 'Supported',
        confidence: 0.94,
        resample_stability: 0.92,
        citation_urls: [
          'https://github.com/vox-foundation/vox/blob/main/docs/src/architecture/federated-kb-openwiki-2026.md',
        ],
        corroboration_count: 2,
      },
    ],
  };

  const tourManifests = [
    {
      publication_id: 'pub-1',
      title: 'Hybrid RRF + PPR',
      content_type: 'paper',
      candidate_class: 'retrieval',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: false,
      state: 'draft',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 6,
      updated_at_ms: FIXED_NOW_MS - 3600_000 * 6,
    },
    {
      publication_id: 'pub-2',
      title: 'WebIR VUV v2',
      content_type: 'paper',
      candidate_class: 'compiler',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: false,
      state: 'draft',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 5,
      updated_at_ms: FIXED_NOW_MS - 3600_000 * 5,
    },
    {
      publication_id: 'pub-3',
      title: 'ORCID Ledger',
      content_type: 'paper',
      candidate_class: 'provenance',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: false,
      state: 'doi_reserved',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 4,
      updated_at_ms: FIXED_NOW_MS - 3600_000 * 4,
    },
    {
      publication_id: 'pub-4',
      title: 'SHA3 IMRaD Gate',
      content_type: 'paper',
      candidate_class: 'repro_gate',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: true,
      state: 'orcid_attributed',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 4,
      updated_at_ms: FIXED_NOW_MS - 3600_000 * 3,
    },
    {
      publication_id: 'pub-5',
      title: 'Candle QLoRA',
      content_type: 'paper',
      candidate_class: 'mens_ml',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: true,
      state: 'approved',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 3,
      updated_at_ms: FIXED_NOW_MS - 3600_000 * 3,
    },
    {
      publication_id: 'pub-6',
      title: 'Actor Replay',
      content_type: 'paper',
      candidate_class: 'durability',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: true,
      state: 'approved',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 3,
      updated_at_ms: FIXED_NOW_MS - 3600_000 * 2,
    },
    {
      publication_id: 'pub-7',
      title: 'OpenWiki Heal',
      content_type: 'paper',
      candidate_class: 'governance',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: true,
      state: 'submitted',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 2,
      updated_at_ms: FIXED_NOW_MS - 3600_000 * 2,
    },
    {
      publication_id: 'pub-8',
      title: 'Socrates Eval',
      content_type: 'paper',
      candidate_class: 'calibration',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: true,
      state: 'published',
      created_at_ms: FIXED_NOW_MS - 86_400_000 * 2,
      updated_at_ms: FIXED_NOW_MS - 3600_000,
    },
    {
      publication_id: 'pub-9',
      title: 'Vox vs TS Pass@1',
      content_type: 'paper',
      candidate_class: 'empirical',
      publication_tier: 'arxiv_preprint',
      arxiv_ready: true,
      state: 'published',
      created_at_ms: FIXED_NOW_MS - 86_400_000,
      updated_at_ms: FIXED_NOW_MS - 1800_000,
    },
    {
      publication_id: 'pub-10',
      title: 'Replay Diff Audit',
      content_type: 'paper',
      candidate_class: 'telemetry',
      publication_tier: 'tech_report',
      arxiv_ready: false,
      state: 'failed',
      created_at_ms: FIXED_NOW_MS - 86_400_000,
      updated_at_ms: FIXED_NOW_MS - 900_000,
    },
  ];

  internals.invoke = async (cmd: string, args?: any) => {
    switch (cmd) {
      case 'get_routing_summary_live':
        return {
          active_model: 'anthropic/claude-sonnet',
          exploration_spent_usd: 2.4,
          exploration_budget_usd: 50,
          arm_count: 6,
          model_count: 32,
          family: 'anthropic/claude-sonnet',
          resolved_from: 'catalog',
          reason: 'lowest cost that fits the mode',
          decision_preview: {
            selected_model: 'anthropic/claude-sonnet',
            discovery_state: 'confirmed',
            alternatives: ['google/gemini-pro', 'mens/vox-qwen3-8b'],
            rejection_reasons: [],
            intelligence_score: 0.94,
            efficiency_score: 0.85,
            latency_score: 0.88,
          },
        };
      case 'get_memory_status':
        return {
          embedding_dim: 768,
          corpus_counts: { proj: 1280, docs: 540, chats: 96, rules: 210, web: 60 },
          recent_recalls: [
            { q: 'HippoRAG PageRank fusion', n: 4, when: '2m' },
            { q: 'ed25519 signature envelope', n: 6, when: '14m' },
            { q: 'OpenWiki Tier-1 drift heal', n: 5, when: '38m' },
          ],
          shards: [
            { id: 'proj', depth: 3, entries: 1280, hot: true, dirty: false, spark: [2, 5, 3, 8, 6, 9, 7] },
            { id: 'docs', depth: 2, entries: 540, hot: false, dirty: true, spark: [1, 2, 1, 3, 2, 4, 3] },
            { id: 'chats', depth: 1, entries: 96, hot: false, dirty: false, spark: [0, 1, 0, 2, 1, 1, 2] },
            { id: 'rules', depth: 2, entries: 210, hot: true, dirty: false, spark: [1, 1, 2, 2, 3, 2, 3] },
          ],
        };
      case 'vox_search_query':
        return tourSearchResponse;
      case 'list_research_sessions':
        return tourResearchSessions;
      case 'get_research_session_detail':
        return tourResearchDetail;
      case 'list_publication_manifests':
        return tourManifests;
      case 'list_orchestrator_tasks':
        return [
          {
            id: 200,
            description: 'WebIR VUV v2 Typecheck',
            priority: 'high',
            lifecycle: 'done',
            agent_id: 1,
            session_id: 'session-1',
            estimated_complexity: 2,
            depends_on: [],
            write_files: ['crates/vox-codegen/src/web_ir/validate.rs'],
            remote_node: null,
            origin: 'orchestrator',
          },
          {
            id: 201,
            description: 'Stage-1 CV Self-Repair',
            priority: 'high',
            lifecycle: 'in_progress',
            agent_id: 2,
            session_id: 'session-1',
            estimated_complexity: 2,
            depends_on: [200],
            write_files: ['crates/vox-gui/vox_src/HarnessHealthView.vox'],
            remote_node: null,
            origin: 'orchestrator',
          },
          {
            id: 202,
            description: 'Clavis Vault Guard',
            priority: 'normal',
            lifecycle: 'pending',
            agent_id: 3,
            session_id: 'session-1',
            estimated_complexity: 1,
            depends_on: [201],
            write_files: ['crates/vox-secrets/src/resolver.rs'],
            remote_node: null,
            origin: 'orchestrator',
          },
          {
            id: 203,
            description: 'Doctest & BLAKE3 Parity',
            priority: 'normal',
            lifecycle: 'pending',
            agent_id: 4,
            session_id: 'session-1',
            estimated_complexity: 1,
            depends_on: [202],
            write_files: ['crates/vox-doc-pipeline/src/pipeline/lint.rs'],
            remote_node: null,
            origin: 'orchestrator',
          },
        ];
      case 'workspace_town_scan': {
        const res = (await prevInvoke(cmd, args)) as { crates?: Array<Record<string, unknown>> };
        if (res && Array.isArray(res.crates)) {
          res.crates = res.crates.map((c) => {
            if (c.name === 'vox-compiler' && Array.isArray(c.files)) {
              return { ...c, files: c.files.slice(0, 4) };
            }
            return c;
          });
        }
        return res;
      }
      case 'chat_get_messages':
        return [
          {
            id: 1,
            role: 'user',
            content:
              'Repair HarnessHealthView.vox filter bar clipping and contrast, then verify via the Stage-1 CV flywheel.',
            created_at: 'now',
            task_id: null,
          },
          {
            id: 2,
            role: 'assistant',
            content: [
              'Recompiled `HarnessHealthView.vox` (`gui-vuv-sync`) and converged in 2 Stage-1 passes (`$0.00` vision spend):',
              '',
              '- **Pass 1 -> Pass 2:** Restored single-row brass plaque filters (`0` clips), `7.8:1` WCAG AA table ink, and `58/42` `MasterDetailWorkbench` split.',
              '- **Signed Receipts:** Verified `vox_gui_vuv_sync` and `vox_cv_stage1_audit` (`BLAKE3` + `HMAC-SHA256`).',
            ].join('\n'),
            created_at: 'now',
            task_id: '201',
            model_id: 'anthropic/claude-sonnet',
            latency_ms: 1180,
            selection_reason: 'Spoke: UiVuvCodegen · Balanced mode',
            events: [
              {
                kind: 'routing_decision',
                family: 'anthropic/claude-sonnet',
                resolved_id: 'anthropic/claude-sonnet',
                resolved_from: 'catalog',
                mode: 'balanced',
                reason: '35-rule VUV v2 UI repair + Stage-1 CV loop',
                objective: 'quality, cost and speed weighted evenly',
              },
              {
                kind: 'tool_receipt',
                tool: 'vox_gui_vuv_sync',
                receipt_id: 'b3f9e2a4c8017d5691a0',
                fulfilled: true,
                verified: true,
              },
              {
                kind: 'tool_receipt',
                tool: 'vox_cv_stage1_audit',
                receipt_id: '7d41c908e52bf3104c8a',
                fulfilled: true,
                verified: true,
              },
              {
                kind: 'receipt_claims',
                valid: 4,
                fabricated: 0,
                unverified: 0,
              },
              {
                kind: 'cv_flywheel_verdict',
                surface_id: 'harness-health',
                session_id: 'session-1',
                passes_run: 2,
                max_passes: 2,
                visual_before_score: 0.78,
                visual_after_score: 0.96,
                visual_delta: 0.18,
                estimated_psnr_db: 34.8,
                converged: true,
                promote_baseline_eligible: true,
                model: 'Stage-1 DOM+Axe ($0.00)',
                before_frame_uri: beforeThumbUri || undefined,
                after_frame_uri: afterThumbUri || undefined,
                directives: [
                  '1-row spoke filter plaques (0px clip)',
                  '7.8:1 AA table ink + 58/42 Bento split',
                ],
              },
            ],
          },
        ];
      case 'read_doc_markdown':
        return [
          '---',
          'title: "Hybrid Retrieval & OpenWiki Guide"',
          'category: "explanation"',
          'status: "current"',
          'domain: "knowledge"',
          '---',
          '',
          '# Hybrid Retrieval & OpenWiki Guide',
          '',
          '<!-- kb:summary -->',
          'Vox fuses Tantivy BM25 lexical matching, HNSW vector shards, and HippoRAG PageRank over a 3-layer Federated KB.',
          '<!-- /kb:summary -->',
          '',
          '> [!NOTE]',
          '> Non-modal Doc Dock keeps Research, Memory, and Chat live side by side.',
          '',
          '| KB Layer | Scope | Path |',
          '|---|---|---|',
          '| Vox Baseline | Canon docs | `docs/src/` |',
          '| Repo-Local | Project OpenWiki | `docs/wiki/` |',
        ].join('\n');
      case 'chat_list_sessions':
        return [
          {
            session_id: 'session-1',
            title: '1 · VUV v2 & Stage-1 CV Repair',
            message_count: 2,
            updated_at: '2026-12-09T12:00:00Z',
            conversation_id: 1,
            repository_id: 'vox',
          },
          {
            session_id: 'session-2',
            title: '2 · Hybrid RRF Recall',
            message_count: 4,
            updated_at: '2026-12-09T11:58:00Z',
            conversation_id: 2,
            repository_id: 'vox',
          },
          {
            session_id: 'session-3',
            title: '3 · OpenWiki Self-Heal',
            message_count: 6,
            updated_at: '2026-12-09T11:55:00Z',
            conversation_id: 3,
            repository_id: 'vox',
          },
          {
            session_id: 'session-4',
            title: '4 · Scientia arXiv Gate',
            message_count: 3,
            updated_at: '2026-12-09T11:50:00Z',
            conversation_id: 4,
            repository_id: 'vox',
          },
        ];
      case 'list_secret_status':
        return [
          { id: 'OPENROUTER_API_KEY', canonicalEnv: 'OPENROUTER_API_KEY', isPresent: true },
          { id: 'ANTHROPIC_API_KEY', canonicalEnv: 'ANTHROPIC_API_KEY', isPresent: true },
          { id: 'HF_TOKEN', canonicalEnv: 'HF_TOKEN', isPresent: true },
        ];
      case 'activity_query': {
        const res = (await prevInvoke(cmd, args)) as Array<Record<string, unknown>>;
        return Array.isArray(res)
          ? res.map((row) => ({
              ...row,
              summary:
                typeof row.summary === 'string'
                  ? row.summary.replace('32-surface', '33-surface')
                  : row.summary,
            }))
          : res;
      }
      case 'scientia_dashboard_snapshot': {
        const res = (await prevInvoke(cmd, args)) as any;
        if (res && res.candidates && Array.isArray(res.candidates.top_5_by_confidence)) {
          return {
            ...res,
            candidates: {
              ...res.candidates,
              top_5_by_confidence: res.candidates.top_5_by_confidence.slice(0, 2),
            },
          };
        }
        return res;
      }
      default:
        return prevInvoke(cmd, args);
    }
  };
}

async function emitLivePulse(page: Page): Promise<void> {
  await page.evaluate(() => {
    const emit = (window as any).__TAURI_EMIT__;
    if (typeof emit !== 'function') return;
    const now = 1_765_281_600_000;
    emit('vox://orch-status', {
      agent_count: 9,
      total_queued: 44,
      total_in_progress: 6,
      total_completed: 128,
      total_doubted: 1,
      total_weighted_load: 7.5,
      predicted_load: 8.2,
      agents: Array.from({ length: 9 }, (_, i) => ({
        id: i + 1,
        name: `agent-${i + 1}`,
        in_progress: i % 3 !== 0,
        paused: false,
        progress: 0.65,
        current_phase: 'verify',
        task_description: 'Federated KB + VUV v2 verification',
        cost: 0.42,
        budget: 5,
      })),
      recent_events: [
        {
          id: now,
          kind: 'phase_change',
          tag: 'agent-1',
          title: 'verified',
          body: 'ok',
          timestamp: String(now),
        },
      ],
      alerts: [],
      peers: [
        { id: 'node-a', status: 'online' },
        { id: 'node-b', status: 'online' },
      ],
      total_cost: 12.34,
      budget_cap: 50,
      mesh_throughput: 3.2,
    });
  });
}

async function dismissAllToasts(page: Page): Promise<void> {
  await page.evaluate(() => {
    const btns = Array.from(document.querySelectorAll('[data-testid="toast-stack"] button'));
    for (const b of btns) {
      if (b instanceof HTMLElement) b.click();
    }
  });
}

/**
 * Deterministic theme + font + off-DOM canvas backdrop + DOM `<img>` + 4-rAF settle barrier.
 * Eliminates async `-carrara.webp` <-> `-slate.webp` plate decode races in `LudusSandbox` and `HarnessRiverPanel`.
 */
async function settleThemeAndCanvasPlates(
  page: Page,
  theme: 'arcane' | 'slate' | 'travertine' | 'high-contrast',
): Promise<void> {
  await page.mouse.move(0, 0);
  await page.evaluate(async (targetTheme) => {
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
    document.documentElement.setAttribute('data-theme', targetTheme);
    window.localStorage.setItem('vox-theme', targetTheme);

    await (document as any).fonts?.ready;

    const isDark = targetTheme === 'slate' || targetTheme === 'high-contrast';
    const variant = isDark ? 'slate' : 'carrara';
    const romanesquePlates = [
      `/assets/romanesque/v104-urbs-polychrome-roma-${variant}.webp`,
      `/assets/romanesque/v104-closeup-architrave-tablet-${variant}.webp`,
      `/assets/romanesque/v104-aqueduct-castellum-${variant}.webp`,
      `/assets/romanesque/v104-polychrome-sanctuary-${variant}.webp`,
    ];

    const decodeWithTimeout = (img: HTMLImageElement) =>
      Promise.race([
        img.decode().catch(() => {}),
        new Promise<void>((resolve) => setTimeout(resolve, 2500)),
      ]);

    await Promise.all(
      romanesquePlates.map((src) => {
        const img = new Image();
        img.src = src;
        return decodeWithTimeout(img);
      }),
    );

    // Give React MutationObserver -> setState -> useEffect (`new Image()`) 2 frames to attach decoded plates
    await new Promise<void>((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
    );

    // Ensure every visible DOM `<img>` has finished decoding
    const visibleImgs = Array.from(document.querySelectorAll('img')).filter((img) => {
      const st = window.getComputedStyle(img);
      const r = img.getBoundingClientRect();
      return st.display !== 'none' && st.visibility !== 'hidden' && r.width > 0 && r.height > 0;
    });
    await Promise.all(
      visibleImgs.map((img) => {
        if (img.complete && img.naturalWidth > 0) return Promise.resolve();
        return decodeWithTimeout(img);
      }),
    );

    // Freeze periodic Living Rome clock at t=1000ms for repeatable captures and trigger re-blit
    (globalThis as { __VOX_DETERMINISTIC_LOOP_MS__?: number }).__VOX_DETERMINISTIC_LOOP_MS__ = 1000;
    window.dispatchEvent(new Event('vox-loop-scrub'));
    await new Promise<void>((resolve) =>
      requestAnimationFrame(() =>
        requestAnimationFrame(() =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
      ),
    );
  }, theme);
}

async function decodePngRgbaInPage(page: Page, pngBuffer: Buffer) {
  const b64 = pngBuffer.toString('base64');
  const raw = await page.evaluate(async (enc) => {
    const res = await fetch(`data:image/png;base64,${enc}`);
    const bmp = await createImageBitmap(await res.blob());
    try {
      const w = Math.max(8, Math.floor(bmp.width * 0.25));
      const h = Math.max(8, Math.floor(bmp.height * 0.25));
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d');
      if (!ctx) return { w: 0, h: 0, bytes: [] as number[] };
      ctx.drawImage(bmp, 0, 0, w, h);
      return { w, h, bytes: Array.from(ctx.getImageData(0, 0, w, h).data) };
    } finally {
      bmp.close();
    }
  }, b64);
  return computeRgbaFrameCvMetrics(new Uint8Array(raw.bytes), raw.w, raw.h);
}

interface CaptureAuditRecord {
  id: string;
  slug: string;
  theme: string;
  path: string;
  pixelSignals: ReturnType<typeof computeRgbaFrameCvMetrics>;
  axeViolations: number;
  axeDetails: Array<{
    id: string;
    impact: string | null | undefined;
    help: string;
    targets: string[];
  }>;
  outerOverflowPx: number;
  scrollHostOverflowPx: number;
  clippedInteractiveCount: number;
  overlappingControlPairs: number;
  whitespaceWasteRatio: number;
  rawBacktickCount: number;
  lightThemeContrastLeakCount: number;
  skeletonCount: number;
  vlmRubric: VisionRubricScores;
  weightedRubricScore: number;
}

async function auditCapture(
  page: Page,
  fileId: string,
  surfaceId: string,
  theme: 'arcane' | 'slate' | 'travertine' | 'high-contrast',
): Promise<CaptureAuditRecord> {
  await emitLivePulse(page);
  await dismissAllToasts(page);
  await settleThemeAndCanvasPlates(page, theme);

  const path = join(OUT_DIR, `${fileId}.png`);
  const buf = await page.screenshot({ path, animations: 'disabled' });
  const pixelSignals = await decodePngRgbaInPage(page, buf);

  let axeViolations = 0;
  let axeDetails: CaptureAuditRecord['axeDetails'] = [];
  try {
    const axe = await new AxeBuilder({ page }).options({ resultTypes: ['violations'] }).analyze();
    const serious = axe.violations.filter((v) =>
      ['serious', 'critical'].includes(v.impact ?? ''),
    );
    axeViolations = serious.length;
    axeDetails = serious.map((v) => ({
      id: v.id,
      impact: v.impact,
      help: v.help,
      targets: v.nodes.map((n) => n.target.join(' ')),
    }));
  } catch {
    axeViolations = -1;
    axeDetails = [
      { id: 'axe-runtime-error', impact: 'critical', help: 'Axe analyze threw', targets: ['main'] },
    ];
  }

  const domQuality = (await page.evaluate(auditDomQualityInPage, surfaceId)) as DomQualityReport;
  const iconIssues = await page.evaluate(auditIconsInPage);
  const overflow = await page.evaluate(auditOverflowInPage);

  const outerOverflowPx = Math.max(domQuality.outerOverflowPx, overflow.bodyHorizontalOverflowPx);
  const scrollHostOverflowPx = Math.max(
    domQuality.scrollHostOverflowPx,
    overflow.scrollHostHorizontalOverflowPx,
  );
  const vlmRubric = evaluateGuiSurfaceRubric(
    {
      ...domQuality,
      outerOverflowPx,
      scrollHostOverflowPx,
      iconIssueCount: iconIssues.length,
      axeViolations: Math.max(0, axeViolations),
    },
    pixelSignals,
  );
  const weightedRubricScore = computeWeightedRubricScore(vlmRubric);

  return {
    id: fileId,
    slug: surfaceId,
    theme,
    path,
    pixelSignals,
    axeViolations,
    axeDetails,
    outerOverflowPx,
    scrollHostOverflowPx,
    clippedInteractiveCount: domQuality.clippedInteractiveCount,
    overlappingControlPairs: domQuality.overlappingControlPairs,
    whitespaceWasteRatio: domQuality.whitespaceWasteRatio,
    rawBacktickCount: domQuality.rawBacktickCount,
    lightThemeContrastLeakCount: domQuality.lightThemeContrastLeakCount,
    skeletonCount: domQuality.skeletonCount,
    vlmRubric,
    weightedRubricScore,
  };
}

const PASS1_HARNESS_HEALTH_SEED_CSS = `
  /* Scoped strictly inside the Harness Health workspace section so outer GigMe sidebar,
     top breadcrumb header, and bottom status bar remain 100% pixel-identical across the wipe! */
  [data-testid="surface-scroll-host"] {
    overflow-x: auto !important;
  }
  [aria-label="Harness Health and Static Audit Gatehouse"],
  [aria-label="Harness Health and Static Audit Gatehouse"] [data-slot="master-detail-workbench"],
  [aria-label="Harness Health and Static Audit Gatehouse"] [data-slot="master-detail-workbench"] > div {
    overflow-x: visible !important;
  }
  [aria-label="Harness Health and Static Audit Gatehouse"] [data-slot="master-detail-workbench"] {
    flex: 0 0 auto !important;
    height: 152px !important;
    max-height: 152px !important;
    overflow-y: hidden !important;
    grid-template-columns: minmax(0, 1fr) !important;
  }
  [aria-label="Harness Health and Static Audit Gatehouse"] [data-testid="harness-run-inspector"],
  [aria-label="Harness Health and Static Audit Gatehouse"] aside {
    display: none !important;
  }
  [aria-label="Harness Health and Static Audit Gatehouse"] [aria-label="Spoke category filters"] {
    flex-wrap: nowrap !important;
    min-width: 1380px !important;
  }
  [aria-label="Harness Health and Static Audit Gatehouse"] [aria-label="Spoke category filters"] button {
    height: 22px !important;
    min-height: 22px !important;
    width: 74px !important;
    max-width: 74px !important;
    padding: 0 18px !important;
    overflow: hidden !important;
    text-overflow: clip !important;
    white-space: nowrap !important;
  }
  [data-theme="arcane"] [aria-label="Harness Health and Static Audit Gatehouse"] table td,
  [data-theme="arcane"] [aria-label="Harness Health and Static Audit Gatehouse"] table th,
  [data-theme="arcane"] [aria-label="Harness Health and Static Audit Gatehouse"] [role="alert"] p,
  [data-theme="arcane"] [aria-label="Harness Health and Static Audit Gatehouse"] [role="alert"] li {
    color: #c8b99e !important;
    background-color: #faf6ee !important;
  }
  [data-theme="slate"] [aria-label="Harness Health and Static Audit Gatehouse"] table td,
  [data-theme="slate"] [aria-label="Harness Health and Static Audit Gatehouse"] table th,
  [data-theme="slate"] [aria-label="Harness Health and Static Audit Gatehouse"] [role="alert"] p,
  [data-theme="slate"] [aria-label="Harness Health and Static Audit Gatehouse"] [role="alert"] li {
    color: #7c8594 !important;
    background-color: #eef2f7 !important;
  }
`;

async function goHash(page: Page, view: string): Promise<void> {
  await page.evaluate((v) => {
    window.location.hash = `#view=${v}`;
  }, view);
}

/** Navigate to the harness view and wait until the AQVAEDUCTUS cascade has rendered. */
async function prepareHarness(page: Page): Promise<void> {
  await goHash(page, 'harness');
  await page.waitForSelector('[data-testid="harness-agent-braid"]', { timeout: 12_000 });
}

async function openUrbs(page: Page): Promise<void> {
  await goHash(page, 'gamify');
  const urbsTab = page.getByTestId('ludus-subtab-urbs');
  if (await urbsTab.isVisible().catch(() => false)) {
    await urbsTab.click();
  }
  await page.waitForSelector('[data-testid="urbs-canvas"]', { state: 'visible', timeout: 15_000 });
  await page.waitForSelector('[data-testid="urbs-landmark-bar"]', { state: 'visible', timeout: 15_000 });
}

async function openMemoryRecall(page: Page): Promise<void> {
  await goHash(page, 'memory');
  const recallInput = page.getByLabel('Recall query');
  await recallInput.waitFor({ state: 'visible', timeout: 12_000 });
  await recallInput.fill('HippoRAG PageRank fusion');
  await recallInput.press('Enter');
  await page
    .locator('text=Hybrid RRF + HippoRAG Search SSOT')
    .first()
    .waitFor({ state: 'visible', timeout: 8_000 })
    .catch(() => {});
  const shardsSummary = page
    .locator('details[open] summary', { hasText: /Mounted Vector Shards/i })
    .first();
  if (await shardsSummary.isVisible().catch(() => false)) {
    await shardsSummary.click();
  }
}

async function openHarnessHealth(page: Page): Promise<void> {
  await goHash(page, 'harness-health');
  await page.locator('main[data-view="harness-health"]').waitFor({ state: 'visible', timeout: 12_000 });
  await page.locator('[data-testid="harness-run-inspector"]').waitFor({ state: 'visible', timeout: 10_000 });
}

/** A `main[data-view]` surface plus an optional text marker (best effort). */
function openView(view: string, marker?: RegExp): (page: Page) => Promise<void> {
  return async (page) => {
    await goHash(page, view);
    await page.locator(`main[data-view="${view}"]`).waitFor({ state: 'visible', timeout: 12_000 });
    if (marker) {
      await page.waitForSelector(`text=${marker}`, { timeout: 10_000 }).catch(() => {});
    }
  };
}

/**
 * Choreography for any `default`-state shot without a bespoke entry (phase 646-04): open the
 * registered view and wait until it has real content (no loading skeleton, no "Loading" text).
 */
async function genericSurface(page: Page, view: string): Promise<void> {
  await goHash(page, view);
  const main = page.locator(`main[data-view="${view}"]`);
  await main.waitFor({ state: 'visible', timeout: 12_000 });
  await expect(main.locator('[data-slot="skeleton"]')).toHaveCount(0, { timeout: 10_000 });
  await main
    .getByText(/^\s*Loading[\s….]*$/i)
    .first()
    .waitFor({ state: 'hidden', timeout: 8_000 })
    .catch(() => {});
}

/**
 * Screenshot SSOT (phase 646): one entry per manifest `shots[].id`. The manifest owns WHAT is
 * captured (view, themes, outputs); this table owns HOW the app is driven into that state.
 * Each entry is self-contained: it navigates by hash from whatever the previous shot left behind.
 */
const SHOT_CHOREOGRAPHY: Record<string, (page: Page) => Promise<void>> = {
  // v10.5 Living Polychrome Rome + v10.1 GigMe sidebar
  'urbs-civilization': openUrbs,

  // Blast Radius inspector
  'urbs-imperium-inspector': async (page) => {
    await openUrbs(page);
    const inspector = page.getByTestId('urbs-imperium-inspector');
    if (!(await inspector.isVisible().catch(() => false))) {
      await page.locator('[data-urbs-landmark="FORVM"]').first().click();
    }
    await expect(inspector).toBeVisible();
  },

  // live `<ChatCvFlywheelReceipt>` + signed turn receipt chips
  'chat-multidock': async (page) => {
    await goHash(page, 'chat');
    await page.waitForSelector('[data-testid="loquela-composer"]', { timeout: 12_000 });
    const multiBtn = page.getByTestId('chat-header-preset-multi');
    if (await multiBtn.isVisible().catch(() => false)) {
      await multiBtn.click();
    }
    const execTabBtn = page
      .locator('[role="tab"], button')
      .filter({ hasText: /^Execution$/i })
      .first();
    if (await execTabBtn.isVisible().catch(() => false)) {
      await execTabBtn.click();
    }
    // Expand the collapsible TurnTrace so `<ChatCvFlywheelReceipt>` and `tool_receipt` chips render visibly
    const traceSummaryBtn = page.getByTestId('chat-trace-summary').first();
    await traceSummaryBtn.waitFor({ state: 'visible', timeout: 10_000 });
    if ((await traceSummaryBtn.getAttribute('aria-expanded')) === 'false') {
      await traceSummaryBtn.click();
    }
    const cvVerdictCard = page.getByTestId('chat-cv-flywheel-verdict').first();
    await expect(cvVerdictCard).toBeVisible({ timeout: 8_000 });
    await expect(page.getByTestId('chat-turn-receipt-row').first()).toBeVisible();
    await expect(page.getByTestId('chat-turn-routing-row').first()).toBeVisible();
    await cvVerdictCard.scrollIntoViewIfNeeded();

    const composerArea = page.locator('#loquela-composer').first();
    if (await composerArea.isVisible().catch(() => false)) {
      await composerArea.fill('Verify Stage-1 CV convergence on HarnessHealthView.vox');
    }
  },

  // AQVAEDUCTUS 4-sluice verification cascade
  harness: prepareHarness,

  // same view, cropped to the README / website hero region (crop lives in the manifest)
  hero: prepareHarness,

  // Socrates NLI claim cards
  research: async (page) => {
    await goHash(page, 'research');
    await page.waitForSelector('[data-testid="research-session-1"], button', { timeout: 12_000 });
    const sessionBtn = page
      .locator('button')
      .filter({ hasText: /HippoRAG \+ Tantivy/i })
      .first();
    if (await sessionBtn.isVisible().catch(() => false)) {
      await sessionBtn.click();
    }
  },

  // 3-shard HippoRAG hybrid RRF recall
  memory: openMemoryRecall,

  // non-modal `vox://open-doc` Doc Studio beside live Memory (closed again by `resetBetweenShots`)
  'doc-reader': async (page) => {
    await openMemoryRecall(page);
    await page.evaluate(() => {
      window.dispatchEvent(
        new CustomEvent('vox://open-doc', {
          detail: { path: 'docs/wiki/hybrid-retrieval-guide.md', initialMode: 'read' },
        }),
      );
    });
    await page.waitForSelector('[data-testid="doc-reader"]', { timeout: 12_000 });
  },

  // 7-stage arXiv Scientia pipeline
  publications: async (page) => {
    await goHash(page, 'publications');
    await page
      .waitForSelector('[data-testid="publications-pipeline-overview"], text=/Hybrid RRF/i', {
        timeout: 12_000,
      })
      .catch(() => {});
  },

  // Pure-Rust QLoRA & oMLX Crucible Studio
  mens: async (page) => {
    await openView('mens')(page);
    await page
      .locator('text=/Qwen3-0\\.6B|vox_lang/i')
      .first()
      .waitFor({ state: 'visible', timeout: 10_000 });
  },

  // .vox-self-hosted GsdStudioView.vox -> GsdStudioVuvDeck
  gsd: openView('gsd'),

  // Settings -> Theme: 4 enforced WCAG profiles
  theme: async (page) => {
    await openView('settings')(page);
    const themeNavBtn = page.getByRole('button', { name: /^Theme$/i }).first();
    if (await themeNavBtn.isVisible().catch(() => false)) {
      await themeNavBtn.click();
    }
  },

  // .vox-self-hosted ModelsView.vox -> ModelsVuvDeck
  models: async (page) => {
    await openView('models')(page);
    await page.locator('#routing-panel').waitFor({ state: 'visible', timeout: 10_000 });
    await page
      .locator('text=Loading model catalog…')
      .waitFor({ state: 'hidden', timeout: 8_000 })
      .catch(() => {});
  },

  // Pass 1 of the CV repair pair: seeded layout/clip/contrast/whitespace defects inside the workspace
  'cv-flywheel-before': async (page) => {
    await openHarnessHealth(page);
    await page.evaluate((cssText) => {
      let styleEl = document.getElementById('vox-cv-pass1-seed');
      if (!styleEl) {
        styleEl = document.createElement('style');
        styleEl.id = 'vox-cv-pass1-seed';
        document.head.appendChild(styleEl);
      }
      styleEl.textContent = cssText;
    }, PASS1_HARNESS_HEALTH_SEED_CSS);
  },

  // Pass 2 of the CV repair pair AND the docs' harness-health shot: the seed style is removed
  // (by `resetBetweenShots`), leaving the clean VUV v2 HarnessHealthVuvDeck + Bento split.
  'harness-health': openHarnessHealth,

  // Knowledge -> Search Index Health
  'vox-search': openView('vox-search', /SEARCH INDEX/i),

  // Knowledge -> Discovery / Activity
  discovery: openView('activity', /DISCOVERY/i),

  // Knowledge -> Findings / Scientia
  scientia: openView('scientia', /SCIENTIA/i),

  // Command+K palette over the dashboard (closed again by `resetBetweenShots`)
  'command-palette': async (page) => {
    await genericSurface(page, 'dashboard');
    await page.keyboard.press('ControlOrMeta+K');
    await page.getByRole('dialog', { name: 'Command palette' }).waitFor({ state: 'visible', timeout: 8_000 });
  },

  // Dashboard with the grouped navigation expanded to the wide (non-rail) sidebar
  'sidebar-wide': async (page) => {
    await genericSurface(page, 'dashboard');
    const expand = page.getByRole('button', { name: 'Expand navigation sidebar' });
    if (await expand.isVisible().catch(() => false)) {
      await expand.click();
    }
    await expect(page.getByRole('button', { name: 'Collapse navigation sidebar' })).toBeVisible();
  },
};

/** The bespoke entry for a shot, or `genericSurface` for a `default`-state shot without one. */
function choreographyFor(shot: { id: string; view: string; state: string }): ((page: Page) => Promise<void>) | undefined {
  return SHOT_CHOREOGRAPHY[shot.id] ?? (shot.state === 'default' ? (page) => genericSurface(page, shot.view) : undefined);
}

/** Undo state a previous shot may have left behind (Pass-1 seed CSS, open Doc Studio). */
async function resetBetweenShots(page: Page): Promise<void> {
  await page.evaluate(() => {
    document.getElementById('vox-cv-pass1-seed')?.remove();
  });
  const palette = page.getByRole('dialog', { name: 'Command palette' });
  if (await palette.isVisible().catch(() => false)) {
    await page.keyboard.press('Escape');
    await palette.waitFor({ state: 'hidden', timeout: 6_000 }).catch(() => {});
  }
  const closeDockBtn = page.getByRole('button', { name: 'Close doc' }).first();
  if (await closeDockBtn.isVisible().catch(() => false)) {
    await closeDockBtn.click();
    await page
      .waitForSelector('[data-testid="doc-reader"]', { state: 'hidden', timeout: 6_000 })
      .catch(() => {});
  }
}

const SEEDED_STATE = 'pass1-seeded';
const ONLY = (process.env.VOX_TOUR_ONLY ?? '')
  .split(',')
  .map((id) => id.trim())
  .filter(Boolean);
const SELECTED_SHOTS = ONLY.length ? MANIFEST.shots.filter((s) => ONLY.includes(s.id)) : MANIFEST.shots;
const SELECTED_CAPTURES = SELECTED_SHOTS.reduce((n, s) => n + s.themes.length, 0);

test.use({
  viewport: MANIFEST.capture.viewport,
  deviceScaleFactor: MANIFEST.capture.dpr,
  launchOptions: {
    args: ['--disable-partial-raster', '--force-color-profile=srgb'],
  },
});

test.describe('Phase 646 — manifest-driven 2880x1800 Live Vox Axis Capture & Pass-1/Pass-2 CV Repair Pair', () => {
  test.skip(!RUN_TOUR, 'set VOX_TOUR_CAPTURE=1 to capture fresh GUI tour screenshots');

  // Masters land at `{OUT_DIR}/{id}-{theme}.png`; `encode-axis-tour.mjs [--only <id>]` encodes them.
  test('captures every manifest shot (VOX_TOUR_ONLY=id,id limits the set)', async ({ page }) => {
    test.setTimeout(Math.max(900_000, SELECTED_CAPTURES * 30_000));
    mkdirSync(OUT_DIR, { recursive: true });

    const shotIds = MANIFEST.shots.map((s) => s.id);
    expect(
      MANIFEST.shots.filter((s) => !choreographyFor(s)).map((s) => s.id),
      'manifest shots[] with no SHOT_CHOREOGRAPHY entry and a non-default state (only `default` shots get genericSurface)',
    ).toEqual([]);
    expect(
      Object.keys(SHOT_CHOREOGRAPHY).filter((id) => !shotIds.includes(id)),
      'SHOT_CHOREOGRAPHY entries with no manifest shot',
    ).toEqual([]);
    expect(
      ONLY.filter((id) => !shotIds.includes(id)),
      'VOX_TOUR_ONLY ids that are not manifest shots',
    ).toEqual([]);

    await page.setViewportSize(MANIFEST.capture.viewport);
    await addRichMockInitScript(page, 'gamify');
    await page.addInitScript(`(${installTourMockOverrides.toString()})();`);
    await page.goto('/#view=gamify');
    await page.waitForSelector('nav', { timeout: 20_000 });
    await settleThemeAndCanvasPlates(page, 'arcane');

    const results: Record<string, CaptureAuditRecord> = {};
    for (const shot of SELECTED_SHOTS) {
      await resetBetweenShots(page);
      await choreographyFor(shot)!(page);
      for (const theme of shot.themes) {
        const id = `${shot.id}-${theme}`;
        results[id] = await auditCapture(page, id, shot.view, GUI_THEME[theme]);
      }
      await settleThemeAndCanvasPlates(page, 'arcane');
    }

    // A filtered run merges into the existing report so the encoder's CV summary stays complete.
    const reportPath = join(OUT_DIR, 'cv-report.json');
    // The Pass-1 frame is deliberately defective (seeded), so it is not a CV-report record.
    const known = new Set(
      MANIFEST.shots
        .filter((s) => s.state !== SEEDED_STATE)
        .flatMap((s) => s.themes.map((t) => `${s.id}-${t}`)),
    );
    const prior: Record<string, CaptureAuditRecord> =
      ONLY.length && existsSync(reportPath) ? JSON.parse(readFileSync(reportPath, 'utf8')) : {};
    const merged = Object.fromEntries(
      Object.entries({ ...prior, ...results }).filter(([id]) => known.has(id)),
    );
    writeFileSync(reportPath, `${JSON.stringify(merged, null, 2)}\n`);

    // Authentic Pass-1 -> Pass-2 pair (`CAPTURE-02`): only when both frames were captured this run.
    const [pass1Light, pass1Dark] = [results['cv-flywheel-before-light'], results['cv-flywheel-before-dark']];
    const [pass2Light, pass2Dark] = [results['harness-health-light'], results['harness-health-dark']];
    if (pass1Light && pass1Dark && pass2Light && pass2Dark) {
      expect(
        pass1Light.axeViolations,
        'Pass-1 seeded frame must exhibit real Axe contrast violations',
      ).toBeGreaterThan(0);
      expect(
        pass1Light.clippedInteractiveCount,
        'Pass-1 seeded frame must exhibit real clipped filter plaques',
      ).toBeGreaterThan(0);
      expect(
        pass1Light.whitespaceWasteRatio,
        'Pass-1 seeded frame must exhibit real unframed lower whitespace waste',
      ).toBeGreaterThan(0.3);
      expect(pass2Light.axeViolations).toBe(0);
      expect(pass2Dark.axeViolations).toBe(0);
      expect(pass2Light.clippedInteractiveCount).toBe(0);
      expect(pass2Dark.clippedInteractiveCount).toBe(0);
      expect(pass2Light.weightedRubricScore - pass1Light.weightedRubricScore).toBeGreaterThanOrEqual(
        0.1,
      );

      const stage1Findings: CvStage1Finding[] = [
        {
          kind: 'dom-clip',
          code: 'vox/cv/toolbar-wrap-and-clip',
          selector: '[aria-label="Spoke category filters"]',
          message: `${pass1Light.clippedInteractiveCount} clipped 22px filter buttons (<38px floor) overflowing right bound`,
        },
        ...pass1Light.axeDetails.slice(0, 2).map((v) => ({
          kind: 'axe',
          code: `axe/${v.id}`,
          selector: v.targets[0] ?? 'main table td',
          message: `${v.help} (${pass1Light.axeViolations} serious AA contrast failures in run table)`,
        })),
        {
          kind: 'whitespace',
          code: 'vox/cv/unframed-whitespace',
          selector: '[data-slot="master-detail-workbench"]',
          message: `whitespaceWasteRatio=${pass1Light.whitespaceWasteRatio.toFixed(3)} (>0.25 cap); restore 58/42 Bento inspector`,
        },
      ];
      const stage1Serialized = serializeStage1RepairDigestJson({
        viewport: `${MANIFEST.capture.viewport.width}x${MANIFEST.capture.viewport.height}@${MANIFEST.capture.dpr}x`,
        theme: 'dual',
        overflow_x_px: pass1Light.scrollHostOverflowPx,
        empty_box_count: 1,
        contrast_failures: pass1Light.axeViolations,
        occlusion_count: pass1Light.clippedInteractiveCount,
        findings: stage1Findings,
      });
      expect(stage1Serialized.tokens).toBeLessThanOrEqual(250);

      // The Pass-2 frame IS the `harness-health` shot: no second copy of the same pixels.
      const hd = (id: string, theme: string, w: number) => `/assets/axis/hd/${id}-${theme}-${w}.webp`;
      const cvBeforeAfterMeasured = {
        schema_version: 1,
        surface_id: 'harness-health',
        title: 'Auto UI Visual Self-Repair — Live Pass-1 → Pass-2 Wipe',
        clutch_tier: 'balanced',
        stage1_cost_usd: 0,
        stage1_digest_tokens: stage1Serialized.tokens,
        stage1_token_budget: 250,
        captured_at: new Date().toISOString(),
        before: {
          pass: 1,
          label: `Pass 1 (${pass1Light.clippedInteractiveCount} Clipped Filters, ${pass1Light.axeViolations} AA Contrast Violations & ${(pass1Light.whitespaceWasteRatio * 100).toFixed(1)}% Empty Pane)`,
          score: Number(pass1Light.weightedRubricScore.toFixed(3)),
          dark_score: Number(pass1Dark.weightedRubricScore.toFixed(3)),
          whitespace_waste: Number(pass1Light.whitespaceWasteRatio.toFixed(3)),
          clipped_controls: pass1Light.clippedInteractiveCount,
          axe_violations: pass1Light.axeViolations,
          light_1280: hd('cv-flywheel-before', 'light', 1280),
          light_2560: hd('cv-flywheel-before', 'light', 2560),
          dark_1280: hd('cv-flywheel-before', 'dark', 1280),
          dark_2560: hd('cv-flywheel-before', 'dark', 2560),
        },
        after: {
          pass: 2,
          label: 'Pass 2 (VUV v2 Repaired · 0 Clips, 0 Axe Violations & 58/42 Bento Inspector)',
          score: Number(pass2Light.weightedRubricScore.toFixed(3)),
          dark_score: Number(pass2Dark.weightedRubricScore.toFixed(3)),
          whitespace_waste: Number(pass2Light.whitespaceWasteRatio.toFixed(3)),
          clipped_controls: pass2Light.clippedInteractiveCount,
          axe_violations: pass2Light.axeViolations,
          light_1280: hd('harness-health', 'light', 1280),
          light_2560: hd('harness-health', 'light', 2560),
          dark_1280: hd('harness-health', 'dark', 1280),
          dark_2560: hd('harness-health', 'dark', 2560),
        },
        stage1_digest: stage1Serialized.digest,
      };
      writeFileSync(
        join(OUT_DIR, 'cv-before-after-measured.json'),
        `${JSON.stringify(cvBeforeAfterMeasured, null, 2)}\n`,
      );
    }

    expect(Object.keys(results).length).toBe(SELECTED_CAPTURES);
    for (const [id, rec] of Object.entries(results).filter(([id]) => known.has(id))) {
      expect(
        rec.axeViolations,
        `${id} axeViolations: ${JSON.stringify(rec.axeDetails)}`,
      ).toBe(0);
      expect(rec.outerOverflowPx, `${id} outerOverflowPx`).toBe(0);
      expect(rec.skeletonCount, `${id} skeletonCount`).toBe(0);
    }
  });
});
