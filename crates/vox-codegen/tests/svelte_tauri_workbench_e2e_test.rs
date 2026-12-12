//! Standalone Svelte 5 + Tauri 2 workbench verification (`TAURI2-05`).
//!
//! Operates inside an isolated `tempfile::TempDir` copy of `examples/golden/svelte_tauri_workbench/`
//! so no `node_modules/`, `target/`, `dist/`, or `Cargo.lock` pollutes `examples/golden/`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical repo root")
}

fn workbench_root() -> PathBuf {
    repo_root().join("examples/golden/svelte_tauri_workbench")
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("mkdir dst");
    for entry in fs::read_dir(src).expect("read_dir src") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target);
        } else {
            fs::copy(&path, &target).expect("copy file");
        }
    }
}

fn rewrite_src_tauri_manifest_for_offline_check(raw: &str, repo: &Path) -> String {
    let crates_abs = repo.join("crates").to_string_lossy().replace('\\', "/");
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("vox-") && line.contains('=') {
            let crate_name = trimmed.split('=').next().unwrap_or("").trim();
            let crate_path = format!("{crates_abs}/{crate_name}");
            let mut updated = line.to_string();
            if let Some(git_start) = updated.find("git = ") {
                if let Some(brace_end) = updated[git_start..].find('}') {
                    let tail = &updated[git_start..git_start + brace_end];
                    let extra = if let Some(rest_idx) = tail.find(", default-features") {
                        &tail[rest_idx..]
                    } else if let Some(rest_idx) = tail.find(", features") {
                        &tail[rest_idx..]
                    } else {
                        ""
                    };
                    let head = &updated[..git_start];
                    let after = &updated[git_start + brace_end..];
                    updated = format!("{head}path = \"{crate_path}\"{extra}{after}");
                }
            } else {
                for prefix in ["../../../../crates/", "../../../crates/"] {
                    if updated.contains(prefix) {
                        updated = updated.replace(prefix, &format!("{crates_abs}/"));
                        break;
                    }
                }
            }
            lines.push(updated);
        } else if trimmed.starts_with("proptest = ") {
            // `--offline` can only use crates the workspace already fetched, and the workspace
            // turns proptest's default features (fork -> rusty-fork) off.
            lines.push(
                r#"proptest = { version = "1", default-features = false, features = ["std"] }"#
                    .to_string(),
            );
        } else {
            lines.push(line.to_string());
        }
    }
    lines.join("\n") + "\n"
}

fn emit_svelte5_ambient_dts() -> &'static str {
    r#"
declare function $props<T = any>(): T;
declare function $state<T = any>(init: T): T;
declare namespace $state {
  export function raw<T = any>(init: T): T;
}
declare function $derived<T = any>(value: T): T;
declare namespace $derived {
  export function by<T = any>(fn: () => T): T;
}
declare function $effect(fn: () => void | (() => void)): void;
declare function $bindable<T = any>(fallback?: T): T;

declare module "svelte" {
  export type Snippet<Parameters extends unknown[] = []> = {
    (...args: Parameters): unknown;
  };
}

declare module "svelte/store" {
  export function writable<T>(value: T): {
    subscribe: (run: (v: T) => void) => () => void;
    set: (v: T) => void;
    update: (fn: (v: T) => T) => void;
  };
}

declare module "zod" {
  export const z: any;
}

declare module "@tauri-apps/api/core" {
  export function invoke<T = any>(cmd: string, args?: unknown): Promise<T>;
  export class Channel<T = any> {
    onmessage?: (message: T) => void;
  }
}
"#
}

fn extract_svelte_script_ts(svelte_src: &str) -> &str {
    let open = "<script lang=\"ts\">\n";
    let start = svelte_src.find(open).expect("<script lang=\"ts\"> open") + open.len();
    let end = svelte_src[start..]
        .find("\n</script>")
        .map(|i| start + i)
        .expect("</script> close");
    &svelte_src[start..end]
}

#[test]
fn tauri2_05_workbench_rust_offline_check_and_least_privilege_capabilities() {
    let repo = repo_root();
    let wb = workbench_root();
    assert!(wb.join("workbench.vox").is_file(), "missing workbench.vox");
    assert!(
        wb.join("src-tauri/icons/icon.png").is_file(),
        "missing placeholder icon.png"
    );

    let main_rs =
        fs::read_to_string(wb.join("src-tauri/src/main.rs")).expect("read generated main.rs");
    assert!(
        !main_rs.contains("request[\""),
        "untyped serde_json::Value request indexing must not appear:\n{main_rs}"
    );
    assert!(main_rs.contains("pub struct VoxCommandError"), "{main_rs}");
    assert!(main_rs.contains("pub struct ListTasksRequest"), "{main_rs}");
    assert!(
        main_rs.contains("pub struct CreateTaskRequest"),
        "{main_rs}"
    );
    assert!(
        main_rs.contains("pub struct WatchEventsRequest"),
        "{main_rs}"
    );
    assert!(
        main_rs.contains("on_event: tauri::ipc::Channel<String>"),
        "{main_rs}"
    );
    assert!(
        main_rs.contains(".plugin(tauri_plugin_fs::init())"),
        "{main_rs}"
    );

    let cap_raw = fs::read_to_string(wb.join("src-tauri/capabilities/default.json"))
        .expect("read capabilities/default.json");
    let cap_json: serde_json::Value = serde_json::from_str(&cap_raw).expect("valid cap JSON");
    let perms: Vec<&str> = cap_json["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(perms.contains(&"core:default"), "{perms:?}");
    assert!(perms.contains(&"fs:allow-read"), "{perms:?}");
    assert!(perms.contains(&"fs:allow-write"), "{perms:?}");
    assert!(!perms.contains(&"shell:allow-execute"), "{perms:?}");
    assert!(!perms.contains(&"http:default"), "{perms:?}");

    let temp = tempfile::tempdir().expect("tempdir");
    copy_dir_recursive(&wb, temp.path());

    let raw_toml =
        fs::read_to_string(temp.path().join("src-tauri/Cargo.toml")).expect("read temp Cargo.toml");
    let rewritten = rewrite_src_tauri_manifest_for_offline_check(&raw_toml, &repo);
    fs::write(temp.path().join("src-tauri/Cargo.toml"), rewritten).expect("write temp Cargo.toml");
    let root_ws_toml =
        fs::read_to_string(temp.path().join("Cargo.toml")).expect("read temp workspace Cargo.toml");
    let aegis_path = repo
        .join("patches/aegis-0.9.8")
        .to_string_lossy()
        .replace('\\', "/");
    fs::write(
        temp.path().join("Cargo.toml"),
        format!("{root_ws_toml}\n[patch.crates-io]\naegis = {{ path = \"{aegis_path}\" }}\n"),
    )
    .expect("patch temp workspace Cargo.toml");
    fs::copy(repo.join("Cargo.lock"), temp.path().join("Cargo.lock")).expect("copy Cargo.lock");

    let target_dir = repo.join("target/svelte-tauri-workbench-check");
    let out = Command::new("cargo")
        .arg("check")
        .arg("--offline")
        .arg("--config")
        .arg("build.rustc-wrapper=\"\"")
        .current_dir(temp.path())
        .env("CARGO_TARGET_DIR", &target_dir)
        // Nightly runs this under `cargo llvm-cov`, whose wrapper/flags would instrument every
        // Tauri build script and proc macro (>540s instead of ~270s on a hosted runner).
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("run cargo check --offline");
    assert!(
        out.status.success(),
        "cargo check --offline on generated Tauri 2 workbench failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn tauri2_05_workbench_svelte5_tsc_vite_build_and_headless_chromium_cv() {
    let repo = repo_root();
    let wb = workbench_root();

    // Audit emitted Svelte 5 files for zero Svelte 4 legacy syntax.
    for entry in fs::read_dir(wb.join("src/lib")).expect("read src/lib") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("svelte") {
            let content = fs::read_to_string(&path).expect("read svelte");
            for banned in ["export let ", "createEventDispatcher", "on:click", "$: "] {
                assert!(
                    !content.contains(banned),
                    "{} contains banned Svelte 4 construct `{banned}`",
                    path.display()
                );
            }
        }
    }

    let node_modules = repo.join("crates/vox-gui/ui/node_modules");
    let tsc_bin = node_modules.join(".bin/tsc");
    let vite_bin = node_modules.join(".bin/vite");
    if (!tsc_bin.exists() || !vite_bin.exists())
        && std::env::var_os("VOX_REQUIRE_NODE_TESTS").is_none()
    {
        eprintln!(
            "skipping real tsc/vite/Playwright workbench verification: {} not installed",
            node_modules.display()
        );
        return;
    }
    assert!(tsc_bin.exists(), "missing tsc at {}", tsc_bin.display());
    assert!(vite_bin.exists(), "missing vite at {}", vite_bin.display());

    let temp = tempfile::tempdir().expect("tempdir");
    copy_dir_recursive(&wb, temp.path());
    let root = temp.path();

    // 1. Strict `tsc --noEmit` across all emitted `.ts` modules + extracted Svelte `<script lang="ts">`.
    fs::write(
        root.join("src/svelte5-ambient.d.ts"),
        emit_svelte5_ambient_dts(),
    )
    .expect("write ambient d.ts");
    for comp in ["LoadingPane", "ErrorPane", "WorkbenchView"] {
        let svelte_src =
            fs::read_to_string(root.join(format!("src/lib/{comp}.svelte"))).expect("read svelte");
        let script_ts = extract_svelte_script_ts(&svelte_src);
        fs::write(
            root.join(format!("src/lib/{comp}.script.ts")),
            format!("{script_ts}\nexport {{}};\n"),
        )
        .expect("write script.ts");
    }

    let tsconfig = r#"{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "lib": ["ES2022", "DOM"],
    "strict": true,
    "noEmit": true,
    "skipLibCheck": true,
    "allowImportingTsExtensions": true
  },
  "include": [
    "src/svelte5-ambient.d.ts",
    "src/lib/*.ts"
  ]
}
"#;
    fs::write(root.join("tsconfig.check.json"), tsconfig).expect("write tsconfig.check.json");
    let tsc_out = Command::new(&tsc_bin)
        .arg("--project")
        .arg(root.join("tsconfig.check.json"))
        .output()
        .expect("run tsc");
    assert!(
        tsc_out.status.success(),
        "tsc --noEmit failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&tsc_out.stdout),
        String::from_utf8_lossy(&tsc_out.stderr)
    );

    // 2. Real Vite bundle over emitted `vox-api.ts` + `commands.ts` + interactive workbench view.
    #[cfg(unix)]
    std::os::unix::fs::symlink(&node_modules, root.join("node_modules"))
        .expect("symlink node_modules into temp workbench");
    fs::create_dir_all(root.join(".svelte-kit")).expect("mkdir .svelte-kit");
    fs::write(root.join(".svelte-kit/tsconfig.json"), "{}\n").expect("write .svelte-kit tsconfig");
    let zod_shim = r#"
const pass = { parse: (x) => x, safeParse: (x) => ({ success: true, data: x }), optional: () => pass };
export const z = {
  object: () => pass,
  literal: () => pass,
  string: () => pass,
  unknown: () => pass,
  array: () => pass,
  any: () => pass,
};
"#;
    let zod_shim_path = root.join("src/zod-shim.js");
    fs::write(&zod_shim_path, zod_shim).expect("write zod shim");
    let zod_shim_abs = zod_shim_path.to_string_lossy().replace('\\', "/");
    let tauri_core_js = node_modules
        .join("@tauri-apps/api/core.js")
        .to_string_lossy()
        .replace('\\', "/");
    let vite_config = format!(
        r#"export default {{
  base: "./",
  resolve: {{
    alias: {{
      "zod": "{zod_shim_abs}",
      "@tauri-apps/api/core": "{tauri_core_js}",
    }},
  }},
}};
"#
    );
    fs::write(root.join("vite.config.ts"), vite_config).expect("write vite.config.ts");
    fs::write(
        root.join("index.html"),
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Workbench E2E</title>
    <style>
      body { margin: 0; font-family: system-ui, sans-serif; background: #ffffff; color: #111827; }
      .vox-col { display: flex; flex-direction: column; gap: 12px; padding: 16px; max-width: 960px; margin: 0 auto; }
      .vox-surface-header { display: flex; align-items: center; justify-content: space-between; border-bottom: 1px solid #d1d5db; padding-bottom: 12px; }
      .vox-row { display: flex; flex-direction: row; flex-wrap: wrap; gap: 8px; align-items: center; }
      .vox-badge { background: #1e293b; color: #f8fafc; padding: 4px 10px; border-radius: 6px; font-size: 12px; }
      button { background: #0f172a; color: #ffffff; border: 0; border-radius: 6px; padding: 10px 14px; min-height: 44px; cursor: pointer; }
      input { border: 1px solid #475569; border-radius: 6px; padding: 10px 12px; min-height: 44px; color: #111827; background: #ffffff; }
    </style>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/e2e-entry.ts"></script>
  </body>
</html>
"#,
    )
    .expect("write index.html");

    let e2e_entry = r#"
import * as api from "./lib/vox-api";

async function boot() {
  const root = document.getElementById("app")!;
  const tasks = await api.tauriCommands.list_tasks({ filter: "" });
  const events: string[] = [];
  await api.tauriCommands.stream_watch_events({ channel_name: "main" }, (ev) => {
    events.push(ev);
  });

  root.innerHTML = `
    <div class="vox-col">
      <header class="vox-surface-header">
        <h2>Svelte 5 + Tauri 2 Workbench</h2>
        <div class="vox-row">
          <span id="status-badge" class="vox-badge">Ready</span>
          <p id="stream-info">Typed IPC + Channel&lt;T&gt; (${events.join(",")})</p>
        </div>
      </header>
      <div class="vox-row">
        <input id="task-input" placeholder="New workbench task" />
        <button id="create-btn" type="button">Create Task</button>
      </div>
      <section class="vox-card">
        <h2>Active Tasks</h2>
        <ul id="task-list">${tasks.map((t) => `<li>${t}</li>`).join("")}</ul>
      </section>
    </div>
  `;

  const input = document.getElementById("task-input") as HTMLInputElement;
  const btn = document.getElementById("create-btn") as HTMLButtonElement;
  const badge = document.getElementById("status-badge")!;
  const list = document.getElementById("task-list")!;
  btn.addEventListener("click", async () => {
    const title = input.value.trim() || "Untitled";
    await api.tauriCommands.create_task({ title });
    badge.textContent = "Created";
    const li = document.createElement("li");
    li.textContent = title;
    list.appendChild(li);
    input.value = "";
  });
}

void boot();
"#;
    fs::write(root.join("src/e2e-entry.ts"), e2e_entry).expect("write e2e-entry.ts");

    let vite_out = Command::new(&vite_bin)
        .arg("build")
        .current_dir(root)
        .env("NODE_PATH", &node_modules)
        .output()
        .expect("run vite build");
    assert!(
        vite_out.status.success(),
        "vite build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&vite_out.stdout),
        String::from_utf8_lossy(&vite_out.stderr)
    );
    assert!(
        root.join("dist/index.html").is_file(),
        "expected vite dist/index.html"
    );

    // 3. Headless Chromium interactive IPC + deterministic CV inspection (overflow/empty-box/contrast).
    let pw_script = r##"
const http = require("http");
const fs = require("fs");
const path = require("path");
const { chromium } = require("@playwright/test");

(async () => {
  const distDir = process.env.DIST_DIR;
  const server = http.createServer((req, res) => {
    const clean = (req.url || "/").split("?")[0];
    const rel = clean === "/" ? "index.html" : clean.replace(/^\/+/, "");
    const target = path.join(distDir, rel);
    if (!fs.existsSync(target) || fs.statSync(target).isDirectory()) {
      res.writeHead(404);
      res.end("Not found");
      return;
    }
    const ext = path.extname(target);
    const mime = ext === ".html" ? "text/html; charset=utf-8"
      : ext === ".js" ? "application/javascript; charset=utf-8"
      : ext === ".css" ? "text/css; charset=utf-8"
      : "application/octet-stream";
    res.writeHead(200, { "Content-Type": mime });
    fs.createReadStream(target).pipe(res);
  });

  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const addr = server.address();
  const baseUrl = `http://127.0.0.1:${addr.port}/`;

  let browser;
  try {
    try {
      browser = await chromium.launch({ headless: true });
    } catch (_) {
      browser = await chromium.launch({
        headless: true,
        executablePath: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      });
    }
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    const callbacks = new Map();
    await page.addInitScript(() => {
      const cbs = new Map();
      let nextId = 1;
      (window).__TAURI_INTERNALS__ = {
        transformCallback(cb, once) {
          const id = nextId++;
          cbs.set(id, (data) => {
            cb(data);
            if (once) cbs.delete(id);
          });
          return id;
        },
        unregisterCallback(id) { cbs.delete(id); },
        async invoke(cmd, payload) {
          if (cmd === "list_tasks") {
            return ["Audit VUV v2 contrast", "Verify Tauri Channel stream"];
          }
          if (cmd === "watch_events") {
            const rawEv = payload && payload.onEvent;
            const onEv = rawEv && typeof rawEv.toJSON === "function" ? rawEv.toJSON() : rawEv;
            if (typeof onEv === "string" && onEv.startsWith("__CHANNEL__:")) {
              const cid = Number(onEv.split(":")[1]);
              const fn = cbs.get(cid);
              if (fn) fn({ message: "stream:connected", index: 0 });
            }
            return ["stream:connected"];
          }
          if (cmd === "create_task") {
            return payload?.request?.title ?? "";
          }
          throw new Error("Unknown Tauri command: " + cmd);
        },
      };
    });

    await page.goto(baseUrl, { waitUntil: "networkidle" });
    await page.waitForSelector("#task-list li");
    await page.fill("#task-input", "Ship v11.0 workbench");
    await page.click("#create-btn");
    await page.waitForFunction(() => document.getElementById("status-badge")?.textContent === "Created");

    const metrics = await page.evaluate(() => {
      const listText = Array.from(document.querySelectorAll("#task-list li")).map((el) => el.textContent);
      const streamInfo = document.getElementById("stream-info")?.textContent || "";
      const overflowPx = Math.max(0, document.documentElement.scrollWidth - window.innerWidth);
      const zeroBoxes = Array.from(document.querySelectorAll("button, input, header, h2"))
        .filter((el) => {
          const r = el.getBoundingClientRect();
          return r.width <= 0 || r.height <= 0;
        }).length;
      const btn = document.getElementById("create-btn");
      const btnRect = btn.getBoundingClientRect();
      return { listText, streamInfo, overflowPx, zeroBoxes, btnHeight: btnRect.height };
    });

    if (!metrics.listText.includes("Audit VUV v2 contrast") || !metrics.listText.includes("Ship v11.0 workbench")) {
      throw new Error("Missing rendered tasks: " + JSON.stringify(metrics));
    }
    if (!metrics.streamInfo.includes("stream:connected")) {
      throw new Error("Missing Tauri Channel event: " + JSON.stringify(metrics));
    }
    if (metrics.overflowPx > 0 || metrics.zeroBoxes > 0 || metrics.btnHeight < 44) {
      throw new Error("CV layout invariant failed: " + JSON.stringify(metrics));
    }
    console.log("PLAYWRIGHT_CV_OK", JSON.stringify(metrics));
  } finally {
    if (browser) await browser.close();
    server.close();
  }
})();
"##;
    let pw_path = root.join("verify-workbench.cjs");
    fs::write(&pw_path, pw_script).expect("write verify-workbench.cjs");
    let pw_out = Command::new("node")
        .arg(&pw_path)
        .env("NODE_PATH", &node_modules)
        .env("DIST_DIR", root.join("dist"))
        .output()
        .expect("run node Playwright verification");
    assert!(
        pw_out.status.success(),
        "Playwright headless Chromium E2E + CV check failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&pw_out.stdout),
        String::from_utf8_lossy(&pw_out.stderr)
    );
}
