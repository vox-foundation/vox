#!/usr/bin/env node
/**
 * Axis overhaul Wave −1 / after CV baseline tool.
 *
 * --mode before  → freeze harness-critical static metrics
 * --mode after   → compare against a frozen baseline (exit 2 if missing)
 *
 * Canonical committed reports: contracts/reports/axis-overhaul/
 * Local work dir (gitignored): crates/vox-gui/ui/artifacts/axis-overhaul/
 */

import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const UI_ROOT = path.resolve(__dirname, "..");
const REPO_ROOT = path.resolve(UI_ROOT, "../../..");

/** @typedef {{ id: string, label: string, globs: string[] }} SurfaceDef */

/** Harness-critical surfaces for v12.0 Competitive Axis Harness. */
export const HARNESS_CRITICAL_SURFACES = /** @type {SurfaceDef[]} */ ([
  {
    id: "chat",
    label: "Chat",
    globs: [
      "src/components/surfaces/Chat/ChatSurface.tsx",
      "src/components/surfaces/Chat/ChatExecutionRail.tsx",
      "src/components/surfaces/Chat/PlanPanel.tsx",
    ],
  },
  {
    id: "tasks",
    label: "Tasks",
    globs: ["src/components/surfaces/Tasks/**/*.{ts,tsx}"],
  },
  {
    id: "sub-agents",
    label: "Sub-Agents",
    globs: ["src/components/surfaces/SubAgents/**/*.{ts,tsx}"],
  },
  {
    id: "flow",
    label: "Flow",
    globs: ["src/components/surfaces/Flow/**/*.{ts,tsx}"],
  },
  {
    id: "runs",
    label: "Runs",
    globs: ["src/components/surfaces/Runs/**/*.{ts,tsx}"],
  },
  {
    id: "needs-you",
    label: "Needs You",
    globs: ["src/components/surfaces/NeedsYou/**/*.{ts,tsx}"],
  },
  {
    id: "harness-health",
    label: "Harness Health",
    globs: ["src/components/surfaces/HarnessHealth/**/*.{ts,tsx}"],
  },
  {
    id: "harness-redirect",
    label: "Harness (redirect / river slot)",
    globs: [
      "src/components/surfaces/Harness/**/*.{ts,tsx}",
      "src/components/surfaces/**/HarnessRedirect*",
    ],
  },
  {
    id: "status-chrome",
    label: "Status chrome",
    globs: [
      "src/components/layout/Sidebar.tsx",
      "src/components/layout/BottomStatusBar*.tsx",
      "src/components/layout/BreadcrumbBar.tsx",
    ],
  },
]);

const JARGON = [
  "MENS",
  "Scientia",
  "Concilium",
  "Loquela",
  "Populi",
  "Socrates",
  "Oratio",
  "Mercatus",
  "Ludus",
  "Imperium",
];

/**
 * @param {string} dir
 * @param {(n: string) => boolean} pred
 * @returns {string[]}
 */
function walkFiles(dir, pred) {
  if (!fs.existsSync(dir)) return [];
  /** @type {string[]} */
  const out = [];
  const stack = [dir];
  while (stack.length) {
    const cur = stack.pop();
    if (!cur) continue;
    let ents;
    try {
      ents = fs.readdirSync(cur, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const ent of ents) {
      const p = path.join(cur, ent.name);
      if (ent.isDirectory()) {
        if (ent.name === "node_modules" || ent.name === "dist") continue;
        stack.push(p);
      } else if (ent.isFile() && pred(ent.name)) {
        out.push(p);
      }
    }
  }
  return out;
}

/**
 * Expand simple globs relative to UI_ROOT (supports ** and *).
 * @param {string} globRel
 * @returns {string[]}
 */
export function expandGlob(globRel) {
  const abs = path.join(UI_ROOT, globRel);
  if (!globRel.includes("*")) {
    return fs.existsSync(abs) ? [abs] : [];
  }
  // prefix before first *
  const star = globRel.indexOf("*");
  const prefixRel = globRel.slice(0, star).replace(/\/$/, "");
  const prefixAbs = path.join(UI_ROOT, prefixRel || ".");
  const remainder = globRel.slice(star); // e.g. **/*.{ts,tsx} or *.tsx
  const wantExt = /\.tsx?$/;
  const files = walkFiles(prefixAbs, (n) => wantExt.test(n));
  // If pattern is **/X filter by basename match when specific
  if (remainder.includes("HarnessRedirect")) {
    return files.filter((f) => path.basename(f).includes("HarnessRedirect"));
  }
  if (remainder.includes("BottomStatusBar")) {
    return files.filter((f) => path.basename(f).startsWith("BottomStatusBar"));
  }
  return files;
}

/**
 * @param {string} content
 */
export function measureSource(content) {
  const buttonish =
    (content.match(/<button\b/g) || []).length +
    (content.match(/\bButton\b/g) || []).length +
    (content.match(/\bonClick\s*=/g) || []).length;
  const deadHandlers =
    (content.match(/\(\)\s*=>\s*\{\s*\}/g) || []).length +
    (content.match(/\?\?\s*\(\(\)\s*=>\s*\{\s*\}\)/g) || []).length;
  /** @type {Record<string, number>} */
  const jargonHits = {};
  let jargonTotal = 0;
  for (const j of JARGON) {
    const re = new RegExp(`\\b${j}\\b`, "g");
    const n = (content.match(re) || []).length;
    if (n) jargonHits[j] = n;
    jargonTotal += n;
  }
  return { buttonish, deadHandlers, jargonHits, jargonTotal };
}

/**
 * @param {SurfaceDef} surface
 */
export function scanSurface(surface) {
  /** @type {string[]} */
  const files = [];
  for (const g of surface.globs) {
    for (const f of expandGlob(g)) {
      if (!files.includes(f)) files.push(f);
    }
  }
  files.sort();
  let buttonish = 0;
  let deadHandlers = 0;
  let jargonTotal = 0;
  /** @type {Record<string, number>} */
  const jargonHits = {};
  /** @type {{ path: string, sha256: string, bytes: number }[]} */
  const fileMeta = [];
  for (const f of files) {
    const buf = fs.readFileSync(f);
    const content = buf.toString("utf8");
    const m = measureSource(content);
    buttonish += m.buttonish;
    deadHandlers += m.deadHandlers;
    jargonTotal += m.jargonTotal;
    for (const [k, v] of Object.entries(m.jargonHits)) {
      jargonHits[k] = (jargonHits[k] || 0) + v;
    }
    fileMeta.push({
      path: path.relative(UI_ROOT, f).replace(/\\/g, "/"),
      sha256: crypto.createHash("sha256").update(buf).digest("hex"),
      bytes: buf.length,
    });
  }
  // composite: lower button/jargon/dead is "better" later; baseline stores raw
  const compositeCode =
    100 -
    Math.min(40, buttonish * 0.5) -
    Math.min(30, jargonTotal * 0.3) -
    Math.min(30, deadHandlers * 5);
  return {
    id: surface.id,
    label: surface.label,
    filesFound: files.length,
    files: fileMeta,
    metrics: {
      buttonish,
      deadHandlers,
      jargonTotal,
      jargonHits,
      compositeCode: Math.round(compositeCode * 100) / 100,
    },
    missing: files.length === 0,
  };
}

/**
 * @param {string} mode
 * @param {string} dateStamp
 * @param {object[]} rows
 * @param {string | null} baselineName
 */
export function buildReport(mode, dateStamp, rows, baselineName) {
  return {
    schema: "axis-overhaul-baseline.v1",
    mode,
    date: dateStamp,
    baseline: baselineName,
    generatedAt: new Date().toISOString(),
    repo: "vox",
    harnessCriticalCount: HARNESS_CRITICAL_SURFACES.length,
    rows,
    meta: {
      instructions: {
        before: "node crates/vox-gui/ui/scripts/axis-overhaul-flywheel.mjs --mode before",
        after:
          "node crates/vox-gui/ui/scripts/axis-overhaul-flywheel.mjs --mode after --baseline before-<date>",
        compare:
          "After mode diffs compositeCode / buttonish / deadHandlers / jargonTotal per surface id.",
      },
      workDir: "crates/vox-gui/ui/artifacts/axis-overhaul/",
      canonicalDir: "contracts/reports/axis-overhaul/",
      pngPolicy: "Do not commit PNGs; ui/artifacts is gitignored.",
    },
  };
}

/**
 * @param {object} before
 * @param {object} after
 */
export function diffReports(before, after) {
  /** @type {object[]} */
  const diffs = [];
  const beforeMap = new Map((before.rows || []).map((r) => [r.id, r]));
  for (const row of after.rows || []) {
    const b = beforeMap.get(row.id);
    if (!b) {
      diffs.push({ id: row.id, status: "new_surface" });
      continue;
    }
    diffs.push({
      id: row.id,
      buttonish: { before: b.metrics.buttonish, after: row.metrics.buttonish },
      deadHandlers: {
        before: b.metrics.deadHandlers,
        after: row.metrics.deadHandlers,
      },
      jargonTotal: {
        before: b.metrics.jargonTotal,
        after: row.metrics.jargonTotal,
      },
      compositeCode: {
        before: b.metrics.compositeCode,
        after: row.metrics.compositeCode,
        delta: Math.round((row.metrics.compositeCode - b.metrics.compositeCode) * 100) / 100,
      },
    });
  }
  return diffs;
}

function parseArgs(argv) {
  /** @type {Record<string, string | boolean>} */
  const out = { mode: "", baseline: "", force: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--mode") out.mode = String(argv[++i] || "");
    else if (a === "--baseline") out.baseline = String(argv[++i] || "");
    else if (a === "--force") out.force = true;
    else if (a === "--help" || a === "-h") out.help = true;
  }
  return out;
}

function todayStamp() {
  return new Date().toISOString().slice(0, 10);
}

function ensureDir(p) {
  fs.mkdirSync(p, { recursive: true });
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help || !args.mode) {
    console.log(`Usage:
  node scripts/axis-overhaul-flywheel.mjs --mode before [--force]
  node scripts/axis-overhaul-flywheel.mjs --mode after --baseline before-YYYY-MM-DD

Exit codes: 0 ok, 2 missing baseline / refused overwrite, 1 other error`);
    process.exit(args.help ? 0 : 1);
  }

  const mode = String(args.mode);
  if (mode !== "before" && mode !== "after") {
    console.error(`[axis-overhaul] invalid --mode ${mode}`);
    process.exit(1);
  }

  const dateStamp = todayStamp();
  const runName = mode === "before" ? `before-${dateStamp}` : `after-${dateStamp}`;
  const canonicalRoot = path.join(REPO_ROOT, "contracts/reports/axis-overhaul");
  const workRoot = path.join(UI_ROOT, "artifacts/axis-overhaul");
  const canonicalDir = path.join(canonicalRoot, runName);
  const workDir = path.join(workRoot, runName);

  if (mode === "after") {
    const baseline = String(args.baseline || "");
    if (!baseline) {
      console.error("[axis-overhaul] --mode after requires --baseline before-YYYY-MM-DD");
      process.exit(2);
    }
    const baselinePath = path.join(canonicalRoot, baseline, "report.json");
    if (!fs.existsSync(baselinePath)) {
      console.error(
        `[axis-overhaul] baseline missing: ${path.relative(REPO_ROOT, baselinePath)} (exit 2)`,
      );
      process.exit(2);
    }
  }

  if (mode === "before") {
    const target = path.join(canonicalRoot, runName, "report.json");
    if (fs.existsSync(target) && !args.force) {
      console.error(
        `[axis-overhaul] before baseline already exists: ${path.relative(REPO_ROOT, target)} (use --force)`,
      );
      process.exit(2);
    }
  }

  const rows = HARNESS_CRITICAL_SURFACES.map((s) => scanSurface(s));
  const baselineName = mode === "after" ? String(args.baseline) : null;
  const report = buildReport(mode, dateStamp, rows, baselineName);

  if (mode === "after" && baselineName) {
    const before = JSON.parse(
      fs.readFileSync(path.join(canonicalRoot, baselineName, "report.json"), "utf8"),
    );
    report.diff = diffReports(before, report);
    report.meta.baselinePath = path.join("contracts/reports/axis-overhaul", baselineName, "report.json");
  }

  ensureDir(canonicalDir);
  ensureDir(workDir);
  const json = JSON.stringify(report, null, 2) + "\n";
  fs.writeFileSync(path.join(canonicalDir, "report.json"), json, "utf8");
  fs.writeFileSync(path.join(workDir, "report.json"), json, "utf8");

  console.log(
    `[axis-overhaul] wrote ${path.relative(REPO_ROOT, path.join(canonicalDir, "report.json"))}`,
  );
  console.log(
    `[axis-overhaul] surfaces=${rows.length} missing=${rows.filter((r) => r.missing).length}`,
  );
  for (const r of rows) {
    console.log(
      `  - ${r.id}: files=${r.filesFound} buttons~=${r.metrics.buttonish} dead=${r.metrics.deadHandlers} jargon=${r.metrics.jargonTotal} compositeCode=${r.metrics.compositeCode}`,
    );
  }
  process.exit(0);
}

const isMain =
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);

if (isMain) {
  main();
}
