#!/usr/bin/env node
/**
 * Vox Test Health Census & CI Gate (`scripts/ci/test-health.mjs`)
 *
 * Classifies all Rust unit/integration tests, UI Vitest specs, and Playwright E2E specs
 * into the True Hourglass (50% Bottom / 20% Middle / 30% Top), grades suites 1–5,
 * tracks static-grep standalone binaries & determinism invariants, and computes the
 * 0–100 Composite Score.
 *
 * Usage:
 *   node scripts/ci/test-health.mjs --census
 *   node scripts/ci/test-health.mjs --json
 *   node scripts/ci/test-health.mjs --check
 */

import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '..', '..');

function parseArgs(argv) {
  const opts = {
    census: false,
    json: false,
    check: false,
    vitestJson: null,
    fastWallS: null,
    fullWallS: null,
    linesPct: null,
    minScore: null,
    uiV8Dir: null,
    uiCovSummary: null,
    minUiLines: null,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--census') opts.census = true;
    else if (a === '--json') opts.json = true;
    else if (a === '--check') opts.check = true;
    else if (a === '--vitest-json' && argv[i + 1]) opts.vitestJson = argv[++i];
    else if (a === '--fast-wall-s' && argv[i + 1]) opts.fastWallS = Number(argv[++i]);
    else if (a === '--full-wall-s' && argv[i + 1]) opts.fullWallS = Number(argv[++i]);
    else if (a === '--lines-pct' && argv[i + 1]) opts.linesPct = Number(argv[++i]);
    else if (a === '--min-score' && argv[i + 1]) opts.minScore = Number(argv[++i]);
    else if (a === '--ui-v8-dir' && argv[i + 1]) opts.uiV8Dir = argv[++i];
    else if (a === '--ui-cov-summary' && argv[i + 1]) opts.uiCovSummary = argv[++i];
    else if (a === '--min-ui-lines' && argv[i + 1]) opts.minUiLines = Number(argv[++i]);
  }
  if (!opts.census && !opts.json && !opts.check) opts.census = true;
  return opts;
}

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (
      entry.name === 'node_modules' ||
      entry.name === 'dist' ||
      entry.name === 'target' ||
      entry.name === '.git'
    ) {
      continue;
    }
    const p = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(p, out);
    else if (entry.isFile()) out.push(p);
  }
  return out;
}

function rel(p) {
  return path.relative(REPO_ROOT, p).replace(/\\/g, '/');
}

function round1(n) {
  return Math.round(n * 10) / 10;
}

function clamp(v, lo, hi) {
  return Math.max(lo, Math.min(hi, v));
}

function readSafe(p) {
  try {
    return fs.readFileSync(p, 'utf8');
  } catch {
    return '';
  }
}

function countRustTests(txt) {
  const attrMatches = txt.match(/#\[(?:[\w:]+::)?test(?:\s*\([^\]]*\))?\]/g) || [];
  const proptestMatches = txt.match(/\bproptest!\s*\{/g) || [];
  // Count fn inside proptest! if not annotated #[test]
  let extraProps = 0;
  for (const m of txt.matchAll(/proptest!\s*\{([\s\S]*?)^\}/gm)) {
    const fns = (m[1].match(/\bfn\s+\w+\s*\(/g) || []).length;
    extraProps += fns;
  }
  return attrMatches.length + (extraProps > 0 ? extraProps : proptestMatches.length);
}

function isPureStaticGrepRust(txt, relPath) {
  // Contract-pinned tests that also exercise crate logic (clap/regex/command_catalog) are NOT pure static grep
  if (
    relPath.endsWith('/ci_workflow_contract.rs') ||
    relPath.endsWith('/command_catalog_paths_baseline.rs') ||
    relPath.endsWith('/vox_cli_root_parsing.rs') ||
    relPath.endsWith('/gui_tauri_prereqs.rs')
  ) {
    return false;
  }
  const hasIncludeOrRead = /include_str!|read_to_string|read_utf8_path_capped/.test(txt);
  if (!hasIncludeOrRead) return false;
  const hasRuntimeDomain =
    /\b(vox_diagram|vox_compiler|vox_codegen|vox_db|vox_orchestrator|vox_orchestrator_mcp|vox_eval|vox_corpus|vox_populi|vox_search|vox_workflow_runtime|vox_actor_runtime|vox_cli::commands|vox_cli::frontend|vox_cli_ci|vox_cli_core|vox_grammar_export|vox_code_audit|vox_publisher|vox_scientia|vox_doc_pipeline|vox_kb_facets|vox_config|vox_orchestrator_queue|vox_arch_check|vox_plugin_host|vox_speech|vox_integration_tests)::|Command::new|tokio::|async fn |TempDir|tempdir\(|fs::write\(|proptest!|insta::assert/.test(
      txt,
    );
  return !hasRuntimeDomain;
}

function classifyRustIntegrationFile(txt, crateName, relPath) {
  if (isPureStaticGrepRust(txt, relPath)) {
    return 'static_grep';
  }
  const hasCliOrMcpOrE2e =
    crateName === 'vox-integration-tests' ||
    crateName === 'vox-cli' ||
    crateName === 'vox-cli-tests' ||
    crateName === 'vox-orchestrator-mcp' ||
    crateName === 'vox-audit' ||
    crateName === 'vox-gui' ||
    /\bCommand::new\b|e2e|golden_behavioral|golden_differential|@require|@ensure/.test(txt);
  if (hasCliOrMcpOrE2e) return 'Top';

  const hasMiddleSignals =
    crateName === 'vox-db' ||
    crateName === 'vox-orchestrator' ||
    crateName === 'vox-workflow-runtime' ||
    crateName === 'vox-search' ||
    crateName === 'vox-populi' ||
    crateName === 'vox-publisher' ||
    crateName === 'vox-corpus' ||
    crateName === 'vox-eval' ||
    crateName === 'vox-actor-runtime' ||
    crateName === 'vox-cargo-shim' ||
    crateName === 'vox-doc-pipeline' ||
    /\b(VoxDb|Sqlite|Turso|TempDir|tempdir|tokio::|async fn |wiremock|TcpListener|std::fs::write|std::fs::create_dir)\b/.test(
      txt,
    );
  if (hasMiddleSignals) return 'Middle';

  // Pure unit/AST/math tests living inside tests/*.rs
  return 'Bottom';
}

function gradeRustSrcFile(txt, testCount) {
  const asserts = (txt.match(/\b(?:assert\w*|prop_assert\w*)\s*!\s*\(|should_panic/g) || []).length;
  const ignored = (txt.match(/^\s*#\[ignore/gm) || []).length;
  if (testCount === 0 || (asserts === 0 && !/\.unwrap\(\)|\.expect\(/.test(txt)) || (ignored >= testCount && testCount > 0)) return 1;
  const hasProptestOrGolden = /\bproptest!\b|\binsta::assert|\bquickcheck\b|@require|@ensure/.test(txt);
  const hasEdge =
    /\b(err|Err|is_err|unwrap_err|should_panic|invalid|empty|missing|fail|reject|deny|forbid|unknown|bad_|timeout|overflow|boundary)\b/i.test(
      txt,
    );
  if (hasProptestOrGolden && hasEdge) return 5;
  if (hasEdge && (asserts >= testCount || /\.expect\(/.test(txt))) return 4;
  return 3;
}

function gradeRustIntegFile(txt, testCount, tier) {
  const asserts = (txt.match(/\b(?:assert\w*|prop_assert\w*)\s*!\s*\(|should_panic/g) || []).length;
  const ignored = (txt.match(/^\s*#\[ignore/gm) || []).length;
  if (tier === 'static_grep') return 2;
  if (testCount === 0 || (asserts === 0 && !/\.unwrap\(\)|\.expect\(/.test(txt)) || (ignored >= testCount && testCount > 0)) {
    return 1;
  }
  const hasProptestOrGolden = /\bproptest!\b|\binsta::assert|golden|@require|@ensure/.test(txt);
  const hasEdge =
    /\b(err|Err|is_err|unwrap_err|should_panic|invalid|empty|missing|fail|reject|deny|forbid|unknown|bad_|timeout|overflow|boundary|negative_control)\b/i.test(
      txt,
    );
  // Hourglass mismatch: pure math/unit test compiled as standalone integration binary
  if (tier === 'Bottom') return 3;
  if (hasProptestOrGolden && hasEdge) return 5;
  if (hasEdge && (asserts >= testCount || /\.expect\(/.test(txt))) return 4;
  return 3;
}

function classifyUiTestFile(txt, relPath) {
  const isReexport = txt.trim().split('\n').length <= 3 && /export\s+\*/.test(txt);
  const cases = (txt.match(/\b(?:it|test)(?:\.(?:each|skip|only))?\s*\(/g) || []).length;
  const asserts = (txt.match(/\b(?:expect|assert)\s*\(/g) || []).length;
  const mocks = (txt.match(/\bvi\.(?:mock|fn|spyOn)\b/g) || []).length;
  const weakAsserts = (
    txt.match(
      /\.toBeDefined\s*\(|\.toMatchSnapshot\s*\(|expect\s*\(\s*(?:container|wrapper|result\.current)\s*\)\s*\.toBeTruthy\s*\(/g,
    ) || []
  ).length;
  const hasInteraction = /\b(userEvent|fireEvent|waitFor|act|dispatchEvent)\b/.test(txt);
  const hasEdge = /\b(error|err|reject|fail|empty|invalid|missing|disabled|throw|denied|refus|fallback|404|500)\b/i.test(
    txt,
  );
  const hasContract = /@require|@ensure|toHaveNoViolations|axe|contract|schema|golden/i.test(txt);
  const isStoreOrRouteInteg =
    relPath.includes('/e2e/real-backend/') ||
    (/\b(use\w*Store|createStore|QueryClient|MemoryRouter|RouterProvider)\b/.test(txt) &&
      /\brender\s*\(/.test(txt));
  const isContractTop =
    relPath.includes('/e2e/real-backend/') ||
    (hasContract && (hasInteraction || /\brender\s*\(/.test(txt)));

  const tier = isContractTop ? 'Top' : isStoreOrRouteInteg ? 'Middle' : 'Bottom';

  let rating = 4;
  if (isReexport || cases === 0 || asserts === 0) {
    rating = 1;
  } else if (
    (asserts > 0 && weakAsserts / asserts >= 0.65 && !hasInteraction) ||
    (cases <= 1 && !hasInteraction && weakAsserts >= 1 && txt.split('\n').length <= 35)
  ) {
    rating = 2;
  } else if (mocks >= 5 || !hasEdge) {
    rating = 3;
  } else if (hasContract && hasEdge && mocks < 5) {
    rating = 5;
  } else {
    rating = 4;
  }

  return { tier, rating, cases, asserts, mocks, weakAsserts, isReexport };
}

function classifyPlaywrightSpec(txt, relPath) {
  const cases = (txt.match(/\btest\s*\(/g) || []).length;
  const asserts = (txt.match(/\bexpect\s*\(/g) || []).length;
  const sleeps = (txt.match(/\bwaitForTimeout\s*\(|networkidle/g) || []).length;
  const isReview = relPath.includes('/e2e/review/') || /@review-capture/.test(txt);
  const hasA11yOrContract = /AxeBuilder|@require|@ensure|toHaveAccessible|role=|aria-/i.test(txt);
  let rating = 4;
  if (cases === 0 || asserts === 0) rating = 1;
  else if (sleeps > 0) rating = 3;
  else if (hasA11yOrContract) rating = 5;
  return { tier: 'Top', rating, cases, asserts, sleeps, isReview };
}

function extractTomlProfile(toml, profileName) {
  const escaped = profileName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`^\\[profile\\.${escaped}\\][^\\S\\n]*\\n([\\s\\S]*?)(?=^\\[(?!\\[)|$(?![\\s\\S]))`, 'm');
  const m = toml.match(re);
  return m ? m[1] : '';
}

function extractYamlJob(yml, jobName) {
  const escaped = jobName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`^  ${escaped}:[^\\S\\n]*\\n([\\s\\S]*?)(?=^  [a-zA-Z0-9_-]+:|$(?![\\s\\S]))`, 'm');
  const m = yml.match(re);
  return m ? m[1] : '';
}

function scanConfigInvariants() {
  const nextestPath = path.join(REPO_ROOT, '.config', 'nextest.toml');
  const ciYmlPath = path.join(REPO_ROOT, '.github', 'workflows', 'ci.yml');
  const vitestCfgPath = path.join(REPO_ROOT, 'crates', 'vox-gui', 'ui', 'vitest.config.ts');
  const pwCfgPath = path.join(REPO_ROOT, 'crates', 'vox-gui', 'ui', 'playwright.config.ts');
  const covGatesPath = path.join(REPO_ROOT, '.config', 'coverage-gates.toml');

  const nextest = readSafe(nextestPath);
  const ciYml = readSafe(ciYmlPath);
  const vitestCfg = readSafe(vitestCfgPath);
  const pwCfg = readSafe(pwCfgPath);
  const covGates = readSafe(covGatesPath);

  const ciSection = extractTomlProfile(nextest, 'ci');
  const ciGateSection = extractTomlProfile(nextest, 'ci-gate');
  const nextestRetriesZero =
    /\bretries\s*=\s*0\b/.test(ciSection) && /\bretries\s*=\s*0\b/.test(ciGateSection);
  const vitestRetriesZero = /\bretry\s*:\s*0\b|\bretries\s*:\s*0\b/.test(vitestCfg);
  const pwRetriesZero = /\bretries\s*:\s*0\b/.test(pwCfg) && !/retries:\s*process\.env\.CI\s*\?\s*[1-9]/.test(pwCfg);

  const quarantineMatch = ciGateSection.match(/default-filter\s*=\s*'''([\s\S]*?)'''/);
  const defaultFilter = quarantineMatch ? quarantineMatch[1] : '';
  const goldenQuarantined = /golden_behavioral_gate/.test(defaultFilter);
  const otherQuarantined = goldenQuarantined ? 1 : 0;

  const deadProxyNextest = /HTTPS_PROXY\s*=\s*"?http:\/\/127\.0\.0\.1:9"?/.test(nextest);
  const linuxJob = extractYamlJob(ciYml, 'linux');
  const testsJob = extractYamlJob(ciYml, 'tests');
  const uiJob = extractYamlJob(ciYml, 'ui');
  const hasDeadProxy = (txt) => /HTTPS_PROXY[:=]\s*"?http:\/\/127\.0\.0\.1:9"?/.test(txt);
  const deadProxyCi = hasDeadProxy(linuxJob) && hasDeadProxy(testsJob) && hasDeadProxy(uiJob);
  const deadProxyVitest = /127\.0\.0\.1:9/.test(vitestCfg);

  const sharedVoxArtifact =
    ciYml.includes('upload-artifact') &&
    ciYml.includes('vox') &&
    ciYml.includes('download-artifact');

  const ciRunsTestHealth = /test-health\.mjs\s+--check/.test(linuxJob) && /test-health\.mjs\s+--check/.test(uiJob);
  const ciRunsScopeHookTests = /test-scope-hook\.test\.mjs/.test(linuxJob) && fs.existsSync(path.join(REPO_ROOT, 'scripts', 'ci', 'test-scope-hook.mjs'));
  const ciHasMergeQueueOrPush = /\b(merge_group|push)\b/.test(ciYml);
  const ciHasUiCoverageFloor =
    ((/--coverage\b/.test(uiJob) && /--min-ui-lines\b/.test(uiJob)) || /NODE_V8_COVERAGE/.test(uiJob)) &&
    /coverage\s*:/.test(vitestCfg) &&
    /thresholds\s*:/.test(vitestCfg);
  const hasCoverageInclude = /include\s*:\s*\[[^\]]*src\//.test(vitestCfg);

  // Check coverage-gates.toml baseline
  const baselineCovMatch = covGates.match(/workspace_min_lines_percent\s*=\s*([0-9.]+)/);
  const configuredRustFloor = baselineCovMatch ? Number(baselineCovMatch[1]) : 0;

  return {
    nextestRetriesZero,
    vitestRetriesZero,
    pwRetriesZero,
    goldenQuarantined,
    quarantinedGateTests: otherQuarantined,
    deadProxyNextest,
    deadProxyCi,
    deadProxyVitest,
    sharedVoxArtifact,
    ciRunsTestHealth,
    ciRunsScopeHookTests,
    ciHasMergeQueueOrPush,
    ciHasUiCoverageFloor,
    hasCoverageInclude,
    configuredRustFloor,
  };
}

function measureUiV8Coverage(dir, summaryFile = null) {
  const candidates = [];
  if (summaryFile) candidates.push(summaryFile);
  if (dir && fs.existsSync(dir)) {
    const stat = fs.statSync(dir);
    if (stat.isFile()) candidates.push(dir);
    else if (stat.isDirectory()) candidates.push(path.join(dir, 'coverage-summary.json'));
  }
  for (const cand of candidates) {
    if (!cand || !fs.existsSync(cand)) continue;
    try {
      const parsed = JSON.parse(readSafe(cand));
      const pct = parsed?.total?.lines?.pct;
      if (typeof pct === 'number' && Number.isFinite(pct)) {
        return round1(pct);
      }
    } catch {
      // fall through to next candidate
    }
  }
  if (!dir || !fs.existsSync(dir) || !fs.statSync(dir).isDirectory()) return null;
  // Fallback for raw V8 inspector JSON files when coverage-summary.json is absent.
  const fileFuncs = new Map();
  const lengths = new Map();
  for (const name of fs.readdirSync(dir)) {
    if (!name.endsWith('.json')) continue;
    let data;
    try {
      data = JSON.parse(readSafe(path.join(dir, name)));
    } catch {
      continue;
    }
    for (const entry of data.result || []) {
      const url = entry.url || '';
      if (
        !url.includes('/crates/vox-gui/ui/src/') ||
        /\.(test|spec)\.(ts|tsx)$/.test(url) ||
        url.includes('test-setup.ts')
      ) {
        continue;
      }
      let maxEnd = lengths.get(url) || 0;
      const list = fileFuncs.get(url) || [];
      for (const fn of entry.functions || []) {
        for (const r of fn.ranges || []) {
          if (r.endOffset > maxEnd) maxEnd = r.endOffset;
          list.push(r);
        }
      }
      lengths.set(url, maxEnd);
      fileFuncs.set(url, list);
    }
  }
  let totalBytes = 0;
  let coveredBytes = 0;
  for (const [url, len] of lengths.entries()) {
    if (len <= 0 || len > 5_000_000) continue;
    const hit = new Uint8Array(len);
    const ranges = (fileFuncs.get(url) || []).sort(
      (a, b) => (b.endOffset - b.startOffset) - (a.endOffset - a.startOffset),
    );
    for (const r of ranges) {
      const cs = Math.max(0, r.startOffset);
      const ce = Math.min(len, r.endOffset);
      const v = r.count > 0 ? 1 : 0;
      hit.fill(v, cs, ce);
    }
    totalBytes += len;
    let cov = 0;
    for (let i = 0; i < len; i++) cov += hit[i];
    coveredBytes += cov;
  }
  return totalBytes > 0 ? round1((100 * coveredBytes) / totalBytes) : null;
}

function buildCensus(opts) {
  const cratesDir = path.join(REPO_ROOT, 'crates');
  const crates = fs
    .readdirSync(cratesDir)
    .filter((c) => fs.statSync(path.join(cratesDir, c)).isDirectory())
    .sort();

  const suites = []; // every graded file/module unit
  const perCrate = {};
  let rustSrcCases = 0;
  let rustSrcFiles = 0;
  let rustStandaloneBinaries = 0;
  let rustConsolidatedBinaries = 0;
  let rustStaticGrepStandalone = 0;
  let rustTestsCases = 0;
  let consolidatedCrates = 0;

  for (const c of crates) {
    perCrate[c] = {
      srcFiles: 0,
      srcCases: 0,
      standaloneBinaries: 0,
      consolidatedBinaries: 0,
      staticGrepStandalone: 0,
      integCases: 0,
    };
    const srcFiles = walk(path.join(cratesDir, c, 'src')).filter((f) => f.endsWith('.rs'));
    for (const f of srcFiles) {
      const txt = readSafe(f);
      const count = countRustTests(txt);
      if (count > 0) {
        rustSrcFiles++;
        rustSrcCases += count;
        perCrate[c].srcFiles++;
        perCrate[c].srcCases += count;
        suites.push({
          id: rel(f),
          kind: 'rust-unit',
          crate: c,
          tier: 'Bottom',
          cases: count,
          rating: gradeRustSrcFile(txt, count),
          standaloneBinary: false,
        });
      }
    }

    const testsDir = path.join(cratesDir, c, 'tests');
    if (fs.existsSync(testsDir) && fs.statSync(testsDir).isDirectory()) {
      const entries = fs.readdirSync(testsDir, { withFileTypes: true });
      for (const e of entries) {
        if (e.isFile() && e.name.endsWith('.rs')) {
          const p = path.join(testsDir, e.name);
          const txt = readSafe(p);
          const count = countRustTests(txt);
          const r = rel(p);
          const isConsolidatedStatic = e.name === 'static_contracts.rs';
          const tier = isConsolidatedStatic
            ? 'static_grep'
            : classifyRustIntegrationFile(txt, c, r);
          const rating = gradeRustIntegFile(txt, count, tier);
          if (!isConsolidatedStatic) {
            rustStandaloneBinaries++;
            perCrate[c].standaloneBinaries++;
          } else {
            rustConsolidatedBinaries++;
            perCrate[c].consolidatedBinaries++;
          }
          if (tier === 'static_grep' && !isConsolidatedStatic) {
            rustStaticGrepStandalone++;
            perCrate[c].staticGrepStandalone++;
          }
          rustTestsCases += count;
          perCrate[c].integCases += count;
          suites.push({
            id: r,
            kind: 'rust-tests',
            crate: c,
            tier,
            cases: count,
            rating,
            standaloneBinary: !isConsolidatedStatic,
          });
        } else if (e.isDirectory()) {
          const mainRs = path.join(testsDir, e.name, 'main.rs');
          if (fs.existsSync(mainRs)) {
            rustConsolidatedBinaries++;
            consolidatedCrates++;
            perCrate[c].consolidatedBinaries++;
            const subRs = walk(path.join(testsDir, e.name)).filter(
              (f) =>
                f.endsWith('.rs') &&
                path.basename(f) !== 'main.rs' &&
                path.basename(f) !== 'mod.rs' &&
                !f.includes('/fixtures/') &&
                !f.includes('/helpers/') &&
                !f.includes('/common/') &&
                !f.includes('/snapshots/'),
            );
            for (const f of subRs) {
              const txt = readSafe(f);
              const count = countRustTests(txt);
              if (count === 0) continue; // helper module inside integration binary
              const r = rel(f);
              const tier = e.name === 'static_contracts' ? 'static_grep' : classifyRustIntegrationFile(txt, c, r);
              const rating = gradeRustIntegFile(txt, count, tier);
              rustTestsCases += count;
              perCrate[c].integCases += count;
              suites.push({
                id: r,
                kind: 'rust-tests-mod',
                crate: c,
                tier,
                cases: count,
                rating,
                standaloneBinary: false,
              });
            }
          }
        }
      }
    }
  }

  // UI Vitest files
  const uiSrcTests = walk(path.join(REPO_ROOT, 'crates/vox-gui/ui/src')).filter((f) =>
    /\.(test|spec)\.(ts|tsx)$/.test(f),
  );
  const uiE2eUnitTests = [
    ...walk(path.join(REPO_ROOT, 'crates/vox-gui/ui/e2e/lib')),
    ...walk(path.join(REPO_ROOT, 'crates/vox-gui/ui/e2e/review')),
    ...walk(path.join(REPO_ROOT, 'crates/vox-gui/ui/e2e/real-backend')),
  ].filter((f) => /\.test\.ts$/.test(f));

  let vitestRuntimeMap = null;
  if (opts.vitestJson && fs.existsSync(opts.vitestJson)) {
    const vj = JSON.parse(readSafe(opts.vitestJson));
    vitestRuntimeMap = new Map();
    for (const tr of vj.testResults || []) {
      vitestRuntimeMap.set(rel(tr.name), {
        cases: (tr.assertionResults || []).length,
        durationMs: Math.max(0, (tr.endTime || 0) - (tr.startTime || 0)),
      });
    }
  }

  let uiFilesCount = 0;
  let uiCasesCount = 0;
  for (const f of [...uiSrcTests, ...uiE2eUnitTests]) {
    const txt = readSafe(f);
    const r = rel(f);
    const info = classifyUiTestFile(txt, r);
    const rt = vitestRuntimeMap?.get(r);
    const cases = rt ? rt.cases : info.cases;
    uiFilesCount++;
    uiCasesCount += cases;
    suites.push({
      id: r,
      kind: 'ui-vitest',
      crate: 'vox-gui-ui',
      tier: info.tier,
      cases,
      rating: info.rating,
      mocks: info.mocks,
      weakAsserts: info.weakAsserts,
      isReexport: info.isReexport,
      durationMs: rt?.durationMs ?? null,
    });
  }

  // Playwright E2E specs
  const pwSpecs = walk(path.join(REPO_ROOT, 'crates/vox-gui/ui/e2e')).filter((f) => f.endsWith('.spec.ts'));
  let pwGateSpecs = 0;
  let pwGateCases = 0;
  let pwReviewSpecs = 0;
  let pwGateSleeps = 0;
  let pwTotalSleeps = 0;
  for (const f of pwSpecs) {
    const txt = readSafe(f);
    const r = rel(f);
    const info = classifyPlaywrightSpec(txt, r);
    pwTotalSleeps += info.sleeps;
    if (info.isReview) {
      pwReviewSpecs++;
    } else {
      pwGateSpecs++;
      pwGateCases += info.cases;
      pwGateSleeps += info.sleeps;
    }
    suites.push({
      id: r,
      kind: info.isReview ? 'playwright-review' : 'playwright-gate',
      crate: 'vox-gui-ui',
      tier: info.tier,
      cases: info.cases,
      rating: info.rating,
      sleeps: info.sleeps,
    });
  }

  // Hourglass tally (active runtime units, excluding static_grep)
  const fileCounts = { Bottom: 0, Middle: 0, Top: 0 };
  const caseCounts = { Bottom: 0, Middle: 0, Top: 0 };
  for (const s of suites) {
    if (s.tier === 'static_grep') continue;
    fileCounts[s.tier] = (fileCounts[s.tier] || 0) + 1;
    caseCounts[s.tier] = (caseCounts[s.tier] || 0) + s.cases;
  }

  const totalFilesActive = fileCounts.Bottom + fileCounts.Middle + fileCounts.Top;
  const totalCasesActive = caseCounts.Bottom + caseCounts.Middle + caseCounts.Top;

  const pct = (part, total) => (total > 0 ? round1((100 * part) / total) : 0);
  const filePct = {
    Bottom: pct(fileCounts.Bottom, totalFilesActive),
    Middle: pct(fileCounts.Middle, totalFilesActive),
    Top: pct(fileCounts.Top, totalFilesActive),
  };
  const casePct = {
    Bottom: pct(caseCounts.Bottom, totalCasesActive),
    Middle: pct(caseCounts.Middle, totalCasesActive),
    Top: pct(caseCounts.Top, totalCasesActive),
  };

  // Quality 1-5 distribution
  const ratingHist = { 1: 0, 2: 0, 3: 0, 4: 0, 5: 0 };
  let ratingSum = 0;
  for (const s of suites) {
    ratingHist[s.rating] = (ratingHist[s.rating] || 0) + 1;
    ratingSum += s.rating;
  }
  const meanRating = suites.length > 0 ? round1(ratingSum / suites.length) : 1;

  // Config invariants
  const cfg = scanConfigInvariants();

  // Score components (exact formula from v9.10 spec)
  const B = casePct.Bottom;
  const M = casePct.Middle;
  const T = casePct.Top;
  const hourglassBase = 25 * Math.max(0, 1 - (Math.abs(B - 50) + Math.abs(M - 20) + Math.abs(T - 30)) / 100);
  const hourglassPenalty = Math.min(10, 0.5 * rustStaticGrepStandalone);
  const hourglassScore = Math.max(0, round1(hourglassBase - hourglassPenalty));

  const qualityScore = round1((25 * (meanRating - 1)) / 4);

  const fastWallS = opts.fastWallS ?? null;
  const fullWallS = opts.fullWallS ?? null;
  const fastSpeedPts =
    fastWallS === null ? 0 : fastWallS <= 15 ? 8 : round1(8 * clamp((90 - fastWallS) / (90 - 15), 0, 1));
  const fullSpeedPts =
    fullWallS === null ? 0 : fullWallS <= 90 ? 6 : round1(6 * clamp((600 - fullWallS) / (600 - 90), 0, 1));
  const consolidatedArchPts = consolidatedCrates >= 5 && rustStandaloneBinaries <= 250 ? 2 : 0;
  const zeroStaticGrepPts = rustStaticGrepStandalone === 0 ? 2 : 0;
  const sharedArtifactPts = cfg.sharedVoxArtifact ? 2 : 0;
  const speedScore = round1(
    fastSpeedPts + fullSpeedPts + consolidatedArchPts + zeroStaticGrepPts + sharedArtifactPts,
  );

  // Coverage
  const uiV8Pct = measureUiV8Coverage(opts.uiV8Dir, opts.uiCovSummary);
  const linesPct = opts.linesPct ?? uiV8Pct ?? cfg.configuredRustFloor;
  const covLinePts = round1(10 * Math.min(1, linesPct / 70));
  const covFloorPts = cfg.ciHasUiCoverageFloor && cfg.configuredRustFloor >= 50 ? 3 : 0;
  const covIncludePts = cfg.ciHasUiCoverageFloor && cfg.hasCoverageInclude ? 2 : 0;
  const coverageScore = round1(covLinePts + covFloorPts + covIncludePts);

  // Determinism
  const detRetries = cfg.nextestRetriesZero && cfg.vitestRetriesZero && cfg.pwRetriesZero ? 3 : 0;
  const detQuarantine = !cfg.goldenQuarantined && cfg.quarantinedGateTests === 0 ? 3 : 0;
  const detSleeps = pwGateSleeps === 0 ? 3 : 0;
  const detProxy = cfg.deadProxyNextest && cfg.deadProxyCi && cfg.deadProxyVitest ? 3 : 0;
  const detGate = cfg.ciRunsTestHealth && cfg.ciHasMergeQueueOrPush ? 3 : 0;
  const determinismScore = detRetries + detQuarantine + detSleeps + detProxy + detGate;

  const compositeScore = round1(
    hourglassScore + qualityScore + speedScore + coverageScore + determinismScore,
  );

  // Top rankings
  const topBinaryCrates = Object.entries(perCrate)
    .map(([crate, d]) => ({ crate, ...d }))
    .sort((a, b) => b.standaloneBinaries - a.standaloneBinaries)
    .slice(0, 15);

  const topStaticGrepFiles = suites
    .filter((s) => s.tier === 'static_grep' && s.standaloneBinary)
    .map((s) => ({ id: s.id, crate: s.crate, cases: s.cases }));

  const topShallowUiFiles = suites
    .filter((s) => s.kind === 'ui-vitest' && s.rating <= 2)
    .map((s) => ({ id: s.id, rating: s.rating, cases: s.cases, mocks: s.mocks, isReexport: s.isReexport }));

  const topMockHeavyUiFiles = suites
    .filter((s) => s.kind === 'ui-vitest' && (s.mocks || 0) >= 5)
    .sort((a, b) => (b.mocks || 0) - (a.mocks || 0))
    .slice(0, 20)
    .map((s) => ({ id: s.id, rating: s.rating, cases: s.cases, mocks: s.mocks }));

  const topSleepyE2e = suites
    .filter((s) => s.kind === 'playwright-gate' && (s.sleeps || 0) > 0)
    .map((s) => ({ id: s.id, sleeps: s.sleeps, cases: s.cases }));

  return {
    generatedAt: new Date().toISOString(),
    inventory: {
      rustSrcFiles,
      rustSrcCases,
      rustStandaloneBinaries,
      rustConsolidatedBinaries,
      rustStaticGrepStandalone,
      rustTestsCases,
      consolidatedCrates,
      uiFilesCount,
      uiCasesCount,
      pwGateSpecs,
      pwGateCases,
      pwReviewSpecs,
      pwGateSleeps,
      pwTotalSleeps,
      totalSuites: suites.length,
    },
    hourglass: {
      fileCounts,
      filePct,
      caseCounts,
      casePct,
      targetPct: { Bottom: 50, Middle: 20, Top: 30 },
      staticGrepPenalty: hourglassPenalty,
    },
    quality: {
      meanRating,
      ratingHist,
    },
    timings: {
      fastWallS,
      fullWallS,
      linesPct,
      uiV8Pct,
    },
    configInvariants: cfg,
    score: {
      composite: compositeScore,
      hourglass: hourglassScore,
      quality: qualityScore,
      speed: speedScore,
      coverage: coverageScore,
      determinism: determinismScore,
      breakdown: {
        hourglassBase: round1(hourglassBase),
        hourglassPenalty,
        fastSpeedPts,
        fullSpeedPts,
        consolidatedArchPts,
        zeroStaticGrepPts,
        sharedArtifactPts,
        covLinePts,
        covFloorPts,
        covIncludePts,
        detRetries,
        detQuarantine,
        detSleeps,
        detProxy,
        detGate,
      },
    },
    rankings: {
      topBinaryCrates,
      topStaticGrepFiles,
      topShallowUiFiles,
      topMockHeavyUiFiles,
      topSleepyE2e,
    },
  };
}

function printCensus(report) {
  const { inventory: inv, hourglass: hg, quality: q, score: sc, configInvariants: cfg } = report;
  console.log('=== Vox Test Health Census (v9.10) ===');
  console.log(
    `Rust: ${inv.rustSrcCases} unit tests (${inv.rustSrcFiles} files) | ${inv.rustTestsCases} tests/ cases (${inv.rustStandaloneBinaries} standalone binaries, ${inv.rustConsolidatedBinaries} consolidated, ${inv.rustStaticGrepStandalone} static-grep standalone)`,
  );
  console.log(
    `UI:   ${inv.uiCasesCount} Vitest cases (${inv.uiFilesCount} files) | ${inv.pwGateCases} Playwright gate cases (${inv.pwGateSpecs} specs, ${inv.pwGateSleeps} sleep/networkidle calls)`,
  );
  console.log(
    `Hourglass (case-weighted): Bottom ${hg.casePct.Bottom}% / Middle ${hg.casePct.Middle}% / Top ${hg.casePct.Top}% (target 50/20/30)`,
  );
  console.log(
    `Hourglass (file-level):    Bottom ${hg.filePct.Bottom}% / Middle ${hg.filePct.Middle}% / Top ${hg.filePct.Top}%`,
  );
  console.log(
    `Quality (1–5): mean=${q.meanRating} | hist=${JSON.stringify(q.ratingHist)}`,
  );
  console.log(
    `Config: retries0(nextest=${cfg.nextestRetriesZero}, vitest=${cfg.vitestRetriesZero}, pw=${cfg.pwRetriesZero}) | unquarantined=${!cfg.goldenQuarantined} | deadProxy(nextest=${cfg.deadProxyNextest}, ci=${cfg.deadProxyCi}, vitest=${cfg.deadProxyVitest}) | sharedVox=${cfg.sharedVoxArtifact}`,
  );
  console.log(
    `Composite Score: ${sc.composite}/100 (Hourglass=${sc.hourglass}/25, Quality=${sc.quality}/25, Speed=${sc.speed}/20, Coverage=${sc.coverage}/15, Determinism=${sc.determinism}/15)`,
  );
  console.log('\nTop Binary-Count Crates:');
  for (const c of report.rankings.topBinaryCrates.slice(0, 10)) {
    console.log(
      `  ${c.crate.padEnd(26)} standalone=${String(c.standaloneBinaries).padStart(3)} consolidated=${c.consolidatedBinaries} staticGrep=${c.staticGrepStandalone}`,
    );
  }
  console.log(`\nShallow UI files (Rating <= 2): ${report.rankings.topShallowUiFiles.length}`);
  console.log(`Static-grep standalone binaries: ${report.rankings.topStaticGrepFiles.length}`);
  console.log(`Sleepy PR-gate Playwright specs: ${report.rankings.topSleepyE2e.length}`);
}

function runCheck(report, opts) {
  const failures = [];
  const cfg = report.configInvariants;

  if (!cfg.nextestRetriesZero) failures.push('.config/nextest.toml [profile.ci-gate] must set retries = 0');
  if (!cfg.vitestRetriesZero) failures.push('crates/vox-gui/ui/vitest.config.ts must set retry: 0');
  if (!cfg.pwRetriesZero) failures.push('crates/vox-gui/ui/playwright.config.ts must set retries: 0');
  if (cfg.goldenQuarantined) failures.push('.config/nextest.toml [profile.ci-gate] must not quarantine golden_behavioral_gate');
  if (!cfg.deadProxyNextest) failures.push('.config/nextest.toml must bake HTTPS_PROXY=http://127.0.0.1:9');
  if (!cfg.deadProxyCi) failures.push('.github/workflows/ci.yml must bake HTTPS_PROXY=http://127.0.0.1:9');
  if (!cfg.deadProxyVitest) failures.push('crates/vox-gui/ui/vitest.config.ts must bake HTTPS_PROXY=http://127.0.0.1:9');
  if (!cfg.ciRunsScopeHookTests) failures.push('.github/workflows/ci.yml linux job must run scripts/ci/test-scope-hook.test.mjs');
  if (report.inventory.rustStaticGrepStandalone > 0) {
    failures.push(
      `Found ${report.inventory.rustStaticGrepStandalone} standalone static-grep test binaries in crates/*/tests/ (consolidate into static_contracts.rs or vox-arch-check)`,
    );
  }
  if (report.inventory.pwGateSleeps > 0) {
    failures.push(`Found ${report.inventory.pwGateSleeps} waitForTimeout/networkidle calls in PR-gate Playwright specs`);
  }
  const zeroAssertUi = report.rankings.topShallowUiFiles.filter((f) => f.isReexport || f.cases === 0);
  if (zeroAssertUi.length > 0) {
    failures.push(`Found ${zeroAssertUi.length} zero-case/re-export UI test files: ${zeroAssertUi.map((x) => x.id).join(', ')}`);
  }
  if (opts.minScore !== null && report.score.composite < opts.minScore) {
    failures.push(`Composite score ${report.score.composite} is below minimum ${opts.minScore}`);
  }
  if (opts.minUiLines !== null) {
    if (report.timings.uiV8Pct === null) {
      failures.push(`--min-ui-lines=${opts.minUiLines} requested, but no UI coverage data found (--ui-v8-dir / --ui-cov-summary)`);
    } else if (report.timings.uiV8Pct < opts.minUiLines) {
      failures.push(`UI V8 coverage ${report.timings.uiV8Pct}% is below minimum ${opts.minUiLines}%`);
    }
  }

  if (failures.length > 0) {
    console.error('test-health --check FAILED:');
    for (const f of failures) console.error(`  - ${f}`);
    process.exit(1);
  }
  console.log(`test-health --check OK (composite=${report.score.composite}/100)`);
}

const opts = parseArgs(process.argv.slice(2));
const report = buildCensus(opts);
if (opts.json) {
  console.log(JSON.stringify(report, null, 2));
} else if (opts.census) {
  printCensus(report);
}
if (opts.check) {
  runCheck(report, opts);
}
