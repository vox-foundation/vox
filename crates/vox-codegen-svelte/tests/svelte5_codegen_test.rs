use std::fs;
use std::path::PathBuf;
use std::process::Command;

use vox_codegen::codegen_ts::{CodegenOptions, CodegenOutput};
use vox_codegen::frontend_backend::emit_frontend;
use vox_codegen_svelte::{audit_no_svelte4_syntax, emit_svelte5_ambient_dts};
use vox_compiler::hir::lower_module;
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;
use vox_compiler::target::Target;
use vox_compiler::typeck::diagnostics::TypeckSeverity;
use vox_compiler::typeck::typecheck_ast_module;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn compile_svelte(src: &str, opts: CodegenOptions) -> CodegenOutput {
    let ast = parse(lex(src)).expect("parse");
    let hir = lower_module(&ast);
    emit_frontend(Target::SvelteTs, &hir, opts).expect("emit Target::SvelteTs")
}

fn compile_svelte_with_ui(
    src: &str,
    ui_name: &str,
    ui_src: &str,
    opts: CodegenOptions,
) -> CodegenOutput {
    let ast = parse(lex(src)).expect("parse main");
    let mut hir = lower_module(&ast);
    let ui_ast = vox_compiler::parser::descent::parse_with_kind(
        lex(ui_src),
        vox_compiler::module::FileKind::ReactiveModule,
    )
    .expect("parse .vox.ui");
    let mut ui_hir = lower_module(&ui_ast);
    for rm in &mut ui_hir.reactive_modules {
        rm.name = ui_name.to_string();
    }
    hir.reactive_modules.extend(ui_hir.reactive_modules);
    emit_frontend(Target::SvelteTs, &hir, opts).expect("emit Target::SvelteTs")
}

fn find_file<'a>(out: &'a CodegenOutput, suffix: &str) -> &'a str {
    out.files
        .iter()
        .find(|(p, _)| p == suffix || p.ends_with(&format!("/{suffix}")))
        .map(|(_, c)| c.as_str())
        .unwrap_or_else(|| {
            let names: Vec<_> = out.files.iter().map(|(p, _)| p.as_str()).collect();
            panic!("missing file ending with {suffix:?}; emitted files: {names:?}")
        })
}

#[test]
fn svelte_01_02_emits_svelte5_runes_snippets_bindable_and_zero_svelte4_syntax() {
    let src = r#"
extern component ChartWidget(title: str) = "./ChartWidget.svelte"

type Item {
    id: str
    label: str
}

fragment ItemRow(title: str) {
    card() {
        badge() { title }
    }
}

component CounterPanel(initial: int = 1, query_text: str = "") {
    state count: int = initial
    derived doubled = count * 2
    on mount: {
        print("mounted")
    }
    effect: {
        print(doubled)
    }
    on cleanup: {
        print("cleaned up")
    }
    view: column() {
        heading() { "Counter" }
        text() { "Value" }
        input(placeholder="Search", bind=query_text)
        button(on_click=fn() { count = count + 1 }) { "Increment" }
        if count > 0 {
            badge() { "Positive" }
        } else {
            badge() { "Zero" }
        }
        for item in ["a", "b"] key=item {
            ItemRow(title=item)
        }
        ChartWidget(title="Metrics")
        row() {
            spinner()
            progress(value=50, max=100)
            divider()
        }
    }
}
"#;
    let out = compile_svelte(src, CodegenOptions::default());
    let comp = find_file(&out, "CounterPanel.svelte");

    assert!(comp.contains("$props()"), "expected $props(); got:\n{comp}");
    assert!(comp.contains("$state"), "expected $state; got:\n{comp}");
    assert!(
        comp.contains("$derived("),
        "expected $derived; got:\n{comp}"
    );
    assert!(
        comp.contains("import { onMount } from \"svelte\";"),
        "expected onMount import; got:\n{comp}"
    );
    assert!(
        comp.contains("onMount(() => {"),
        "expected onMount; got:\n{comp}"
    );
    assert!(comp.contains("$effect("), "expected $effect; got:\n{comp}");
    assert!(
        comp.contains("<ChartWidget title=\"Metrics\" />"),
        "expected <ChartWidget title=\"Metrics\" /> tag instead of function call; got:\n{comp}"
    );
    assert!(
        comp.contains("$bindable("),
        "expected $bindable for bound prop; got:\n{comp}"
    );
    assert!(
        comp.contains("bind:value={query_text}"),
        "expected bind:value; got:\n{comp}"
    );
    assert!(
        comp.contains("{#snippet ItemRow("),
        "expected {{#snippet}}; got:\n{comp}"
    );
    assert!(
        comp.contains("{@render ItemRow("),
        "expected {{@render}}; got:\n{comp}"
    );
    assert!(
        comp.contains("{#each [\"a\", \"b\"] as item (item)}"),
        "expected keyed {{#each}}; got:\n{comp}"
    );
    assert!(comp.contains("{#if "), "expected {{#if}}; got:\n{comp}");
    assert!(
        comp.contains("onclick={"),
        "expected Svelte 5 onclick attr; got:\n{comp}"
    );
    assert!(
        comp.contains("import ChartWidget from \"./ChartWidget.svelte\";"),
        "expected extern svelte import; got:\n{comp}"
    );
    assert!(
        comp.contains("<style>"),
        "expected scoped <style>; got:\n{comp}"
    );

    for (path, content) in &out.files {
        if path.ends_with(".svelte") || path.ends_with(".svelte.ts") {
            let violations = audit_no_svelte4_syntax(path, content);
            assert!(
                violations.is_empty(),
                "Svelte 4 legacy syntax found in {path}: {violations:#?}\n{content}"
            );
        }
    }
}

#[test]
fn svelte_01_vuv2_forbidden_examples_fail_identically_on_svelte_ts() {
    let dir = repo_root().join("examples/forbidden");
    let mut tested = 0usize;
    for entry in fs::read_dir(&dir).expect("read examples/forbidden") {
        let path = entry.expect("dir entry").path();
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !fname.starts_with("vuv2_") || !fname.ends_with(".vox") {
            continue;
        }
        let src = fs::read_to_string(&path).expect("read forbidden example");
        let expected_code = src
            .lines()
            .find_map(|l| {
                l.trim()
                    .strip_prefix("// expect-error:")
                    .map(|r| r.trim().to_string())
            })
            .unwrap_or_else(|| panic!("missing // expect-error: in {}", path.display()));

        let ast = match parse(lex(&src)) {
            Ok(a) => a,
            Err(errs) => {
                panic!("parse failed unexpectedly for {}: {errs:?}", path.display());
            }
        };
        let typeck_errs: Vec<String> = typecheck_ast_module(&src, &ast)
            .into_iter()
            .filter(|d| d.severity == TypeckSeverity::Error)
            .map(|d| format!("{} {}", d.code.unwrap_or_default(), d.message))
            .collect();
        let hir = lower_module(&ast);
        let emit_res = emit_frontend(Target::SvelteTs, &hir, CodegenOptions::default());

        let combined = match emit_res {
            Err(e) => format!("{e} {}", typeck_errs.join(" ")),
            Ok(_) => typeck_errs.join(" "),
        };
        assert!(
            combined.contains(&expected_code),
            "forbidden fixture {} expected code {expected_code:?} on Target::SvelteTs, got: {combined:?}",
            path.display()
        );
        tested += 1;
    }
    assert!(
        tested >= 25,
        "expected >= 25 vuv2_*.vox fixtures, ran {tested}"
    );
}

#[test]
fn svelte_03_reactive_modules_and_state_machines_emit_svelte_ts_classes() {
    let ui_src = r#"
state count: int = 0
derived is_ready = count > 0
"#;
    let src = r#"
state_machine AuthFlow {
    state SignedOut
    state SignedIn(user: str)
    on SignIn(user) from SignedOut -> SignedIn
    on SignOut from any -> SignedOut
}
"#;
    let out = compile_svelte_with_ui(src, "session_store", ui_src, CodegenOptions::default());
    let store_ts = find_file(&out, "SessionStore.svelte.ts");
    assert!(
        store_ts.contains("export class SessionStoreStore"),
        "got:\n{store_ts}"
    );
    assert!(store_ts.contains("count = $state"), "got:\n{store_ts}");
    assert!(
        store_ts.contains("is_ready = $derived("),
        "got:\n{store_ts}"
    );

    let sm_ts = find_file(&out, "state-machines.svelte.ts");
    assert!(
        sm_ts.contains("export class AuthFlowMachine"),
        "got:\n{sm_ts}"
    );
    assert!(
        sm_ts.contains("current = $state<AuthFlowState>"),
        "got:\n{sm_ts}"
    );
    assert!(
        sm_ts.contains("send(event: AuthFlowEvent): void"),
        "got:\n{sm_ts}"
    );

    assert!(audit_no_svelte4_syntax("SessionStore.svelte.ts", store_ts).is_empty());
    assert!(audit_no_svelte4_syntax("state-machines.svelte.ts", sm_ts).is_empty());
}

#[test]
fn svelte_04_sveltekit_static_scaffold_emits_spa_ssr_false_and_typed_route_loaders() {
    let src = r#"
query list_items(q: str, page: int) to list[str] {
    return []
}

component Spinner() {
    view: text() { "Loading..." }
}

component ErrView() {
    view: text() { "Error" }
}

component Items(data: list[str]) {
    view: column() {
        for item in data key=item {
            text() { item }
        }
    }
}

routes {
    "/items" to Items with (loader: list_items, search: { q: str = "", page: int = 1 }, pending: Spinner, error: ErrView)
}
"#;
    let out = compile_svelte(
        src,
        CodegenOptions {
            app_name: Some("Vox Workbench".into()),
            ..CodegenOptions::default()
        },
    );

    let pkg = find_file(&out, "package.json");
    assert!(pkg.contains("@sveltejs/adapter-static"));
    assert!(pkg.contains("bits-ui"));
    assert!(pkg.contains("paneforge"));
    assert!(pkg.contains("lucide-svelte"));
    assert!(pkg.contains("@tauri-apps/api"));

    let svelte_cfg = find_file(&out, "svelte.config.js");
    assert!(svelte_cfg.contains("fallback: \"index.html\""));

    let layout_ts = find_file(&out, "src/routes/+layout.ts");
    assert!(layout_ts.contains("export const ssr = false;"));

    let manifest = find_file(&out, "routes.manifest.ts");
    assert!(manifest.contains("validateSearch:"));
    assert!(
        !manifest.contains("from \"react\""),
        "Svelte manifest must not import React"
    );

    let page_ts = find_file(&out, "src/routes/items/+page.ts");
    assert!(page_ts.contains("validateSearch"));
    let page_svelte = find_file(&out, "src/routes/items/+page.svelte");
    assert!(page_svelte.contains("<Items data={data.data} />"));
}

#[test]
fn svelte_05_real_tsc_noemit_and_vite_build_over_emitted_svelte5_artifacts() {
    let ui_src = r#"
state filter: str = "all"
derived upper_filter = filter
"#;
    let src = r#"
query list_tasks() to list[str] {
    return []
}

mutation(invalidates: [list_tasks]) add_task(title: str) to Result[str] {
    return Ok(title)
}

state_machine TaskPanelState {
    state Idle
    state Busy
    on Start from Idle -> Busy
    on Done from Busy -> Idle
}

component TaskPanel(initial_count: int = 0) {
    state count: int = initial_count
    derived label = count > 0
    view: column() {
        button(on_click=fn() { count = count + 1 }) { "Add" }
    }
}
"#;
    let out = compile_svelte_with_ui(src, "tasks_store", ui_src, CodegenOptions::default());
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();

    fs::create_dir_all(root.join("src/lib")).expect("mkdir src/lib");
    for (rel, content) in &out.files {
        let dest = root.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).expect("mkdir parent");
        }
        fs::write(&dest, content).expect("write generated file");
    }

    // Write Svelte 5 ambient declarations + strict tsconfig for real `tsc --noEmit` check
    // Note: Svelte `.svelte.ts` runtime rune modules require stripping `.svelte` module suffix when resolved by standard tsc without svelte-kit, so emit `.d.ts` + import stubs via paths or direct check copies.
    fs::write(
        root.join("src/svelte5-ambient.d.ts"),
        emit_svelte5_ambient_dts(),
    )
    .expect("write ambient d.ts");

    // Extract `<script lang="ts">` from emitted `.svelte` files to verify their TS compiles strictly cleanly too!
    let panel = find_file(&out, "TaskPanel.svelte");
    let script_start =
        panel.find("<script lang=\"ts\">\n").expect("script open") + "<script lang=\"ts\">\n".len();
    let script_end = panel.find("\n</script>").expect("script close");
    let panel_ts = &panel[script_start..script_end];
    fs::write(root.join("src/lib/TaskPanel.script.ts"), panel_ts).expect("write script harness");

    // Materialize TS check aliases for `.svelte.ts` stores so standalone tsc validates every emitted line
    let store_code = find_file(&out, "TasksStore.svelte.ts");
    let sm_code = find_file(&out, "state-machines.svelte.ts");
    fs::write(root.join("src/lib/tasks-store.ts"), store_code).expect("write store ts");
    fs::write(root.join("src/lib/state-machines.ts"), sm_code).expect("write sm ts");

    let node_modules = repo_root().join("crates/vox-gui/ui/node_modules");
    let zod_stub = "declare module \"zod\" {\n  export const z: any;\n}\n";
    fs::write(root.join("src/deps.d.ts"), zod_stub).expect("write deps.d.ts");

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
    "src/deps.d.ts",
    "src/lib/vox-client.ts",
    "src/lib/tasks-store.ts",
    "src/lib/state-machines.ts",
    "src/lib/TaskPanel.script.ts"
  ]
}
"#;
    fs::write(root.join("tsconfig.check.json"), tsconfig).expect("write tsconfig.check.json");

    let tsc_bin = node_modules.join(".bin/tsc");
    let vite_bin = node_modules.join(".bin/vite");
    if (!tsc_bin.exists() || !vite_bin.exists())
        && std::env::var_os("VOX_REQUIRE_NODE_TESTS").is_none()
    {
        eprintln!(
            "skipping SVELTE-05 real tsc/vite verification: {} not installed",
            node_modules.display()
        );
        return;
    }
    assert!(
        tsc_bin.exists(),
        "expected workspace tsc at {} for SVELTE-05 real verification",
        tsc_bin.display()
    );
    let tsc_out = Command::new(&tsc_bin)
        .arg("--project")
        .arg(root.join("tsconfig.check.json"))
        .output()
        .expect("run tsc");
    assert!(
        tsc_out.status.success(),
        "real tsc --noEmit failed over emitted Svelte 5 TS artifacts:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&tsc_out.stdout),
        String::from_utf8_lossy(&tsc_out.stderr)
    );

    // Run real Vite build over an entry bundling the emitted TS modules (using workspace Vite)
    let vite_bin = node_modules.join(".bin/vite");
    assert!(
        vite_bin.exists(),
        "expected workspace vite at {}",
        vite_bin.display()
    );
    fs::write(
        root.join("index.html"),
        "<!doctype html><html><body><script type=\"module\" src=\"/src/main.ts\"></script></body></html>\n",
    )
    .expect("write vite index.html");
    fs::write(
        root.join("src/main.ts"),
        "(globalThis as any).$state = (v: unknown) => v;\n(globalThis as any).$derived = (v: unknown) => v;\nimport { tasksStoreStore } from './lib/tasks-store';\nimport { TaskPanelStateMachine } from './lib/state-machines';\nexport { tasksStoreStore, TaskPanelStateMachine };\n",
    )
    .expect("write vite main.ts");
    // Minimal .svelte-kit/tsconfig.json so Vite's tsconfig resolver works without `svelte-kit sync`
    fs::create_dir_all(root.join(".svelte-kit")).expect("mkdir .svelte-kit");
    fs::write(root.join(".svelte-kit/tsconfig.json"), "{}\n").expect("write .svelte-kit/tsconfig");
    fs::write(
        root.join("vite.check.config.mjs"),
        "export default { build: { outDir: 'dist', emptyOutDir: true } };\n",
    )
    .expect("write vite config");

    let vite_out = Command::new(&vite_bin)
        .current_dir(root)
        .args(["build", "--config", "vite.check.config.mjs"])
        .output()
        .expect("run vite build");
    assert!(
        vite_out.status.success(),
        "real vite build failed over emitted artifacts:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&vite_out.stdout),
        String::from_utf8_lossy(&vite_out.stderr)
    );
    assert!(
        root.join("dist/index.html").exists(),
        "vite build must produce dist/index.html"
    );
}

#[test]
fn svelte_review_fixes_store_this_qualification_on_stream_dynamic_class_vuv2_tags_and_routes() {
    let ui_src = r#"
state count: int = 0
state label: str = "count"
derived doubled = count * 2
derived total = doubled + count
on mount: {
    count = 1
}
effect: {
    let snap = total + count
    print(snap)
}
on cleanup: {
    count = 0
}
on stream(live_ticks) as tick_batch: {
    count = count + 1
}
"#;
    let src = r#"
@live
query live_ticks() to Stream[str] {
    return ["tick"]
}

query load_user(id: str) to list[str] {
    return [id]
}

component ChildBadge(caption: str) {
    view: badge() { caption }
}

component StudioSurface(data: list[str]) {
    state active: bool = true
    state ticks_seen: int = 0
    state search_q: str = ""
    on mount: {
        print("mount-once")
    }
    effect: {
        print(active)
    }
    effect: {
        print(ticks_seen)
    }
    on cleanup: {
        print("teardown")
    }
    on stream(live_ticks) as batch: {
        ticks_seen = ticks_seen + 1
    }
    view: app_shell() {
        dock_shell() {
            bento_grid() {
                bento_card(class=if active { "tone-on" } else { "tone-off" }) {
                    stat_kpi() {
                        icon() { "*" }
                        ChildBadge(caption="Live")
                    }
                    sparkline()
                    area_chart()
                    rotary_knob(bind=ticks_seen)
                    terminal_well() { "ok" }
                    tabs() {
                        tab(on_click=fn() { active = not active }) { "Toggle" }
                    }
                    input(placeholder="Quote \"test\"", bind=search_q)
                }
            }
        }
    }
}

component DropdownPreview() {
    view: dropdown_menu() {
        text() { "Item" }
    }
}

component AdminShell() {
    view: column() {
        heading() { "Admin" }
    }
}

routes {
    "/admin" to AdminShell {
        "/users/:id?" to StudioSurface with (loader: load_user, pending: AdminShell, error: AdminShell)
    }
}
"#;
    let out = compile_svelte_with_ui(src, "metrics_store", ui_src, CodegenOptions::default());

    // 1. Store `this.` qualification across State + Derived, multi-stmt connect(), and OnStream
    let store_ts = find_file(&out, "MetricsStore.svelte.ts");
    assert!(
        store_ts.contains("label = $state<string>(\"count\");"),
        "string literal matching member name must stay untouched:\n{store_ts}"
    );
    assert!(
        store_ts.contains("doubled = $derived(this.count * 2);"),
        "compound $derived must qualify State with `this.`:\n{store_ts}"
    );
    assert!(
        store_ts.contains("total = $derived(this.doubled + this.count);"),
        "compound $derived must qualify both Derived and State with `this.`:\n{store_ts}"
    );
    assert!(
        store_ts.contains("this.total + this.count"),
        "connect() effect statements must qualify Derived + State reads:\n{store_ts}"
    );
    assert!(
        store_ts.contains("subscribe_live_ticks((tick_batch) =>"),
        "store OnStream must wire subscribe_live_ticks:\n{store_ts}"
    );
    assert!(
        !store_ts.contains("= undefined"),
        "store OnStream must never emit `= undefined` stub:\n{store_ts}"
    );

    // 2. Component OnStream, separate onMount / per-Effect `$effect`, Call component tags, dynamic class, VUV v2 tags
    let studio = find_file(&out, "StudioSurface.svelte");
    assert!(
        studio.contains("import { onMount } from \"svelte\";"),
        "expected onMount import:\n{studio}"
    );
    assert!(
        studio.contains("onMount(() => {"),
        "expected dedicated onMount block:\n{studio}"
    );
    let effect_count = studio.matches("$effect(() => {").count();
    assert_eq!(
        effect_count, 3,
        "expected 2 separate Effect `$effect` blocks + 1 OnStream `$effect` block (got {effect_count}):\n{studio}"
    );
    assert!(
        studio.contains("subscribe_live_ticks((batch) =>"),
        "component OnStream must wire subscribe_live_ticks:\n{studio}"
    );
    assert!(
        !studio.contains("const batch = undefined"),
        "component OnStream must never emit undefined stub:\n{studio}"
    );
    assert!(
        studio.contains("<ChildBadge caption=\"Live\" />"),
        "child component call must emit `<ChildBadge ... />` instead of `{{ChildBadge(...)}}`:\n{studio}"
    );
    assert!(
        studio.contains("class={`vox-bento-card ${(active ? \"tone-on\" : \"tone-off\")}`}"),
        "dynamic class must emit template literal expression without nested unescaped quotes:\n{studio}"
    );
    assert!(
        studio.contains("placeholder=\"Quote &quot;test&quot;\""),
        "static string attributes must escape embedded quotes:\n{studio}"
    );
    for expected_cls in [
        "vox-app-shell",
        "vox-dock-shell",
        "vox-bento-grid",
        "vox-bento-card",
        "vox-stat-kpi",
        "vox-icon",
        "vox-sparkline",
        "vox-area-chart",
        "vox-rotary-knob",
        "vox-terminal-well",
        "vox-tab",
    ] {
        assert!(
            studio.contains(expected_cls),
            "missing VUV v2 primitive class {expected_cls} in StudioSurface.svelte:\n{studio}"
        );
    }
    let dd = find_file(&out, "DropdownPreview.svelte");
    assert!(
        dd.contains("vox-dropdown-menu"),
        "missing vox-dropdown-menu in DropdownPreview.svelte:\n{dd}"
    );

    // 3. Nested SvelteKit route paths, optional `[[id]]` dir, and `unknown` instead of `any`
    let manifest = find_file(&out, "routes.manifest.ts");
    assert!(
        manifest.contains("path: \"/admin/users/:id?\""),
        "nested child route must join parent prefix `/admin`:\n{manifest}"
    );
    let nested_page_ts = find_file(&out, "src/routes/admin/users/[[id]]/+page.ts");
    assert!(
        nested_page_ts.contains("\"/admin/users/:id?\""),
        "nested +page.ts must look up full joined path:\n{nested_page_ts}"
    );
    let nested_page_svelte = find_file(&out, "src/routes/admin/users/[[id]]/+page.svelte");
    assert!(
        nested_page_svelte.contains("data: { data: unknown }"),
        "+page.svelte must type data as `unknown`, not `any`:\n{nested_page_svelte}"
    );
    assert!(
        !nested_page_svelte.contains(": any"),
        "+page.svelte must contain zero `any`:\n{nested_page_svelte}"
    );
}

#[test]
fn golden_svelte_tauri_workbench_client_and_commands_match_codegen_byte_for_byte() {
    let wb_dir = repo_root().join("examples/golden/svelte_tauri_workbench");
    let wb_vox = fs::read_to_string(wb_dir.join("workbench.vox")).expect("read workbench.vox");
    let out = compile_svelte(&wb_vox, CodegenOptions::default());

    let emitted_cmds = find_file(&out, "commands.ts");
    let golden_cmds =
        fs::read_to_string(wb_dir.join("src/lib/commands.ts")).expect("read golden commands.ts");
    assert_eq!(
        emitted_cmds, golden_cmds,
        "golden examples/golden/svelte_tauri_workbench/src/lib/commands.ts drifted from emitter"
    );

    let emitted_client = find_file(&out, "vox-client.ts");
    let golden_client = fs::read_to_string(wb_dir.join("src/lib/vox-client.ts"))
        .expect("read golden vox-client.ts");
    assert_eq!(
        emitted_client, golden_client,
        "golden examples/golden/svelte_tauri_workbench/src/lib/vox-client.ts drifted from emitter"
    );
}
