//! Syntax-level Kolmogorov-style complexity estimators for compiler outputs.
//!
//! This module implements practical compression-based proxies over canonicalized
//! output bytes and an optional NCD delta vs a baseline payload.
//!
//! ## Telemetry hook
//! [`measure_syntax_k_event`] builds a versioned [`SyntaxKEvent`] for `research_metrics` rows (`syntax_k_event` metric type).
//! JSON schema SSOT: `contracts/eval/syntax-k-event.schema.json`. Callers (e.g. CLI `vox ci` / eval harness) gate persistence
//! on Codex attach + opt-in flags; see `docs/src/architecture/telemetry-trust-ssot.md`.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use bzip2::Compression as BzCompression;
use bzip2::write::BzEncoder;
use flate2::Compression as GzCompression;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha3::{Digest, Sha3_256};

use crate::web_ir::WebIrModule;

const SCHEMA_VERSION: u32 = 1;
const PROFILE_ZSTD: &str = "zstd:level=19";
const PROFILE_BZIP2: &str = "bzip2:best";
const PROFILE_GZIP: &str = "gzip:best";

/// Per-compressor observation for one output payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxKCompressorResult {
    pub name: String,
    pub profile: String,
    pub compressed_bytes: usize,
    pub ratio: f64,
}

/// Per-compressor NCD against a baseline payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxKNcdPerCompressor {
    pub name: String,
    pub value: f64,
}

/// NCD summary against a baseline payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxKNcdSummary {
    pub per_compressor: Vec<SyntaxKNcdPerCompressor>,
    pub median: f64,
}

/// Versioned `syntax_k_event` payload shape for `research_metrics.metadata_json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxKEvent {
    pub schema_version: u32,
    pub fixture_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_ir_hash: Option<String>,
    pub target_kind: String,
    pub raw_bytes: usize,
    pub compressor_results: Vec<SyntaxKCompressorResult>,
    pub k_est_bytes: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ncd_vs_baseline: Option<SyntaxKNcdSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support_metrics: Option<serde_json::Value>,
    pub toolchain_fingerprint: serde_json::Value,
}

/// Input for one syntax-K observation.
#[derive(Debug, Clone)]
pub struct SyntaxKInput<'a> {
    pub fixture_id: &'a str,
    pub target_kind: &'a str,
    pub bytes: &'a [u8],
    pub source_hash: Option<&'a str>,
    pub web_ir_hash: Option<&'a str>,
    pub baseline_bytes: Option<&'a [u8]>,
    pub support_metrics: Option<serde_json::Value>,
}

/// Canonical SHA3-256 lowercase hex digest of arbitrary bytes.
pub fn sha3_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha3_256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Recursively sort JSON object keys for cross-toolchain-stable canonical bytes.
///
/// Implementation lives in [`vox_compiler::canonical_json`] so analysis-side modules
/// can use it without depending on the emit-side `syntax_k` module. Re-exported
/// here for back-compat with existing callers (tests, CLI).
pub use vox_compiler::canonical_json::sort_json_value_keys;

/// Deterministic JSON bytes for WebIR (sorted keys at every object depth).
pub fn canonical_web_ir_bytes(module: &WebIrModule) -> Result<Vec<u8>, serde_json::Error> {
    let mut v = serde_json::to_value(module)?;
    sort_json_value_keys(&mut v);
    serde_json::to_vec(&v)
}

/// Deterministic canonical bytes for emitted file outputs.
pub fn canonical_emitted_files_bytes(files: &[(String, String)]) -> Vec<u8> {
    let mut sorted: Vec<(&String, &String)> = files.iter().map(|(n, c)| (n, c)).collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let mut out = Vec::<u8>::new();
    for (name, content) in sorted {
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(b"\n---\n");
        out.extend_from_slice(content.as_bytes());
        out.extend_from_slice(b"\n===\n");
    }
    out
}

fn concat_for_ncd(left: &[u8], right: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + left.len() + right.len());
    out.extend_from_slice(&(left.len() as u64).to_le_bytes());
    out.extend_from_slice(left);
    out.extend_from_slice(&(right.len() as u64).to_le_bytes());
    out.extend_from_slice(right);
    out
}

fn compress_gzip(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), GzCompression::best());
    encoder.write_all(bytes)?;
    encoder.finish()
}

fn compress_bzip2(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = BzEncoder::new(Vec::new(), BzCompression::best());
    encoder.write_all(bytes)?;
    encoder.finish()
}

fn compress_zstd(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    zstd::encode_all(bytes, 19)
}

fn compressor_results(bytes: &[u8]) -> std::io::Result<Vec<SyntaxKCompressorResult>> {
    let raw_len = bytes.len().max(1) as f64;
    let zstd = compress_zstd(bytes)?;
    let bzip2 = compress_bzip2(bytes)?;
    let gzip = compress_gzip(bytes)?;
    Ok(vec![
        SyntaxKCompressorResult {
            name: "zstd".to_string(),
            profile: PROFILE_ZSTD.to_string(),
            compressed_bytes: zstd.len(),
            ratio: zstd.len() as f64 / raw_len,
        },
        SyntaxKCompressorResult {
            name: "bzip2".to_string(),
            profile: PROFILE_BZIP2.to_string(),
            compressed_bytes: bzip2.len(),
            ratio: bzip2.len() as f64 / raw_len,
        },
        SyntaxKCompressorResult {
            name: "gzip".to_string(),
            profile: PROFILE_GZIP.to_string(),
            compressed_bytes: gzip.len(),
            ratio: gzip.len() as f64 / raw_len,
        },
    ])
}

fn ncd_for(
    name: &str,
    cx: usize,
    cy: usize,
    left: &[u8],
    right: &[u8],
) -> std::io::Result<SyntaxKNcdPerCompressor> {
    let xy = concat_for_ncd(left, right);
    let cxy = match name {
        "zstd" => compress_zstd(&xy)?.len(),
        "bzip2" => compress_bzip2(&xy)?.len(),
        "gzip" => compress_gzip(&xy)?.len(),
        _ => 0,
    };
    let minv = cx.min(cy) as f64;
    let maxv = cx.max(cy).max(1) as f64;
    let value = (cxy as f64 - minv) / maxv;
    Ok(SyntaxKNcdPerCompressor {
        name: name.to_string(),
        value,
    })
}

fn median(vals: &mut [f64]) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(f64::total_cmp);
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        (vals[mid - 1] + vals[mid]) / 2.0
    }
}

/// Pipeline stages for [`enrich_syntax_k_support_metrics`] (`first_failing_stage`).
#[derive(Debug, Clone, Copy)]
pub struct RepresentabilityPayload {
    pub parse_ok: bool,
    pub hir_ok: bool,
    pub web_ir_validate_ok: bool,
    /// `None` when not applicable to this Syntax-K target (e.g. raw `webir_json` bytes only).
    pub emit_preview_ok: Option<bool>,
}

/// Count Tier 1 (`std.{array,frame,plot,tensor}`) and Tier 2 (`import py <alias> from ...`)
/// Python calls present in lowered HIR bodies.
#[must_use]
pub fn count_python_tier_calls(hir: &vox_compiler::hir::HirModule) -> (usize, usize) {
    use std::collections::HashSet;
    let py_aliases: HashSet<&str> = hir.py_imports.iter().map(|i| i.alias.as_str()).collect();
    let tier1_imported: HashSet<&str> = hir
        .imports
        .iter()
        .filter(|i| {
            i.module_path == ["std"]
                && matches!(i.item.as_str(), "array" | "frame" | "plot" | "tensor")
        })
        .map(|i| i.item.as_str())
        .collect();

    let mut tier1 = 0usize;
    let mut tier2 = 0usize;
    for f in hir.functions.iter().chain(hir.tests.iter()) {
        count_python_stmts(
            &f.body,
            &py_aliases,
            &tier1_imported,
            &mut tier1,
            &mut tier2,
        );
    }
    (tier1, tier2)
}

fn count_python_stmts(
    stmts: &[vox_compiler::hir::HirStmt],
    py_aliases: &std::collections::HashSet<&str>,
    tier1_imported: &std::collections::HashSet<&str>,
    tier1: &mut usize,
    tier2: &mut usize,
) {
    for stmt in stmts {
        use vox_compiler::hir::HirStmt;
        match stmt {
            HirStmt::Let { value, .. }
            | HirStmt::Assign { value, .. }
            | HirStmt::Expr { expr: value, .. } => {
                count_python_expr(value, py_aliases, tier1_imported, tier1, tier2);
            }
            HirStmt::Return { value: Some(v), .. } => {
                count_python_expr(v, py_aliases, tier1_imported, tier1, tier2);
            }
            HirStmt::While {
                condition, body, ..
            } => {
                count_python_expr(condition, py_aliases, tier1_imported, tier1, tier2);
                count_python_stmts(body, py_aliases, tier1_imported, tier1, tier2);
            }
            HirStmt::Loop { body, .. } => {
                count_python_stmts(body, py_aliases, tier1_imported, tier1, tier2);
            }
            HirStmt::Return { value: None, .. }
            | HirStmt::Break { .. }
            | HirStmt::Continue { .. } => {}
        }
    }
}

fn count_python_expr(
    expr: &vox_compiler::hir::HirExpr,
    py_aliases: &std::collections::HashSet<&str>,
    tier1_imported: &std::collections::HashSet<&str>,
    tier1: &mut usize,
    tier2: &mut usize,
) {
    use vox_compiler::hir::HirExpr;
    match expr {
        HirExpr::MethodCall(obj, _method, args, _, _) => {
            match obj.as_ref() {
                HirExpr::Ident(name, _) if py_aliases.contains(name.as_str()) => {
                    *tier2 += 1;
                }
                HirExpr::Ident(name, _) if tier1_imported.contains(name.as_str()) => {
                    *tier1 += 1;
                }
                HirExpr::FieldAccess(inner, ns, _)
                    if matches!(inner.as_ref(), HirExpr::Ident(s, _) if s == "std")
                        && matches!(ns.as_str(), "array" | "frame" | "plot" | "tensor") =>
                {
                    *tier1 += 1;
                }
                _ => {}
            }
            count_python_expr(obj, py_aliases, tier1_imported, tier1, tier2);
            for a in args {
                count_python_expr(&a.value, py_aliases, tier1_imported, tier1, tier2);
            }
        }
        HirExpr::Call(callee, args, _, _) => {
            count_python_expr(callee, py_aliases, tier1_imported, tier1, tier2);
            for a in args {
                count_python_expr(&a.value, py_aliases, tier1_imported, tier1, tier2);
            }
        }
        HirExpr::Block(stmts, _) => {
            count_python_stmts(stmts, py_aliases, tier1_imported, tier1, tier2);
        }
        HirExpr::If(c, then_s, else_s, _) => {
            count_python_expr(c, py_aliases, tier1_imported, tier1, tier2);
            count_python_stmts(then_s, py_aliases, tier1_imported, tier1, tier2);
            if let Some(es) = else_s {
                count_python_stmts(es, py_aliases, tier1_imported, tier1, tier2);
            }
        }
        HirExpr::Binary(_, l, r, _) | HirExpr::With(l, r, _) | HirExpr::Index(l, r, _) => {
            count_python_expr(l, py_aliases, tier1_imported, tier1, tier2);
            count_python_expr(r, py_aliases, tier1_imported, tier1, tier2);
        }
        HirExpr::Unary(_, e, _) | HirExpr::FieldAccess(e, _, _) => {
            count_python_expr(e, py_aliases, tier1_imported, tier1, tier2);
        }
        HirExpr::Try(t) => count_python_expr(&t.target, py_aliases, tier1_imported, tier1, tier2),
        HirExpr::ListLit(items, _) | HirExpr::TupleLit(items, _) => {
            for i in items {
                count_python_expr(i, py_aliases, tier1_imported, tier1, tier2);
            }
        }
        HirExpr::ObjectLit(pairs, _) => {
            for (_, v) in pairs {
                count_python_expr(v, py_aliases, tier1_imported, tier1, tier2);
            }
        }
        HirExpr::Match(subj, arms, _) => {
            count_python_expr(subj, py_aliases, tier1_imported, tier1, tier2);
            for a in arms {
                if let Some(g) = &a.guard {
                    count_python_expr(g, py_aliases, tier1_imported, tier1, tier2);
                }
                count_python_expr(&a.body, py_aliases, tier1_imported, tier1, tier2);
            }
        }
        HirExpr::For(_, _, iter, body, key, _) => {
            count_python_expr(iter, py_aliases, tier1_imported, tier1, tier2);
            count_python_expr(body, py_aliases, tier1_imported, tier1, tier2);
            if let Some(k) = key {
                count_python_expr(k, py_aliases, tier1_imported, tier1, tier2);
            }
        }
        HirExpr::Lambda(_, _, body, _, _) => {
            count_python_expr(body, py_aliases, tier1_imported, tier1, tier2);
        }
        _ => {}
    }
}

/// Attach `representability`, optional `llm_surface`, and optional `runtime_projection` to Syntax-K `support_metrics`.
#[must_use]
pub fn enrich_syntax_k_support_metrics(
    base: serde_json::Value,
    rep: RepresentabilityPayload,
    llm_surface: Option<serde_json::Value>,
    runtime_projection: Option<serde_json::Value>,
) -> serde_json::Value {
    let first = if !rep.parse_ok {
        Some("parse")
    } else if !rep.hir_ok {
        Some("hir")
    } else if !rep.web_ir_validate_ok {
        Some("web_ir_validate")
    } else if rep.emit_preview_ok == Some(false) {
        Some("emit_tsx_preview")
    } else {
        None
    };
    let rep_json = json!({
        "parse_ok": rep.parse_ok,
        "hir_ok": rep.hir_ok,
        "web_ir_validate_ok": rep.web_ir_validate_ok,
        "emit_preview_ok": rep.emit_preview_ok,
        "first_failing_stage": first,
    });

    let mut obj = match base {
        serde_json::Value::Object(m) => m,
        serde_json::Value::Null => serde_json::Map::new(),
        other => {
            let mut m = serde_json::Map::new();
            m.insert("base".to_string(), other);
            m
        }
    };
    obj.insert("representability".to_string(), rep_json);
    if let Some(ls) = llm_surface {
        obj.insert("llm_surface".to_string(), ls);
    }
    if let Some(rp) = runtime_projection {
        obj.insert("runtime_projection".to_string(), rp);
    }
    serde_json::Value::Object(obj)
}

fn toolchain_fingerprint() -> serde_json::Value {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    json!({
        "compiler": format!("vox-compiler@{}", env!("CARGO_PKG_VERSION")),
        "compressor_profiles": [PROFILE_ZSTD, PROFILE_BZIP2, PROFILE_GZIP],
        "platform": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        "timestamp_unix_ms": now_ms,
    })
}

/// Measure practical syntax-K event payload for one canonical output object.
pub fn measure_syntax_k_event(input: SyntaxKInput<'_>) -> std::io::Result<SyntaxKEvent> {
    let results = compressor_results(input.bytes)?;
    let k_est = results
        .iter()
        .map(|r| r.compressed_bytes)
        .min()
        .unwrap_or_default();

    let ncd_vs_baseline = if let Some(base) = input.baseline_bytes {
        let base_results = compressor_results(base)?;
        let mut per = Vec::new();
        for r in &results {
            if let Some(base_r) = base_results.iter().find(|x| x.name == r.name) {
                per.push(ncd_for(
                    &r.name,
                    r.compressed_bytes,
                    base_r.compressed_bytes,
                    input.bytes,
                    base,
                )?);
            }
        }
        let mut mvals: Vec<f64> = per.iter().map(|x| x.value).collect();
        Some(SyntaxKNcdSummary {
            per_compressor: per,
            median: median(&mut mvals),
        })
    } else {
        None
    };

    Ok(SyntaxKEvent {
        schema_version: SCHEMA_VERSION,
        fixture_id: input.fixture_id.to_string(),
        source_hash: input.source_hash.map(ToOwned::to_owned),
        web_ir_hash: input.web_ir_hash.map(ToOwned::to_owned),
        target_kind: input.target_kind.to_string(),
        raw_bytes: input.bytes.len(),
        compressor_results: results,
        k_est_bytes: k_est,
        ncd_vs_baseline,
        support_metrics: input.support_metrics,
        toolchain_fingerprint: toolchain_fingerprint(),
    })
}

/// Per-fixture token efficiency measurement for Milestone v11 (`TOK-01`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxKV11FixtureResult {
    pub fixture_id: String,
    pub vox_source_tokens: usize,
    pub react_tauri_source_tokens: usize,
    pub source_savings_pct: f64,
    pub svelte_emitted_tokens: usize,
    pub react_emitted_tokens: usize,
    pub emitted_savings_pct: f64,
}

/// Aggregate v11 Syntax-K report across canonical fixtures (`TOK-01`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxKV11Report {
    pub schema_version: u32,
    pub fixtures: Vec<SyntaxKV11FixtureResult>,
    pub aggregate_source_savings_pct: f64,
    pub aggregate_emitted_savings_pct: f64,
}

struct V11FixtureSpec {
    id: &'static str,
    vox_src: &'static str,
    react_tauri_src: &'static str,
}

fn v11_canonical_fixtures() -> &'static [V11FixtureSpec] {
    &[
        V11FixtureSpec {
            id: "counter_form",
            vox_src: r#"
component CounterForm(initial: int = 0) {
    state count: int = initial
    state note: str = ""
    derived summary = count * 2
    view: column() {
        heading() { "Counter" }
        input(placeholder="Note", bind=note)
        button(on_click=fn() { count = count + 1 }) { "Increment" }
        badge() { "Ready" }
    }
}
"#,
            react_tauri_src: r#"
import React, { useState, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";

export interface CounterFormProps {
  initial?: number;
}

export function CounterForm({ initial = 0 }: CounterFormProps) {
  const [count, setCount] = useState<number>(initial);
  const [note, setNote] = useState<string>("");
  const summary = useMemo(() => count * 2, [count]);

  return (
    <div className="flex flex-col gap-3 p-4 rounded-lg border border-slate-200 bg-white">
      <h2 className="text-lg font-semibold text-slate-900">Counter</h2>
      <input
        className="px-3 py-2 border border-slate-300 rounded-md text-sm text-slate-900"
        placeholder="Note"
        value={note}
        onChange={(e) => setNote(e.target.value)}
      />
      <button
        type="button"
        className="px-4 py-2 rounded-md bg-slate-900 text-white font-medium min-h-11"
        onClick={() => setCount((prev) => prev + 1)}
      >
        Increment
      </button>
      <span className="inline-flex items-center px-2 py-1 rounded text-xs bg-slate-100 text-slate-800">
        Ready
      </span>
    </div>
  );
}
"#,
        },
        V11FixtureSpec {
            id: "search_crud_table",
            vox_src: r#"
query list_items(q: str, page: int) to list[str] {
    return []
}

mutation(invalidates: [list_items]) add_item(title: str) to Result[str] {
    return Ok(title)
}

component Spinner() {
    view: spinner()
}

component ErrView() {
    view: text() { "Error" }
}

component ItemsView(data: list[str]) {
    state title: str = ""
    view: column() {
        input(placeholder="New item", bind=title)
        button(on_click=fn() { add_item(title) }) { "Add" }
        for item in data key=item {
            text() { item }
        }
    }
}

routes {
    "/items" to ItemsView with (loader: list_items, search: { q: str = "", page: int = 1 }, pending: Spinner, error: ErrView)
}
"#,
            react_tauri_src: r#"
import React, { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";

export interface ItemsSearch {
  q: string;
  page: number;
}

export function validateItemsSearch(raw: Record<string, unknown>): ItemsSearch {
  return {
    q: typeof raw.q === "string" ? raw.q : "",
    page: typeof raw.page === "number" ? raw.page : Number(raw.page ?? 1),
  };
}

export async function listItems(params: ItemsSearch): Promise<string[]> {
  return invoke<string[]>("list_items", { request: params });
}

export async function addItem(title: string): Promise<string> {
  return invoke<string>("add_item", { request: { title } });
}

export function ItemsView({ initialSearch }: { initialSearch: ItemsSearch }) {
  const [title, setTitle] = useState<string>("");
  const queryClient = useQueryClient();
  const { data, isLoading, error } = useQuery({
    queryKey: ["list_items", initialSearch.q, initialSearch.page],
    queryFn: () => listItems(initialSearch),
  });
  const createMutation = useMutation({
    mutationFn: (nextTitle: string) => addItem(nextTitle),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["list_items"] }),
  });

  if (isLoading) return <div role="status" aria-label="Loading" />;
  if (error) return <p className="text-red-600">Error</p>;

  return (
    <div className="flex flex-col gap-3 p-4">
      <input
        className="px-3 py-2 border rounded"
        placeholder="New item"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
      />
      <button
        type="button"
        className="px-4 py-2 rounded bg-slate-900 text-white"
        onClick={() => createMutation.mutate(title)}
      >
        Add
      </button>
      {(data ?? []).map((item) => (
        <p key={item}>{item}</p>
      ))}
    </div>
  );
}
"#,
        },
        V11FixtureSpec {
            id: "live_stream_feed",
            vox_src: r#"
@live
query watch_logs(room: str) to Stream[str] {
    return ["boot"]
}

component LogStream(room: str = "main") {
    state filter: str = ""
    view: column() {
        heading() { "Live Logs" }
        input(placeholder="Filter", bind=filter)
        badge() { "Streaming" }
    }
}
"#,
            react_tauri_src: r#"
import React, { useState, useEffect } from "react";
import { invoke, Channel } from "@tauri-apps/api/core";

export interface WatchLogsRequest {
  room: string;
}

export function LogStream({ room = "main" }: { room?: string }) {
  const [filter, setFilter] = useState<string>("");
  const [lines, setLines] = useState<string[]>([]);

  useEffect(() => {
    const channel = new Channel<string>();
    channel.onmessage = (line) => {
      setLines((prev) => [...prev, line]);
    };
    invoke<string[]>("watch_logs", { request: { room }, onEvent: channel }).catch(console.error);
    return () => {
      channel.onmessage = () => {};
    };
  }, [room]);

  return (
    <section className="flex flex-col gap-3 p-4 rounded-lg border">
      <h2 className="text-lg font-medium">Live Logs</h2>
      <input
        className="px-3 py-2 border rounded"
        placeholder="Filter"
        value={filter}
        onChange={(e) => setFilter(e.target.value)}
      />
      <span className="px-2 py-1 text-xs rounded bg-emerald-100 text-emerald-900">Streaming</span>
    </section>
  );
}
"#,
        },
        V11FixtureSpec {
            id: "modal_drawer_workbench",
            vox_src: r#"
component Workbench(title: str = "Inspector") {
    state open: bool = false
    state query_text: str = ""
    view: column() {
        row() {
            heading() { title }
            button(on_click=fn() { open = true }) { "Inspect" }
        }
        panel() {
            input(placeholder="Query", bind=query_text)
        }
        if open {
            card() {
                text() { "Inspector Open" }
            }
        }
    }
}
"#,
            react_tauri_src: r#"
import React, { useState } from "react";

export interface WorkbenchProps {
  title?: string;
}

export function Workbench({ title = "Inspector" }: WorkbenchProps) {
  const [open, setOpen] = useState<boolean>(false);
  const [queryText, setQueryText] = useState<string>("");

  return (
    <div className="flex flex-col gap-4 p-4">
      <div className="flex flex-row items-center justify-between gap-3">
        <h2 className="text-lg font-semibold">{title}</h2>
        <button
          type="button"
          className="px-3 py-2 rounded bg-slate-900 text-white"
          onClick={() => setOpen(true)}
        >
          Inspect
        </button>
      </div>
      <div className="p-3 rounded border border-slate-200">
        <input
          className="w-full px-3 py-2 border rounded"
          placeholder="Query"
          value={queryText}
          onChange={(e) => setQueryText(e.target.value)}
        />
      </div>
      {open ? (
        <section className="p-4 rounded-lg border border-slate-300 bg-slate-50">
          <p className="text-sm text-slate-900">Inspector Open</p>
        </section>
      ) : null}
    </div>
  );
}
"#,
        },
        V11FixtureSpec {
            id: "cached_settings_tabs",
            vox_src: r#"
@cache(ttl: "60s", tags: ["settings"], vary: ["user"])
@auth("jwt")
query get_settings() to list[str] {
    return []
}

mutation(invalidates: [get_settings]) save_setting(key: str, val: str) to Result[str] {
    invalidate_tag("settings")
    return Ok(val)
}

component SettingsTabs() {
    state active_key: str = "theme"
    state active_val: str = "dark"
    view: column() {
        heading() { "Settings" }
        input(placeholder="Key", bind=active_key)
        input(placeholder="Value", bind=active_val)
        button(on_click=fn() { save_setting(active_key, active_val) }) { "Save" }
    }
}
"#,
            react_tauri_src: r#"
import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";

export async function getSettings(): Promise<string[]> {
  return invoke<string[]>("get_settings");
}

export async function saveSetting(args: { key: string; val: string }): Promise<string> {
  return invoke<string>("save_setting", { request: args });
}

export function SettingsTabs() {
  const [activeKey, setActiveKey] = useState<string>("theme");
  const [activeVal, setActiveVal] = useState<string>("dark");
  const queryClient = useQueryClient();

  useQuery({
    queryKey: ["get_settings", "settings"],
    queryFn: getSettings,
    staleTime: 60_000,
  });

  const saveMutation = useMutation({
    mutationFn: (payload: { key: string; val: string }) => saveSetting(payload),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["get_settings"] });
      queryClient.invalidateQueries({ queryKey: ["settings"] });
    },
  });

  return (
    <div className="flex flex-col gap-3 p-4">
      <h2 className="text-lg font-semibold">Settings</h2>
      <input
        className="px-3 py-2 border rounded"
        placeholder="Key"
        value={activeKey}
        onChange={(e) => setActiveKey(e.target.value)}
      />
      <input
        className="px-3 py-2 border rounded"
        placeholder="Value"
        value={activeVal}
        onChange={(e) => setActiveVal(e.target.value)}
      />
      <button
        type="button"
        className="px-4 py-2 rounded bg-slate-900 text-white"
        onClick={() => saveMutation.mutate({ key: activeKey, val: activeVal })}
      >
        Save
      </button>
    </div>
  );
}
"#,
        },
    ]
}

fn count_emitted_ui_tokens(out: &crate::codegen_ts::CodegenOutput, ext: &str) -> usize {
    out.files
        .iter()
        .filter(|(p, _)| p.ends_with(ext) || p.ends_with(".svelte.ts") || p.ends_with(".ts"))
        .filter(|(p, _)| {
            !p.ends_with("vite.config.ts")
                && !p.ends_with("+layout.ts")
                && !p.ends_with("+page.ts")
                && !p.ends_with("vox-api.ts")
                && !p.ends_with("vox-runtime.ts")
        })
        .map(|(_, body)| crate::cv_digest::count_compact_tokens(body))
        .sum()
}

/// Evaluate Milestone v11 Syntax-K token efficiency across 5 canonical full-stack UI fixtures (`TOK-01`).
pub fn evaluate_v11_token_savings() -> Result<SyntaxKV11Report, String> {
    let mut results = Vec::new();
    let mut tot_vox_src = 0usize;
    let mut tot_react_src = 0usize;
    let mut tot_svelte_emit = 0usize;
    let mut tot_react_emit = 0usize;

    for spec in v11_canonical_fixtures() {
        let ast = vox_compiler::parser::parse(vox_compiler::lexer::lex(spec.vox_src))
            .map_err(|e| format!("parse {}: {e:?}", spec.id))?;
        let hir = vox_compiler::hir::lower_module(&ast);

        let react_out = crate::codegen_ts::generate(&hir)
            .map_err(|e| format!("react codegen {}: {e}", spec.id))?;
        let svelte_out = crate::codegen_svelte::generate_with_options(
            &hir,
            crate::codegen_ts::CodegenOptions {
                no_emit_entry: true,
                ..Default::default()
            },
        )
        .map_err(|e| format!("svelte codegen {}: {e}", spec.id))?;

        let vox_src_tok = crate::cv_digest::count_compact_tokens(spec.vox_src);
        let react_src_tok = crate::cv_digest::count_compact_tokens(spec.react_tauri_src);
        let src_pct = if react_src_tok > 0 {
            ((react_src_tok as f64 - vox_src_tok as f64) / react_src_tok as f64) * 100.0
        } else {
            0.0
        };

        let react_emit_tok = count_emitted_ui_tokens(&react_out, ".tsx");
        let svelte_emit_tok = count_emitted_ui_tokens(&svelte_out, ".svelte");
        let emit_pct = if react_emit_tok > 0 {
            ((react_emit_tok as f64 - svelte_emit_tok as f64) / react_emit_tok as f64) * 100.0
        } else {
            0.0
        };

        tot_vox_src += vox_src_tok;
        tot_react_src += react_src_tok;
        tot_svelte_emit += svelte_emit_tok;
        tot_react_emit += react_emit_tok;

        results.push(SyntaxKV11FixtureResult {
            fixture_id: spec.id.to_string(),
            vox_source_tokens: vox_src_tok,
            react_tauri_source_tokens: react_src_tok,
            source_savings_pct: (src_pct * 100.0).round() / 100.0,
            svelte_emitted_tokens: svelte_emit_tok,
            react_emitted_tokens: react_emit_tok,
            emitted_savings_pct: (emit_pct * 100.0).round() / 100.0,
        });
    }

    let agg_src = if tot_react_src > 0 {
        ((tot_react_src as f64 - tot_vox_src as f64) / tot_react_src as f64) * 100.0
    } else {
        0.0
    };
    let agg_emit = if tot_react_emit > 0 {
        ((tot_react_emit as f64 - tot_svelte_emit as f64) / tot_react_emit as f64) * 100.0
    } else {
        0.0
    };

    Ok(SyntaxKV11Report {
        schema_version: 1,
        fixtures: results,
        aggregate_source_savings_pct: (agg_src * 100.0).round() / 100.0,
        aggregate_emitted_savings_pct: (agg_emit * 100.0).round() / 100.0,
    })
}

pub fn write_v11_baseline_json(path: &std::path::Path) -> Result<SyntaxKV11Report, String> {
    let report = evaluate_v11_token_savings()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    std::fs::write(path, format!("{json}\n")).map_err(|e| e.to_string())?;
    Ok(report)
}

#[cfg(test)]
mod semcov_wave14_tests {
    use super::*;

    #[test]
    fn sha3_hex_empty_input_is_not_empty_string() {
        // Catches: hasher returning the empty string for an empty payload instead of
        // the SHA3-256 digest of the empty sequence (64 hex chars).
        let h = sha3_hex(b"");
        assert_eq!(
            h.len(),
            64,
            "SHA3-256 of empty bytes must be 64 hex chars, got {:?}",
            h
        );
        assert!(
            h.chars().all(|c| c.is_ascii_hexdigit()),
            "digest must be hex, got {:?}",
            h
        );
    }

    #[test]
    fn sha3_hex_deterministic_same_input() {
        // Invariant: sha3_hex is a pure function — same bytes must always yield
        // the same digest. Catches non-determinism from timestamp/salt mixing.
        let a = sha3_hex(b"hello world");
        let b = sha3_hex(b"hello world");
        assert_eq!(a, b, "sha3_hex must be deterministic");
    }

    #[test]
    fn sha3_hex_different_inputs_differ() {
        // Boundary: single-bit difference must produce different digests.
        // Catches accidental truncation that zeroes the digest.
        let a = sha3_hex(b"a");
        let b = sha3_hex(b"b");
        assert_ne!(a, b, "distinct inputs must yield distinct digests");
    }

    #[test]
    fn canonical_emitted_files_bytes_order_independent() {
        // Invariant: file order must not affect the canonical byte sequence.
        // Catches: sort missing, so insertion order bleeds into the hash.
        let files_ab = vec![
            ("alpha.rs".to_string(), "content A".to_string()),
            ("beta.rs".to_string(), "content B".to_string()),
        ];
        let files_ba = vec![
            ("beta.rs".to_string(), "content B".to_string()),
            ("alpha.rs".to_string(), "content A".to_string()),
        ];
        assert_eq!(
            canonical_emitted_files_bytes(&files_ab),
            canonical_emitted_files_bytes(&files_ba),
            "file order must not affect canonical bytes"
        );
    }

    #[test]
    fn canonical_emitted_files_bytes_empty_is_empty() {
        // Boundary: zero files must produce empty bytes — catches a sentinel header
        // being emitted even when the file list is empty.
        assert!(
            canonical_emitted_files_bytes(&[]).is_empty(),
            "empty file list must produce zero bytes"
        );
    }

    #[test]
    fn canonical_emitted_files_bytes_different_names_differ() {
        // Catches: name not included in the canonical bytes so two different files
        // with the same content collapse to identical outputs.
        let a = canonical_emitted_files_bytes(&[("x.rs".to_string(), "same".to_string())]);
        let b = canonical_emitted_files_bytes(&[("y.rs".to_string(), "same".to_string())]);
        assert_ne!(
            a, b,
            "different file names must produce different canonical bytes"
        );
    }

    #[test]
    fn enrich_support_metrics_all_ok_has_no_first_failing_stage() {
        // Invariant: when every stage passes, first_failing_stage must be null.
        // Catches: logic short-circuiting on parse_ok=true but then defaulting
        // first_failing_stage to a non-null value.
        let rep = RepresentabilityPayload {
            parse_ok: true,
            hir_ok: true,
            web_ir_validate_ok: true,
            emit_preview_ok: Some(true),
        };
        let v = enrich_syntax_k_support_metrics(serde_json::Value::Null, rep, None, None);
        let first = &v["representability"]["first_failing_stage"];
        assert!(
            first.is_null(),
            "all-pass payload must have null first_failing_stage, got {first}"
        );
    }

    #[test]
    fn enrich_support_metrics_parse_fail_wins_over_hir_fail() {
        // State-ordering: parse failure must be reported even when hir_ok is also
        // false. Catches: OR-chain evaluated in wrong order, reporting "hir" instead.
        let rep = RepresentabilityPayload {
            parse_ok: false,
            hir_ok: false,
            web_ir_validate_ok: false,
            emit_preview_ok: Some(false),
        };
        let v = enrich_syntax_k_support_metrics(serde_json::Value::Null, rep, None, None);
        assert_eq!(
            v["representability"]["first_failing_stage"].as_str(),
            Some("parse"),
            "parse must win as first_failing_stage, got {v}"
        );
    }

    #[test]
    fn count_python_tier_calls_tracks_tier1_and_tier2() {
        let src = r#"
import std.array
import py sig from "scipy.signal"

@uses(python)
fn run_both(xs: list[float]) {
    let a = array.from_list(xs)
    let b = std.array.zeros([2])
    let p = sig.periodogram(xs)
}
"#;
        let module = vox_compiler::parser::parse(vox_compiler::lexer::lex(src)).expect("parse");
        let hir = vox_compiler::hir::lower_module(&module);
        assert_eq!(count_python_tier_calls(&hir), (2, 1));
    }

    #[test]
    fn tok_01_v11_benchmark_achieves_source_and_emitted_savings() {
        let report = evaluate_v11_token_savings().expect("evaluate_v11_token_savings");
        assert_eq!(report.fixtures.len(), 5);
        for f in &report.fixtures {
            eprintln!(
                "TOK-01 fixture={} vox_src={} react_src={} src_savings={:.2}% svelte_emit={} react_emit={} emit_savings={:.2}%",
                f.fixture_id,
                f.vox_source_tokens,
                f.react_tauri_source_tokens,
                f.source_savings_pct,
                f.svelte_emitted_tokens,
                f.react_emitted_tokens,
                f.emitted_savings_pct
            );
        }
        eprintln!(
            "TOK-01 aggregate_source_savings_pct={:.2}% aggregate_emitted_savings_pct={:.2}%",
            report.aggregate_source_savings_pct, report.aggregate_emitted_savings_pct
        );
        assert!(
            report.aggregate_source_savings_pct >= 45.0,
            "expected >=45% aggregate source token savings, got {:.2}%",
            report.aggregate_source_savings_pct
        );
        assert!(
            report.aggregate_emitted_savings_pct >= 55.0,
            "expected >=55% aggregate emitted UI token savings, got {:.2}%",
            report.aggregate_emitted_savings_pct
        );
    }
}
