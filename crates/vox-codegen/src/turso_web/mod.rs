//! Unified Path A TursoDB 3-topology browser codegen (`v14.0` Phase 783, `P783-04`).
//!
//! Generates browser data-plane artifacts across Vox's three web database topologies:
//! - [`WebDbTopology::LocalFirst`]: Dedicated Web Worker (`src/turso-worker.ts`) hosting
//!   `@tursodatabase/database-wasm` + `@tursodatabase/sync-wasm` over OPFS (Tier-A
//!   `crossOriginIsolated`) with Safari/`WKWebView`-safe two-slot atomic IndexedDB snapshot
//!   fallback (Tier-B, acknowledging `COMMIT` only after `transaction.oncomplete`), short-leased
//!   per-transaction `navigator.locks` + `BroadcastChannel` yield, typed async RPC client
//!   (`src/turso-client.ts`), and `public/_headers` (`COOP: same-origin` + `COEP: require-corp`).
//! - [`WebDbTopology::ClientServer`]: Typed `src/turso-client.ts` configured for zero local WASM
//!   database bytes, routing queries and mutations through `vox-client.ts` RPC to server TursoDB.
//! - [`WebDbTopology::Ephemeral`]: Dedicated Web Worker (`src/turso-worker.ts`) in `:memory:`
//!   mode with explicit `storage_tier: "ephemeral"` notice metadata and typed `src/turso-client.ts`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use vox_compiler::ast::scalar_mapping::VoxScalar;
use vox_compiler::hir::{
    HirArg, HirDbRetrievalMode, HirEndpointKind, HirExpr, HirIndex, HirModule, HirStmt, HirTable,
    HirType, HirVectorIndex,
};

/// Deployment topology for the web TursoDB data plane (`Vox.toml` `[deploy] topology`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebDbTopology {
    /// Zero local WASM database; routes operations through typed `vox-client.ts` server RPC.
    #[serde(alias = "client-server", alias = "client_server")]
    ClientServer,
    /// Persistent browser TursoDB WASM Worker (OPFS + `@tursodatabase/sync-wasm` + `navigator.locks`).
    #[serde(alias = "local-first", alias = "local_first")]
    LocalFirst,
    /// Non-persistent `:memory:` browser TursoDB WASM Worker (`storage_tier: "ephemeral"`).
    #[serde(alias = "ephemeral")]
    Ephemeral,
}

/// Static schema compatibility diagnostic emitted for browser TursoDB topologies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TursoWebDiagnostic {
    /// Stable diagnostic identifier (e.g. `"W-TURSO-WASM-NO-FTS5"`).
    pub code: String,
    /// Actionable diagnostic message with `vector32` or remote RPC remediation.
    pub message: String,
}

/// Emitted file bundle and static schema diagnostics for a [`WebDbTopology`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TursoWebArtifacts {
    /// Active web database topology used to produce `files`.
    pub topology: WebDbTopology,
    /// Relative output path -> generated file contents.
    pub files: BTreeMap<String, String>,
    /// Schema diagnostics collected by [`validate_turso_browser_schema`].
    pub diagnostics: Vec<TursoWebDiagnostic>,
}

/// Validates `hir` database declarations against browser TursoDB WASM capabilities for `topology`.
///
/// Flags `SearchIndex` and FTS5 usage under [`WebDbTopology::LocalFirst`] and
/// [`WebDbTopology::Ephemeral`] because `@tursodatabase/database-wasm` omits FTS5 (`not(target_family = "wasm")`),
/// recommending Turso `vector32` embeddings or [`WebDbTopology::ClientServer`] remote RPC.
#[must_use]
pub fn validate_turso_browser_schema(
    hir: &HirModule,
    topology: WebDbTopology,
) -> Vec<TursoWebDiagnostic> {
    if topology == WebDbTopology::ClientServer {
        return Vec::new();
    }

    let topology_slug = topology_as_slug(topology);
    let mut diagnostics = Vec::new();

    for search_idx in &hir.search_indexes {
        diagnostics.push(TursoWebDiagnostic {
            code: "W-TURSO-WASM-NO-FTS5".to_string(),
            message: format!(
                "SearchIndex `{}` on table `{}` requires SQLite FTS5, which is unavailable in Turso WASM under `{topology_slug}` topology; use Turso `vector32` vector indexes or route full-text search via `client-server` remote RPC.",
                search_idx.index_name, search_idx.table_name
            ),
        });
    }

    for func in &hir.functions {
        if stmts_use_fts5(&func.body) {
            diagnostics.push(TursoWebDiagnostic {
                code: "W-TURSO-WASM-NO-FTS5".to_string(),
                message: format!(
                    "Function `{}` invokes FTS5 full-text retrieval, which is unavailable in Turso WASM under `{topology_slug}` topology; prefer `vector32` similarity search or `client-server` remote RPC.",
                    func.name
                ),
            });
        }
    }

    for ep in &hir.endpoint_fns {
        if stmts_use_fts5(&ep.body) {
            diagnostics.push(TursoWebDiagnostic {
                code: "W-TURSO-WASM-NO-FTS5".to_string(),
                message: format!(
                    "Endpoint `{}` invokes FTS5 full-text retrieval, which is unavailable in Turso WASM under `{topology_slug}` topology; prefer `vector32` similarity search or `client-server` remote RPC.",
                    ep.name
                ),
            });
        }
    }

    diagnostics
}

/// Emits browser TursoDB data-plane TypeScript / header artifacts for `hir` and `topology`.
#[must_use]
pub fn emit_turso_web_artifacts(hir: &HirModule, topology: WebDbTopology) -> TursoWebArtifacts {
    let diagnostics = validate_turso_browser_schema(hir, topology);
    let mut files = BTreeMap::new();

    match topology {
        WebDbTopology::LocalFirst => {
            let ddl_statements = collect_browser_ddl_statements(hir);
            files.insert(
                "src/turso-worker.ts".to_string(),
                emit_local_first_worker_ts(&ddl_statements),
            );
            files.insert(
                "src/turso-client.ts".to_string(),
                emit_worker_backed_client_ts(hir, WebDbTopology::LocalFirst),
            );
            files.insert("public/_headers".to_string(), emit_coop_coep_headers());
        }
        WebDbTopology::ClientServer => {
            files.insert(
                "src/turso-client.ts".to_string(),
                emit_client_server_rpc_client_ts(hir),
            );
        }
        WebDbTopology::Ephemeral => {
            let ddl_statements = collect_browser_ddl_statements(hir);
            files.insert(
                "src/turso-worker.ts".to_string(),
                emit_ephemeral_worker_ts(&ddl_statements),
            );
            files.insert(
                "src/turso-client.ts".to_string(),
                emit_worker_backed_client_ts(hir, WebDbTopology::Ephemeral),
            );
        }
    }

    TursoWebArtifacts {
        topology,
        files,
        diagnostics,
    }
}

fn topology_as_slug(topology: WebDbTopology) -> &'static str {
    match topology {
        WebDbTopology::ClientServer => "client-server",
        WebDbTopology::LocalFirst => "local-first",
        WebDbTopology::Ephemeral => "ephemeral",
    }
}

fn to_snake_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn table_live_name(table: &HirTable) -> String {
    if table.is_extern {
        table
            .source
            .clone()
            .unwrap_or_else(|| to_snake_case(&table.name))
    } else {
        to_snake_case(&table.name)
    }
}

fn hir_type_to_sql(ty: &HirType) -> &'static str {
    match ty {
        HirType::Decimal => "TEXT",
        HirType::Named(n) => {
            if let Some(scalar) = VoxScalar::parse(n) {
                scalar.as_sqlite_affinity()
            } else {
                "TEXT"
            }
        }
        HirType::Generic(n, _) => match n.as_str() {
            "Id" => "INTEGER",
            "Option" => "TEXT",
            _ => "TEXT",
        },
        _ => "TEXT",
    }
}

fn hir_type_to_ts(ty: &HirType) -> String {
    match ty {
        HirType::Decimal => "string".to_string(),
        HirType::Unit => "void".to_string(),
        HirType::Named(n) => match n.as_str() {
            "int" | "float" => "number".to_string(),
            "str" | "dec" => "string".to_string(),
            "bool" => "boolean".to_string(),
            _ => "string".to_string(),
        },
        HirType::Generic(name, args) => match name.as_str() {
            "Id" => "number".to_string(),
            "Option" => {
                let inner = args
                    .first()
                    .map(hir_type_to_ts)
                    .unwrap_or_else(|| "unknown".to_string());
                format!("{inner} | null")
            }
            "List" | "list" => {
                let inner = args
                    .first()
                    .map(hir_type_to_ts)
                    .unwrap_or_else(|| "unknown".to_string());
                format!("readonly ({inner})[]")
            }
            _ => "Record<string, unknown>".to_string(),
        },
        _ => "Record<string, unknown>".to_string(),
    }
}

fn emit_browser_table_ddl(table: &HirTable) -> String {
    let table_name = table_live_name(table);
    let mut cols = vec!["  _id INTEGER PRIMARY KEY".to_string()];
    for field in &table.fields {
        let sql_ty = hir_type_to_sql(&field.type_ann);
        let not_null = if matches!(&field.type_ann, HirType::Generic(n, _) if n == "Option") {
            ""
        } else {
            " NOT NULL"
        };
        cols.push(format!("  {} {}{}", field.name, sql_ty, not_null));
    }
    if let Some(pk) = &table.primary_key {
        cols.push(format!("  UNIQUE ({pk})"));
    }
    format!(
        "CREATE TABLE IF NOT EXISTS {} (\n{}\n);",
        table_name,
        cols.join(",\n")
    )
}

fn emit_browser_index_ddl(index: &HirIndex) -> String {
    let table_name = to_snake_case(&index.table_name);
    format!(
        "CREATE INDEX IF NOT EXISTS idx_{table}_{name} ON {table} ({cols});",
        table = table_name,
        name = index.index_name,
        cols = index.columns.join(", "),
    )
}

fn emit_browser_vector_index_ddl(vec_idx: &HirVectorIndex) -> String {
    let table_name = to_snake_case(&vec_idx.table_name);
    format!(
        "CREATE INDEX IF NOT EXISTS vidx_{table}_{idx}_{dim}d ON {table} (libsql_vector_idx({col}));",
        table = table_name,
        idx = vec_idx.index_name,
        dim = vec_idx.dimensions,
        col = vec_idx.column,
    )
}

fn collect_browser_ddl_statements(hir: &HirModule) -> Vec<String> {
    let mut stmts = Vec::new();
    for table in &hir.tables {
        stmts.push(emit_browser_table_ddl(table));
    }
    for index in &hir.indexes {
        stmts.push(emit_browser_index_ddl(index));
    }
    for vec_idx in &hir.vector_indexes {
        stmts.push(emit_browser_vector_index_ddl(vec_idx));
    }
    stmts
}

fn format_ts_ddl_array(ddl_statements: &[String]) -> String {
    if ddl_statements.is_empty() {
        return "export const SCHEMA_DDL: readonly string[] = [];\n".to_string();
    }
    let mut out = String::from("export const SCHEMA_DDL: readonly string[] = [\n");
    for stmt in ddl_statements {
        let serialized = serde_json::to_string(stmt).unwrap_or_else(|_| "\"\"".to_string());
        out.push_str(&format!("  {serialized},\n"));
    }
    out.push_str("];\n");
    out
}

fn emit_coop_coep_headers() -> String {
    String::from(
        r#"/*
  Cross-Origin-Opener-Policy: same-origin
  Cross-Origin-Embedder-Policy: require-corp
"#,
    )
}

fn emit_local_first_worker_ts(ddl_statements: &[String]) -> String {
    let ddl_block = format_ts_ddl_array(ddl_statements);
    format!(
        r#"// Generated by `vox-codegen::turso_web` — Dedicated Web Worker for `local-first` TursoDB WASM.
// Hosts `@tursodatabase/database-wasm` + `@tursodatabase/sync-wasm` over OPFS (`crossOriginIsolated`)
// with Safari/WKWebView-safe two-slot atomic IndexedDB snapshot fallback (`CDX-03`) and short-leased
// per-transaction `navigator.locks` + `BroadcastChannel` multi-tab coordination.

import {{ connect as connectLocalWasm }} from "@tursodatabase/database-wasm";
import {{ connect as connectSyncWasm }} from "@tursodatabase/sync-wasm";

export type SqlValue = string | number | bigint | boolean | Uint8Array | null;
export type TursoStorageTier = "opfs-sab" | "idb-snapshot";

export interface TursoWorkerInitConfig {{
  readonly dbName?: string;
  readonly syncUrl?: string;
  readonly authToken?: string;
}}

export type TursoWorkerRequest =
  | {{ readonly id: number; readonly kind: "init"; readonly config?: TursoWorkerInitConfig }}
  | {{ readonly id: number; readonly kind: "query"; readonly sql: string; readonly params?: readonly SqlValue[] }}
  | {{ readonly id: number; readonly kind: "execute"; readonly sql: string; readonly params?: readonly SqlValue[] }}
  | {{
      readonly id: number;
      readonly kind: "transaction";
      readonly statements: readonly {{ readonly sql: string; readonly params?: readonly SqlValue[] }}[];
    }}
  | {{ readonly id: number; readonly kind: "syncPull" }}
  | {{ readonly id: number; readonly kind: "syncPush" }}
  | {{ readonly id: number; readonly kind: "close" }};

export type TursoWorkerResponse =
  | {{ readonly id: number; readonly ok: true; readonly result: unknown; readonly storage_tier: TursoStorageTier }}
  | {{ readonly id: number; readonly ok: false; readonly error: string; readonly storage_tier: TursoStorageTier }};

interface WasmPreparedStatement {{
  all(params?: readonly SqlValue[]): Promise<unknown[]>;
  run(params?: readonly SqlValue[]): Promise<{{ changes: number }}>;
}}

interface WasmDatabaseHandle {{
  exec(sql: string): Promise<void>;
  prepare(sql: string): WasmPreparedStatement;
  pull?(): Promise<void>;
  push?(): Promise<void>;
  exportSnapshot?(): Promise<Uint8Array>;
  importSnapshot?(bytes: Uint8Array): Promise<void>;
  close(): Promise<void>;
}}

export const TURSO_WEB_NOTICE = {{
  topology: "local-first",
  engine: "@tursodatabase/database-wasm",
  sync_engine: "@tursodatabase/sync-wasm",
  lock_name: "vox-turso-tx-lease",
  yield_channel: "vox-turso-lease-yield",
}} as const;

{ddl_block}
const LEASE_LOCK_NAME = "vox-turso-tx-lease";
const LEASE_CHANNEL_NAME = "vox-turso-lease-yield";
const IDB_SNAPSHOT_DB = "vox-turso-tier-b-snapshots";
const IDB_SNAPSHOT_STORE = "slots";

let dbHandle: WasmDatabaseHandle | null = null;
let initPromise: Promise<WasmDatabaseHandle> | null = null;
let leaseQueue: Promise<unknown> = Promise.resolve();
let activeStorageTier: TursoStorageTier =
  globalThis.crossOriginIsolated === true ? "opfs-sab" : "idb-snapshot";
let snapshotGeneration = 0;

const yieldChannel =
  typeof BroadcastChannel !== "undefined" ? new BroadcastChannel(LEASE_CHANNEL_NAME) : null;
let pendingRemoteContention = false;

if (yieldChannel !== null) {{
  yieldChannel.onmessage = (ev: MessageEvent<{{ type?: string }}>) => {{
    if (ev.data?.type === "lease-request") {{
      pendingRemoteContention = true;
    }}
  }};
}}

async function withShortTransactionLease<T>(work: () => Promise<T>): Promise<T> {{
  const run = async (): Promise<T> => {{
    yieldChannel?.postMessage({{ type: "lease-request" }});
    const navLocks = globalThis.navigator?.locks;
    if (navLocks === undefined || typeof navLocks.request !== "function") {{
      throw new Error(
        "Web Locks API (navigator.locks) is required for local-first multi-tab transaction coordination.",
      );
    }}
    return navLocks.request(LEASE_LOCK_NAME, {{ mode: "exclusive" }}, async () => {{
      try {{
        return await work();
      }} finally {{
        if (pendingRemoteContention) {{
          pendingRemoteContention = false;
          yieldChannel?.postMessage({{ type: "lease-released" }});
        }}
      }}
    }});
  }};
  const chained = leaseQueue.then(run, run);
  leaseQueue = chained.then(
    () => undefined,
    () => undefined,
  );
  return chained;
}}

interface TierBSnapshotRecord {{
  readonly generation: number;
  readonly bytes: Uint8Array;
  readonly committedAtMs: number;
}}

async function loadLatestTierBSnapshot(): Promise<TierBSnapshotRecord | null> {{
  if (activeStorageTier !== "idb-snapshot" || typeof indexedDB === "undefined") {{
    return null;
  }}
  return new Promise<TierBSnapshotRecord | null>((resolve, reject) => {{
    const openReq = indexedDB.open(IDB_SNAPSHOT_DB, 1);
    openReq.onupgradeneeded = () => {{
      const idb = openReq.result;
      if (!idb.objectStoreNames.contains(IDB_SNAPSHOT_STORE)) {{
        idb.createObjectStore(IDB_SNAPSHOT_STORE);
      }}
    }};
    openReq.onerror = () => reject(openReq.error ?? new Error("IndexedDB snapshot open failed"));
    openReq.onsuccess = () => {{
      const idb = openReq.result;
      const tx = idb.transaction(IDB_SNAPSHOT_STORE, "readonly");
      const store = tx.objectStore(IDB_SNAPSHOT_STORE);
      const evenReq = store.get("slot_even");
      const oddReq = store.get("slot_odd");
      tx.oncomplete = () => {{
        const candidates = [evenReq.result, oddReq.result].filter(
          (r): r is TierBSnapshotRecord =>
            r !== undefined &&
            r !== null &&
            typeof r.generation === "number" &&
            r.bytes instanceof Uint8Array &&
            r.bytes.byteLength > 0,
        );
        candidates.sort((a, b) => b.generation - a.generation);
        idb.close();
        resolve(candidates[0] ?? null);
      }};
      tx.onerror = () => {{
        idb.close();
        reject(tx.error ?? new Error("IndexedDB snapshot read failed"));
      }};
      tx.onabort = () => {{
        idb.close();
        reject(tx.error ?? new Error("IndexedDB snapshot read aborted"));
      }};
    }};
  }});
}}

/** Tier-B reload helper: pull newer cross-tab committed snapshots before reading or writing. */
async function reconcileTierBSnapshotIfStale(db: WasmDatabaseHandle): Promise<void> {{
  if (activeStorageTier !== "idb-snapshot" || typeof indexedDB === "undefined") {{
    return;
  }}
  const latest = await loadLatestTierBSnapshot();
  if (latest !== null && latest.generation > snapshotGeneration) {{
    if (typeof db.importSnapshot !== "function") {{
      throw new Error(
        "Tier-B local-first IndexedDB restore requires WasmDatabaseHandle.importSnapshot() or crossOriginIsolated OPFS.",
      );
    }}
    await db.importSnapshot(latest.bytes);
    snapshotGeneration = latest.generation;
  }}
}}

/** Tier-B atomic two-slot generation-tagged IndexedDB snapshot (`CDX-03`: resolves only on `transaction.oncomplete`). */
async function persistTierBSnapshot(db: WasmDatabaseHandle): Promise<void> {{
  if (activeStorageTier !== "idb-snapshot" || typeof indexedDB === "undefined") {{
    return;
  }}
  if (typeof db.exportSnapshot !== "function") {{
    throw new Error(
      "Tier-B local-first IndexedDB persistence requires WasmDatabaseHandle.exportSnapshot()/importSnapshot() or crossOriginIsolated OPFS.",
    );
  }}
  const payload = await db.exportSnapshot();
  if (!(payload instanceof Uint8Array) || payload.byteLength === 0) {{
    throw new Error("Tier-B local-first IndexedDB snapshot export returned empty bytes.");
  }}
  const nextGen = snapshotGeneration + 1;
  const slotKey = nextGen % 2 === 0 ? "slot_even" : "slot_odd";

  await new Promise<void>((resolve, reject) => {{
    const openReq = indexedDB.open(IDB_SNAPSHOT_DB, 1);
    openReq.onupgradeneeded = () => {{
      const idb = openReq.result;
      if (!idb.objectStoreNames.contains(IDB_SNAPSHOT_STORE)) {{
        idb.createObjectStore(IDB_SNAPSHOT_STORE);
      }}
    }};
    openReq.onerror = () => reject(openReq.error ?? new Error("IndexedDB snapshot open failed"));
    openReq.onsuccess = () => {{
      const idb = openReq.result;
      const tx = idb.transaction(IDB_SNAPSHOT_STORE, "readwrite");
      const store = tx.objectStore(IDB_SNAPSHOT_STORE);
      store.put({{ generation: nextGen, bytes: payload, committedAtMs: Date.now() }}, slotKey);
      tx.oncomplete = () => {{
        snapshotGeneration = nextGen;
        idb.close();
        resolve();
      }};
      tx.onerror = () => {{
        idb.close();
        reject(tx.error ?? new Error("IndexedDB snapshot transaction failed"));
      }};
      tx.onabort = () => {{
        idb.close();
        reject(tx.error ?? new Error("IndexedDB snapshot transaction aborted"));
      }};
    }};
  }});
}}

async function ensureInitialized(config?: TursoWorkerInitConfig): Promise<WasmDatabaseHandle> {{
  if (dbHandle !== null) {{
    return dbHandle;
  }}
  if (initPromise !== null) {{
    return initPromise;
  }}
  initPromise = (async () => {{
    activeStorageTier = globalThis.crossOriginIsolated === true ? "opfs-sab" : "idb-snapshot";
    const dbPath =
      activeStorageTier === "opfs-sab"
        ? `opfs://${{config?.dbName ?? "vox-local-first.db"}}`
        : ":memory:";

    const handle: WasmDatabaseHandle =
      config?.syncUrl !== undefined && config.syncUrl.length > 0
        ? ((await connectSyncWasm({{
            path: dbPath,
            url: config.syncUrl,
            authToken: config.authToken,
          }})) as unknown as WasmDatabaseHandle)
        : ((await connectLocalWasm(dbPath)) as unknown as WasmDatabaseHandle);

    await withShortTransactionLease(async () => {{
      if (activeStorageTier === "idb-snapshot") {{
        const latest = await loadLatestTierBSnapshot();
        if (latest !== null) {{
          if (typeof handle.importSnapshot !== "function") {{
            throw new Error(
              "Tier-B local-first IndexedDB restore requires WasmDatabaseHandle.importSnapshot() or crossOriginIsolated OPFS.",
            );
          }}
          await handle.importSnapshot(latest.bytes);
          snapshotGeneration = latest.generation;
        }}
      }}
      for (const ddl of SCHEMA_DDL) {{
        await handle.exec(ddl);
      }}
      await persistTierBSnapshot(handle);
    }});

    dbHandle = handle;
    return handle;
  }})().catch((err) => {{
    initPromise = null;
    throw err;
  }});
  return initPromise;
}}

globalThis.addEventListener("message", (event: MessageEvent<TursoWorkerRequest>) => {{
  const req = event.data;
  void (async () => {{
    try {{
      let result: unknown = null;
      if (req.kind === "init") {{
        await ensureInitialized(req.config);
        result = {{ initialized: true, storage_tier: activeStorageTier }};
      }} else if (req.kind === "query") {{
        const db = await ensureInitialized();
        result = await withShortTransactionLease(async () => {{
          await reconcileTierBSnapshotIfStale(db);
          const stmt = db.prepare(req.sql);
          return stmt.all(req.params ?? []);
        }});
      }} else if (req.kind === "execute") {{
        const db = await ensureInitialized();
        result = await withShortTransactionLease(async () => {{
          await reconcileTierBSnapshotIfStale(db);
          const stmt = db.prepare(req.sql);
          const out = await stmt.run(req.params ?? []);
          await persistTierBSnapshot(db);
          return out;
        }});
      }} else if (req.kind === "transaction") {{
        const db = await ensureInitialized();
        result = await withShortTransactionLease(async () => {{
          await reconcileTierBSnapshotIfStale(db);
          await db.exec("BEGIN IMMEDIATE");
          try {{
            const outcomes: unknown[] = [];
            for (const step of req.statements) {{
              const stmt = db.prepare(step.sql);
              outcomes.push(await stmt.run(step.params ?? []));
            }}
            await db.exec("COMMIT");
            await persistTierBSnapshot(db);
            return outcomes;
          }} catch (txErr) {{
            try {{
              await db.exec("ROLLBACK");
            }} catch {{
              // Preserve the original transaction error when rollback also fails.
            }}
            throw txErr;
          }}
        }});
      }} else if (req.kind === "syncPull") {{
        const db = await ensureInitialized();
        await withShortTransactionLease(async () => {{
          await reconcileTierBSnapshotIfStale(db);
          if (typeof db.pull === "function") {{
            await db.pull();
            await persistTierBSnapshot(db);
          }}
        }});
        result = {{ synced: "pull" }};
      }} else if (req.kind === "syncPush") {{
        const db = await ensureInitialized();
        await withShortTransactionLease(async () => {{
          await reconcileTierBSnapshotIfStale(db);
          if (typeof db.push === "function") {{
            await db.push();
          }}
        }});
        result = {{ synced: "push" }};
      }} else if (req.kind === "close") {{
        if (dbHandle !== null) {{
          const closing = dbHandle;
          dbHandle = null;
          initPromise = null;
          await withShortTransactionLease(async () => {{
            await reconcileTierBSnapshotIfStale(closing);
            await persistTierBSnapshot(closing);
            if (typeof closing.push === "function") {{
              await closing.push();
            }}
            await closing.close();
          }});
        }}
        result = {{ closed: true }};
      }}

      const okResp: TursoWorkerResponse = {{
        id: req.id,
        ok: true,
        result,
        storage_tier: activeStorageTier,
      }};
      globalThis.postMessage(okResp);
    }} catch (err) {{
      const errResp: TursoWorkerResponse = {{
        id: req.id,
        ok: false,
        error: err instanceof Error ? err.message : String(err),
        storage_tier: activeStorageTier,
      }};
      globalThis.postMessage(errResp);
    }}
  }})();
}});
"#
    )
}

fn emit_ephemeral_worker_ts(ddl_statements: &[String]) -> String {
    let ddl_block = format_ts_ddl_array(ddl_statements);
    format!(
        r#"// Generated by `vox-codegen::turso_web` — Dedicated Web Worker for `ephemeral` (`:memory:`) TursoDB WASM.
// Non-persistent sandbox / preview database; carries explicit `storage_tier: "ephemeral"` metadata.

import {{ connect as connectLocalWasm }} from "@tursodatabase/database-wasm";

export type SqlValue = string | number | bigint | boolean | Uint8Array | null;

export const TURSO_WEB_NOTICE = {{
  topology: "ephemeral",
  mode: ":memory:",
  storage_tier: "ephemeral",
  persistent: false,
  notice: "In-memory ephemeral TursoDB WASM store; all rows reset when the browser tab or preview sandbox unloads.",
}} as const;

export type TursoWorkerRequest =
  | {{ readonly id: number; readonly kind: "init" }}
  | {{ readonly id: number; readonly kind: "query"; readonly sql: string; readonly params?: readonly SqlValue[] }}
  | {{ readonly id: number; readonly kind: "execute"; readonly sql: string; readonly params?: readonly SqlValue[] }}
  | {{
      readonly id: number;
      readonly kind: "transaction";
      readonly statements: readonly {{ readonly sql: string; readonly params?: readonly SqlValue[] }}[];
    }}
  | {{ readonly id: number; readonly kind: "close" }};

export type TursoWorkerResponse =
  | {{ readonly id: number; readonly ok: true; readonly result: unknown; readonly storage_tier: "ephemeral" }}
  | {{ readonly id: number; readonly ok: false; readonly error: string; readonly storage_tier: "ephemeral" }};

interface WasmPreparedStatement {{
  all(params?: readonly SqlValue[]): Promise<unknown[]>;
  run(params?: readonly SqlValue[]): Promise<{{ changes: number }}>;
}}

interface WasmDatabaseHandle {{
  exec(sql: string): Promise<void>;
  prepare(sql: string): WasmPreparedStatement;
  close(): Promise<void>;
}}

{ddl_block}
let dbHandle: WasmDatabaseHandle | null = null;
let initPromise: Promise<WasmDatabaseHandle> | null = null;

async function ensureMemoryDb(): Promise<WasmDatabaseHandle> {{
  if (dbHandle !== null) {{
    return dbHandle;
  }}
  if (initPromise !== null) {{
    return initPromise;
  }}
  initPromise = (async () => {{
    const handle = (await connectLocalWasm(":memory:")) as unknown as WasmDatabaseHandle;
    for (const ddl of SCHEMA_DDL) {{
      await handle.exec(ddl);
    }}
    dbHandle = handle;
    return handle;
  }})().catch((err) => {{
    initPromise = null;
    throw err;
  }});
  return initPromise;
}}

globalThis.addEventListener("message", (event: MessageEvent<TursoWorkerRequest>) => {{
  const req = event.data;
  void (async () => {{
    try {{
      let result: unknown = null;
      if (req.kind === "init") {{
        await ensureMemoryDb();
        result = {{ initialized: true, ...TURSO_WEB_NOTICE }};
      }} else if (req.kind === "query") {{
        const db = await ensureMemoryDb();
        result = await db.prepare(req.sql).all(req.params ?? []);
      }} else if (req.kind === "execute") {{
        const db = await ensureMemoryDb();
        result = await db.prepare(req.sql).run(req.params ?? []);
      }} else if (req.kind === "transaction") {{
        const db = await ensureMemoryDb();
        await db.exec("BEGIN IMMEDIATE");
        try {{
          const outcomes: unknown[] = [];
          for (const step of req.statements) {{
            outcomes.push(await db.prepare(step.sql).run(step.params ?? []));
          }}
          await db.exec("COMMIT");
          result = outcomes;
        }} catch (txErr) {{
          try {{
            await db.exec("ROLLBACK");
          }} catch {{
            // Preserve the original transaction error when rollback also fails.
          }}
          throw txErr;
        }}
      }} else if (req.kind === "close") {{
        if (dbHandle !== null) {{
          const closing = dbHandle;
          dbHandle = null;
          initPromise = null;
          await closing.close();
        }}
        result = {{ closed: true }};
      }}

      const okResp: TursoWorkerResponse = {{
        id: req.id,
        ok: true,
        result,
        storage_tier: "ephemeral",
      }};
      globalThis.postMessage(okResp);
    }} catch (err) {{
      const errResp: TursoWorkerResponse = {{
        id: req.id,
        ok: false,
        error: err instanceof Error ? err.message : String(err),
        storage_tier: "ephemeral",
      }};
      globalThis.postMessage(errResp);
    }}
  }})();
}});
"#
    )
}

fn emit_table_ts_types_and_helpers(hir: &HirModule, worker_mode: bool) -> String {
    let mut out = String::new();
    for table in &hir.tables {
        let type_name = &table.name;
        let table_sql = table_live_name(table);
        out.push_str(&format!(
            "export interface {type_name}Row {{\n  readonly _id: number;\n"
        ));
        for field in &table.fields {
            out.push_str(&format!(
                "  readonly {}: {};\n",
                field.name,
                hir_type_to_ts(&field.type_ann)
            ));
        }
        out.push_str("}\n\n");

        if worker_mode && !table.fields.is_empty() {
            let insert_type = format!("Omit<{type_name}Row, \"_id\">");
            let cols: Vec<&str> = table.fields.iter().map(|f| f.name.as_str()).collect();
            let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{i}")).collect();
            let bind_items: Vec<String> = table
                .fields
                .iter()
                .map(|f| format!("row.{} as SqlValue", f.name))
                .collect();
            let fn_suffix = to_snake_case(type_name);
            out.push_str(&format!(
                r#"export async function insert_{fn_suffix}(client: TursoWebClient, row: {insert_type}): Promise<number> {{
  const rows = await client.query<{{ readonly _id: number }}>(
    "INSERT INTO {table_sql} ({cols_sql}) VALUES ({placeholders_sql}) RETURNING _id",
    [{binds_sql}],
  );
  if (rows.length === 0) {{
    throw new Error("INSERT INTO {table_sql} RETURNING _id returned zero rows");
  }}
  return rows[0]._id;
}}

export async function list_{fn_suffix}(client: TursoWebClient): Promise<readonly {type_name}Row[]> {{
  return client.query<{type_name}Row>("SELECT * FROM {table_sql} ORDER BY _id ASC");
}}

"#,
                cols_sql = cols.join(", "),
                placeholders_sql = placeholders.join(", "),
                binds_sql = bind_items.join(", "),
            ));
        }
    }
    out
}

fn emit_worker_backed_client_ts(hir: &HirModule, topology: WebDbTopology) -> String {
    let topology_slug = topology_as_slug(topology);
    let default_tier = if topology == WebDbTopology::Ephemeral {
        "ephemeral"
    } else {
        "opfs-sab"
    };
    let table_helpers = emit_table_ts_types_and_helpers(hir, true);

    format!(
        r#"// Generated by `vox-codegen::turso_web` — typed async RPC client for `{topology_slug}` TursoDB Worker.

export type SqlValue = string | number | bigint | boolean | Uint8Array | null;
export type TursoStorageTier = "opfs-sab" | "idb-snapshot" | "ephemeral";

export interface TursoClientInitOptions {{
  readonly dbName?: string;
  readonly syncUrl?: string;
  readonly authToken?: string;
}}

interface PendingCall {{
  readonly resolve: (value: unknown) => void;
  readonly reject: (reason: Error) => void;
}}

interface WorkerEnvelope {{
  readonly id: number;
  readonly ok: boolean;
  readonly result?: unknown;
  readonly error?: string;
  readonly storage_tier: TursoStorageTier;
}}

export class TursoWebClient {{
  public readonly topology = "{topology_slug}" as const;
  private readonly worker: Worker;
  private nextId = 1;
  private storageTier: TursoStorageTier = "{default_tier}";
  private readonly pending = new Map<number, PendingCall>();

  public constructor(workerUrl: URL = new URL("./turso-worker.ts", import.meta.url)) {{
    this.worker = new Worker(workerUrl, {{ type: "module" }});
    this.worker.onmessage = (event: MessageEvent<WorkerEnvelope>) => {{
      const msg = event.data;
      this.storageTier = msg.storage_tier;
      const entry = this.pending.get(msg.id);
      if (entry === undefined) {{
        return;
      }}
      this.pending.delete(msg.id);
      if (msg.ok) {{
        entry.resolve(msg.result);
      }} else {{
        entry.reject(new Error(msg.error ?? "TursoDB WASM Worker request failed"));
      }}
    }};
    this.worker.onerror = (event: ErrorEvent) => {{
      this.rejectAllPending(new Error(event.message || "TursoDB WASM Worker runtime error"));
    }};
    this.worker.onmessageerror = () => {{
      this.rejectAllPending(new Error("TursoDB WASM Worker message deserialization failed"));
    }};
  }}

  private rejectAllPending(err: Error): void {{
    for (const [id, entry] of this.pending) {{
      this.pending.delete(id);
      entry.reject(err);
    }}
  }}

  public getStorageTier(): TursoStorageTier {{
    return this.storageTier;
  }}

  private callWorker<T>(payload: Record<string, unknown>): Promise<T> {{
    const id = this.nextId;
    this.nextId += 1;
    return new Promise<T>((resolve, reject) => {{
      this.pending.set(id, {{
        resolve: (val: unknown) => resolve(val as T),
        reject,
      }});
      this.worker.postMessage({{ ...payload, id }});
    }});
  }}

  public async init(config?: TursoClientInitOptions): Promise<void> {{
    await this.callWorker<unknown>({{ kind: "init", config }});
  }}

  public async query<TRow = Record<string, unknown>>(
    sql: string,
    params: readonly SqlValue[] = [],
  ): Promise<readonly TRow[]> {{
    return this.callWorker<readonly TRow[]>({{ kind: "query", sql, params }});
  }}

  public async execute(
    sql: string,
    params: readonly SqlValue[] = [],
  ): Promise<{{ readonly changes: number }}> {{
    return this.callWorker<{{ readonly changes: number }}>({{ kind: "execute", sql, params }});
  }}

  public async transaction(
    statements: readonly {{ readonly sql: string; readonly params?: readonly SqlValue[] }}[],
  ): Promise<readonly unknown[]> {{
    return this.callWorker<readonly unknown[]>({{ kind: "transaction", statements }});
  }}

  public async syncPull(): Promise<void> {{
    if (this.topology === "local-first") {{
      await this.callWorker<unknown>({{ kind: "syncPull" }});
    }}
  }}

  public async flushSync(): Promise<void> {{
    if (this.topology === "local-first") {{
      await this.callWorker<unknown>({{ kind: "syncPush" }});
    }}
  }}

  public async close(): Promise<void> {{
    try {{
      await this.callWorker<unknown>({{ kind: "close" }});
    }} finally {{
      this.worker.terminate();
      this.rejectAllPending(new Error("TursoDB WASM Worker closed"));
    }}
  }}
}}

{table_helpers}"#
    )
}

fn emit_client_server_rpc_client_ts(hir: &HirModule) -> String {
    let table_types = emit_table_ts_types_and_helpers(hir, false);
    let mut endpoint_wrappers = String::new();

    for ep in &hir.endpoint_fns {
        let fn_name = &ep.name;
        let route_path = &ep.route_path;
        let method = match ep.kind {
            HirEndpointKind::Query => "GET",
            HirEndpointKind::Mutation | HirEndpointKind::Server => "POST",
        };
        let ret_ts = ep
            .return_type
            .as_ref()
            .map(hir_type_to_ts)
            .unwrap_or_else(|| "unknown".to_string());
        let route_json = serde_json::to_string(route_path).unwrap_or_else(|_| "\"/\"".to_string());
        let method_json = serde_json::to_string(method).unwrap_or_else(|_| "\"POST\"".to_string());
        endpoint_wrappers.push_str(&format!(
            r#"export async function rpc_{fn_name}(
  client: TursoRemoteRpcClient,
  args: Readonly<Record<string, unknown>> = {{}},
): Promise<{ret_ts}> {{
  return client.callEndpoint<{ret_ts}>({route_json}, {method_json}, args);
}}

"#
        ));
    }

    format!(
        r#"// Generated by `vox-codegen::turso_web` — `client-server` topology TursoDB RPC adapter.
// Zero local WASM database bytes: routes all queries and mutations through typed `vox-client.ts`
// HTTP/JSON RPC transport to the server-hosted TursoDB instance.

import * as voxClient from "./vox-client";

export const TURSO_WEB_TOPOLOGY = {{
  topology: "client-server",
  local_wasm_db: false,
  storage_tier: "remote-rpc",
  transport_module: "./vox-client",
}} as const;

export interface TursoRemoteRpcOptions {{
  readonly baseUrl?: string;
  readonly headers?: Readonly<Record<string, string>>;
}}

export class TursoRemoteRpcClient {{
  public readonly topology = "client-server" as const;
  public readonly localWasmDb = false as const;
  private readonly baseUrl: string;
  private readonly defaultHeaders: Readonly<Record<string, string>>;

  public constructor(options: TursoRemoteRpcOptions = {{}}) {{
    const clientModule = voxClient as Readonly<Record<string, unknown>>;
    const fallbackBase =
      typeof clientModule["DEFAULT_API_BASE"] === "string" ? clientModule["DEFAULT_API_BASE"] : "";
    this.baseUrl = options.baseUrl ?? fallbackBase;
    this.defaultHeaders = options.headers ?? {{}};
  }}

  public getStorageTier(): "remote-rpc" {{
    return "remote-rpc";
  }}

  public async callEndpoint<TResult>(
    routePath: string,
    method: "GET" | "POST",
    args: Readonly<Record<string, unknown>> = {{}},
  ): Promise<TResult> {{
    let url = `${{this.baseUrl}}${{routePath}}`;
    const init: RequestInit = {{
      method,
      headers: {{
        "Content-Type": "application/json",
        ...this.defaultHeaders,
      }},
    }};

    if (method === "GET") {{
      const keys = Object.keys(args).sort();
      if (keys.length > 0) {{
        const qs = keys
          .filter((k) => args[k] !== undefined)
          .map((k) => `${{encodeURIComponent(k)}}=${{encodeURIComponent(JSON.stringify(args[k]))}}`)
          .join("&");
        if (qs.length > 0) {{
          url = `${{url}}?${{qs}}`;
        }}
      }}
    }} else {{
      init.body = JSON.stringify(args);
    }}

    const response = await fetch(url, init);
    if (!response.ok) {{
      const text = await response.text();
      throw new Error(`Vox client-server TursoDB RPC ${{routePath}} failed (${{response.status}}): ${{text}}`);
    }}
    return (await response.json()) as TResult;
  }}
}}

{table_types}{endpoint_wrappers}"#
    )
}

fn stmts_use_fts5(stmts: &[HirStmt]) -> bool {
    stmts.iter().any(stmt_uses_fts5)
}

fn stmt_uses_fts5(stmt: &HirStmt) -> bool {
    match stmt {
        HirStmt::Let { value, .. } => expr_uses_fts5(value),
        HirStmt::Assign { target, value, .. } => expr_uses_fts5(target) || expr_uses_fts5(value),
        HirStmt::Return { value, .. } => value.as_ref().is_some_and(expr_uses_fts5),
        HirStmt::Expr { expr, .. } => expr_uses_fts5(expr),
        HirStmt::While {
            condition, body, ..
        } => expr_uses_fts5(condition) || stmts_use_fts5(body),
        HirStmt::Loop { body, .. } => stmts_use_fts5(body),
        HirStmt::Break { .. } | HirStmt::Continue { .. } => false,
    }
}

fn args_use_fts5(args: &[HirArg]) -> bool {
    args.iter().any(|a| expr_uses_fts5(&a.value))
}

fn expr_uses_fts5(expr: &HirExpr) -> bool {
    match expr {
        HirExpr::StringLit(s, _) => {
            let lower = s.to_ascii_lowercase();
            lower.contains("using fts5") || lower.contains("fts5(")
        }
        HirExpr::MethodCall(recv, _, args, plan, _) => {
            let plan_uses_fts = plan.as_deref().is_some_and(|p| {
                matches!(
                    p.capabilities.retrieval_mode,
                    Some(HirDbRetrievalMode::Fts | HirDbRetrievalMode::Hybrid)
                )
            });
            plan_uses_fts || expr_uses_fts5(recv) || args_use_fts5(args)
        }
        HirExpr::Call(callee, args, _, _) => expr_uses_fts5(callee) || args_use_fts5(args),
        HirExpr::FieldAccess(base, _, _)
        | HirExpr::Unary(_, base, _)
        | HirExpr::Spawn(base, _)
        | HirExpr::Lambda(_, _, base, _, _) => expr_uses_fts5(base),
        HirExpr::Try(t) => expr_uses_fts5(&t.target),
        HirExpr::Binary(_, a, b, _) | HirExpr::With(a, b, _) | HirExpr::Index(a, b, _) => {
            expr_uses_fts5(a) || expr_uses_fts5(b)
        }
        HirExpr::ObjectLit(entries, _) => entries.iter().any(|(_, v)| expr_uses_fts5(v)),
        HirExpr::ListLit(items, _)
        | HirExpr::TupleLit(items, _)
        | HirExpr::JsxFragment(items, _) => items.iter().any(expr_uses_fts5),
        HirExpr::Match(scrutinee, arms, _) => {
            expr_uses_fts5(scrutinee)
                || arms.iter().any(|arm| {
                    arm.guard.as_deref().is_some_and(expr_uses_fts5) || expr_uses_fts5(&arm.body)
                })
        }
        HirExpr::If(cond, then_stmts, else_stmts, _) => {
            expr_uses_fts5(cond)
                || stmts_use_fts5(then_stmts)
                || else_stmts.as_deref().is_some_and(stmts_use_fts5)
        }
        HirExpr::For(_, _, iter, body, key, _) => {
            expr_uses_fts5(iter)
                || expr_uses_fts5(body)
                || key.as_deref().is_some_and(expr_uses_fts5)
        }
        HirExpr::Block(stmts, _) => stmts_use_fts5(stmts),
        HirExpr::Jsx(el) => {
            el.attributes.iter().any(|a| expr_uses_fts5(&a.value))
                || el.children.iter().any(expr_uses_fts5)
        }
        HirExpr::JsxSelfClosing(el) => el.attributes.iter().any(|a| expr_uses_fts5(&a.value)),
        HirExpr::IntLit(_, _)
        | HirExpr::FloatLit(_, _)
        | HirExpr::BoolLit(_, _)
        | HirExpr::DecimalLit(_, _)
        | HirExpr::Ident(_, _)
        | HirExpr::AsyncView(_)
        | HirExpr::WorkflowVersion(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        TursoWebArtifacts, WebDbTopology, emit_turso_web_artifacts, validate_turso_browser_schema,
    };
    use vox_compiler::ast::span::Span;
    use vox_compiler::hir::{
        DefId, HirModule, HirSearchIndex, HirTable, HirTableField, HirType, HirVectorIndex,
        lower_module,
    };
    use vox_compiler::lexer::lex;
    use vox_compiler::parser::parse;

    fn sample_note_hir() -> HirModule {
        let src = r#"
table Note {
    title: str
    views: int
}
"#;
        let ast = parse(lex(src)).expect("parse table Note");
        lower_module(&ast)
    }

    fn sample_hir_with_search_index() -> HirModule {
        let mut hir = HirModule::default();
        hir.tables.push(HirTable {
            id: DefId(1),
            name: "Article".to_string(),
            fields: vec![HirTableField {
                name: "body".to_string(),
                type_ann: HirType::Named("str".to_string()),
                span: Span::new(0, 10),
            }],
            primary_key: None,
            is_extern: false,
            source: None,
            is_pub: true,
            is_deprecated: false,
            span: Span::new(0, 20),
        });
        hir.search_indexes.push(HirSearchIndex {
            table_name: "Article".to_string(),
            index_name: "by_body_fts".to_string(),
            search_field: "body".to_string(),
            filter_fields: vec![],
            span: Span::new(21, 40),
        });
        hir.vector_indexes.push(HirVectorIndex {
            table_name: "Article".to_string(),
            index_name: "by_embedding".to_string(),
            column: "embedding".to_string(),
            dimensions: 384,
            filter_fields: vec![],
            span: Span::new(41, 60),
        });
        hir
    }

    #[test]
    fn validate_turso_browser_schema_flags_search_index_only_on_browser_wasm_topologies() {
        let hir = sample_hir_with_search_index();

        let local_diags = validate_turso_browser_schema(&hir, WebDbTopology::LocalFirst);
        assert_eq!(local_diags.len(), 1, "{local_diags:?}");
        assert!(local_diags[0].code.contains("FTS5"));
        assert!(local_diags[0].message.contains("SearchIndex"));
        assert!(local_diags[0].message.contains("by_body_fts"));
        assert!(local_diags[0].message.contains("vector32"));
        assert!(local_diags[0].message.contains("remote RPC"));

        let ephemeral_diags = validate_turso_browser_schema(&hir, WebDbTopology::Ephemeral);
        assert_eq!(ephemeral_diags.len(), 1, "{ephemeral_diags:?}");
        assert!(ephemeral_diags[0].message.contains("FTS5"));

        let server_diags = validate_turso_browser_schema(&hir, WebDbTopology::ClientServer);
        assert!(
            server_diags.is_empty(),
            "client-server executes on server TursoDB and must not flag browser WASM FTS5 limits"
        );
    }

    #[test]
    fn emit_turso_web_artifacts_local_first_emits_worker_client_and_coop_coep_headers() {
        let hir = sample_note_hir();
        let bundle: TursoWebArtifacts = emit_turso_web_artifacts(&hir, WebDbTopology::LocalFirst);

        assert_eq!(bundle.topology, WebDbTopology::LocalFirst);
        assert!(bundle.diagnostics.is_empty());

        let worker_ts = bundle
            .files
            .get("src/turso-worker.ts")
            .expect("src/turso-worker.ts");
        assert!(worker_ts.contains("@tursodatabase/database-wasm"));
        assert!(worker_ts.contains("@tursodatabase/sync-wasm"));
        assert!(worker_ts.contains("opfs://"));
        assert!(worker_ts.contains("navigator?.locks"));
        assert!(worker_ts.contains("loadLatestTierBSnapshot"));
        assert!(worker_ts.contains("importSnapshot"));
        assert!(worker_ts.contains("initPromise"));
        assert!(worker_ts.contains("Web Locks API (navigator.locks) is required"));
        assert!(worker_ts.contains("BroadcastChannel"));
        assert!(worker_ts.contains("CREATE TABLE IF NOT EXISTS note"));
        assert!(worker_ts.contains("title TEXT NOT NULL"));
        assert!(worker_ts.contains("views INTEGER NOT NULL"));

        let client_ts = bundle
            .files
            .get("src/turso-client.ts")
            .expect("src/turso-client.ts");
        assert!(client_ts.contains("export class TursoWebClient"));
        assert!(
            client_ts.contains("INSERT INTO note (title, views) VALUES (?1, ?2) RETURNING _id")
        );

        let headers = bundle
            .files
            .get("public/_headers")
            .expect("public/_headers");
        assert!(headers.contains("Cross-Origin-Opener-Policy: same-origin"));
        assert!(headers.contains("Cross-Origin-Embedder-Policy: require-corp"));
    }

    #[test]
    fn emit_turso_web_artifacts_client_server_emits_zero_wasm_rpc_client() {
        let hir = sample_note_hir();
        let bundle = emit_turso_web_artifacts(&hir, WebDbTopology::ClientServer);

        assert_eq!(bundle.topology, WebDbTopology::ClientServer);
        assert!(bundle.diagnostics.is_empty());
        assert!(!bundle.files.contains_key("src/turso-worker.ts"));
        assert!(!bundle.files.contains_key("public/_headers"));

        let client_ts = bundle
            .files
            .get("src/turso-client.ts")
            .expect("src/turso-client.ts");
        assert!(client_ts.contains("./vox-client"));
        assert!(client_ts.contains("local_wasm_db: false"));
        assert!(!client_ts.contains("@tursodatabase/database-wasm"));
    }

    #[test]
    fn emit_turso_web_artifacts_ephemeral_emits_memory_worker_with_storage_tier_notice() {
        let hir = sample_hir_with_search_index();
        let bundle = emit_turso_web_artifacts(&hir, WebDbTopology::Ephemeral);

        assert_eq!(bundle.topology, WebDbTopology::Ephemeral);
        assert_eq!(bundle.diagnostics.len(), 1);
        assert!(!bundle.files.contains_key("public/_headers"));

        let worker_ts = bundle
            .files
            .get("src/turso-worker.ts")
            .expect("src/turso-worker.ts");
        assert!(worker_ts.contains("\":memory:\""));
        assert!(worker_ts.contains("storage_tier: \"ephemeral\""));
        assert!(worker_ts.contains("CREATE TABLE IF NOT EXISTS article"));
        assert!(worker_ts.contains("libsql_vector_idx(embedding)"));
        assert!(
            !worker_ts.contains("USING fts5"),
            "browser worker DDL must never emit FTS5 virtual tables"
        );
    }
}
