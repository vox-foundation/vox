//! `@ai` dispatch through the wired path: a `server` endpoint calling an `@ai` fn
//! must await the lowered `llm_chat` dispatch (Rust), and the TS clients must reach
//! it only over HTTP — never by running the placeholder body on-device.

use vox_codegen::codegen_rust::RustAppShell;
use vox_codegen::codegen_rust::emit::generate;
use vox_codegen::codegen_ts::vox_client::{VoxClientTarget, emit_vox_client_for_target};
use vox_compiler::hir::{HirModule, lower_module};
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;

const SRC: &str = r#"
@ai(model = "openrouter/auto")
@uses(net)
fn summarize(text: str) to str

fn tidy(text: str) to str {
    return summarize(text)
}

server ask(q: str) to str {
    let s = tidy(q)
    return s
}

query peek(q: str) to str {
    return summarize(q)
}
"#;

fn hir() -> HirModule {
    lower_module(&parse(lex(SRC)).expect("parse"))
}

#[test]
fn rust_server_awaits_ai_dispatch_transitively() {
    let out = generate(&hir(), "ai_dispatch", RustAppShell::AxumLocalServer).expect("generate");
    let all: String = out
        .files
        .iter()
        .filter(|(k, _)| k.ends_with(".rs"))
        .map(|(_, v)| v.as_str())
        .collect();
    // The @ai body is the runtime dispatch, with the pinned route and Clavis-resolved key.
    assert!(all.contains("async fn summarize("), "{all}");
    assert!(
        all.contains("let model = \"openrouter/auto\".to_string();"),
        "{all}"
    );
    assert!(
        all.contains("vox_actor_runtime::llm::LlmConfig::openrouter(model.clone())"),
        "{all}"
    );
    assert!(all.contains("vox_actor_runtime::llm::llm_chat("), "{all}");
    // `to str`: the reply text itself is the result (a JSON string is accepted too).
    assert!(
        all.contains("__reply.to_string()"),
        "typed result parse:\n{all}"
    );
    // Callers await it: the direct helper, and the endpoint through the helper.
    assert!(all.contains("async fn tidy("), "{all}");
    assert!(all.contains("summarize(text).await"), "{all}");
    assert!(all.contains("tidy(q).await"), "{all}");
}

#[test]
fn ts_clients_never_run_ai_bodies_on_device() {
    let h = hir();
    let rn = emit_vox_client_for_target(&h, VoxClientTarget::ReactNative);
    // `server ask` stays an HTTP call; `query peek` cannot run on-device.
    assert!(rn.contains("/api/ask"), "{rn}");
    assert!(
        !rn.contains("function summarize("),
        "@ai placeholder emitted on-device:\n{rn}"
    );
    assert!(
        !rn.contains("function tidy("),
        "caller of @ai emitted on-device:\n{rn}"
    );
    let web = emit_vox_client_for_target(&h, VoxClientTarget::Web);
    assert!(web.contains("/api/ask"), "{web}");
    assert!(
        !web.contains("llm_chat") && !web.contains("OPENROUTER"),
        "{web}"
    );
}
