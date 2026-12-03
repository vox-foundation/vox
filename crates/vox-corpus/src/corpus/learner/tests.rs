use std::path::PathBuf;

use serde_json::json;

use super::admission::{AdmissionConfig, admit_and_seal};
use super::episode_builder::build_episodes;
use super::importer::{import_antigravity_jsonl, import_claude_code_jsonl};
use super::policy::{LearnerLabelingPolicy, derive_candidates, is_holdout_session};
use super::{RawTraceEvent, run_learner_pipeline};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("repo root")
        .to_path_buf()
}

fn ev(
    id: i64,
    session_id: &str,
    turn_id: &str,
    seq: i64,
    event_type: &str,
    payload: serde_json::Value,
) -> RawTraceEvent {
    RawTraceEvent {
        id,
        session_id: session_id.to_string(),
        event_type: event_type.to_string(),
        turn_id: Some(turn_id.to_string()),
        trace_id: Some(format!("trace:{session_id}")),
        seq: Some(seq),
        schema_version: Some("vox.trace_event.v1".to_string()),
        redaction_version: Some(vox_redact::REDACTION_VERSION.to_string()),
        consent_tier: Some("S2_local_training_opt_in".to_string()),
        actor: Some("harness".to_string()),
        parent_event_id: None,
        created_at_ms: 1_700_000_000_000 + seq * 10,
        payload,
    }
}

#[test]
fn episode_builder_is_deterministic_across_ordering_and_joins_labels() {
    let e1 = ev(
        10,
        "sess-det-1",
        "t1",
        0,
        "user_msg",
        json!({"content": "Check the A2A inbox for unread messages."}),
    );
    let e2 = ev(
        11,
        "sess-det-1",
        "t1",
        1,
        "llm_request",
        json!({"system_prompt": "You are the Vox coordinator."}),
    );
    let e3 = ev(
        12,
        "sess-det-1",
        "t1",
        2,
        "llm_response",
        json!({
            "content": "Calling inbox check.",
            "provenance": {
                "model_id": "claude-external",
                "provider": "anthropic",
                "system_prompt_digest": "sp1",
                "tool_catalog_digest": "tc1",
                "harness_git_sha": "abc1234"
            }
        }),
    );
    let e4 = ev(
        13,
        "sess-det-1",
        "t1",
        3,
        "tool_call",
        json!({"tool_call_id": "call_1", "name": "vox_a2a_inbox", "arguments": {}}),
    );
    let e5 = ev(
        14,
        "sess-det-1",
        "t1",
        4,
        "tool_result",
        json!({"tool_call_id": "call_1", "name": "vox_a2a_inbox", "succeeded": true, "content": "[]"}),
    );
    let mut e6 = ev(
        15,
        "sess-det-1",
        "",
        9,
        "label",
        json!({
            "target_event_id": 14,
            "signal": "thumbs",
            "value": "up",
            "source": "user_thumbs",
            "confidence": 1.0
        }),
    );
    e6.turn_id = None;

    let r1 = build_episodes(&[
        e1.clone(),
        e2.clone(),
        e3.clone(),
        e4.clone(),
        e5.clone(),
        e6.clone(),
    ]);
    let r2 = build_episodes(&[e6, e5, e4, e3, e2, e1]);
    assert_eq!(r1.episodes_digest, r2.episodes_digest);
    assert_eq!(r1.episodes.len(), 1);
    let turn = &r1.episodes[0].turns[0];
    assert_eq!(turn.tool_calls.len(), 1);
    assert_eq!(turn.tool_results.len(), 1);
    assert_eq!(turn.labels.len(), 1);
    assert_eq!(turn.labels[0].signal, "thumbs");
}

#[test]
fn changing_policy_regenerates_sft_dpo_and_eval_without_recollection() {
    let raw_events = vec![
        ev(
            1,
            "sess-pol-1",
            "t1",
            0,
            "user_msg",
            json!({"content": "Inspect inbox."}),
        ),
        ev(
            2,
            "sess-pol-1",
            "t1",
            1,
            "tool_call",
            json!({"name": "vox_a2a_inbox", "arguments": {}}),
        ),
        ev(
            3,
            "sess-pol-1",
            "t1",
            2,
            "label",
            json!({"target_event_id": 2, "signal": "verification_failed", "value": "negative", "source": "verification_gate", "confidence": 1.0}),
        ),
        ev(
            4,
            "sess-pol-1",
            "t2",
            0,
            "user_msg",
            json!({"content": "Try A2A history instead."}),
        ),
        ev(
            5,
            "sess-pol-1",
            "t2",
            1,
            "tool_call",
            json!({"name": "vox_a2a_history", "arguments": {}}),
        ),
        ev(
            6,
            "sess-pol-1",
            "t2",
            2,
            "label",
            json!({"target_event_id": 5, "signal": "reask_resolution", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
        ),
    ];

    let ep_build = build_episodes(&raw_events);
    let p_default = LearnerLabelingPolicy::default();
    let d1 = derive_candidates(&ep_build.episodes, &p_default);
    assert_eq!(d1.sft_candidates.len(), 1);
    assert_eq!(d1.dpo_candidates.len(), 1);

    let mut p_strict = p_default.clone();
    p_strict.policy_version = "2026-12-03.strict".to_string();
    p_strict.sft_rules.min_positive_score = 0.9;
    p_strict.dpo_rules.emit_on_reask_recovery = false;
    let d2 = derive_candidates(&ep_build.episodes, &p_strict);
    assert_eq!(d2.policy_version, "2026-12-03.strict");
    assert_eq!(d2.sft_candidates.len(), 0);
    assert_eq!(d2.dpo_candidates.len(), 0);
}

#[test]
fn admission_enforces_all_security_firewall_catalog_oracle_holdout_and_diversity_gates() {
    let root = repo_root();
    let mut policy = LearnerLabelingPolicy::default();
    policy.admission.min_diversity = 0.4;

    // 1. Fail-closed check when firewalls are missing.
    let bad_cfg = AdmissionConfig {
        repo_root: PathBuf::from("/nonexistent/vox/path"),
        ..Default::default()
    };
    assert!(admit_and_seal(&[], &[], &[], &policy, &bad_cfg).is_err());

    // Find a deterministic holdout session id and non-holdout session id.
    let holdout_sid = (0..500)
        .map(|i| format!("sess-check-{i}"))
        .find(|s| is_holdout_session(s, &policy))
        .expect("holdout session id within 500 candidates");
    let train_sid = (0..500)
        .map(|i| format!("sess-check-{i}"))
        .find(|s| !is_holdout_session(s, &policy))
        .expect("train session id");

    // Read a real snippet from skill_dispatch heldout + salvage-cases so firewall triggers genuinely.
    let heldout_raw =
        std::fs::read_to_string(root.join("mens/data/harness_suites/skill_dispatch.v1.jsonl"))
            .expect("read heldout skill_dispatch");
    let first_heldout: serde_json::Value =
        serde_json::from_str(heldout_raw.lines().next().unwrap()).unwrap();
    let heldout_prompt = first_heldout["user_request"].as_str().unwrap().to_string();

    let salvage_raw =
        std::fs::read_to_string(root.join("mens/data/agent_episodes/salvage-cases.v1.jsonl"))
            .expect("read salvage-cases");
    let first_salvage: serde_json::Value =
        serde_json::from_str(salvage_raw.lines().next().unwrap()).unwrap();
    let salvage_snippet = first_salvage["raw"].as_str().unwrap().to_string();

    let mut events = Vec::new();
    let mut next_id = 1i64;
    let mut push = |sid: &str, tid: &str, seq: i64, et: &str, payload: serde_json::Value| {
        events.push(ev(next_id, sid, tid, seq, et, payload));
        next_id += 1;
    };

    // A) Clean valid positive turn -> ADMITTED
    push(
        &train_sid,
        "t_clean",
        0,
        "user_msg",
        json!({"content": "Read unread agent messages cleanly."}),
    );
    push(
        &train_sid,
        "t_clean",
        1,
        "tool_call",
        json!({"name": "vox_a2a_inbox", "arguments": {}}),
    );
    push(
        &train_sid,
        "t_clean",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // B) Duplicate of A -> DROPPED_DUPLICATE
    push(
        &format!("{train_sid}-dup"),
        "t_clean",
        0,
        "user_msg",
        json!({"content": "Read unread agent messages cleanly."}),
    );
    push(
        &format!("{train_sid}-dup"),
        "t_clean",
        1,
        "tool_call",
        json!({"name": "vox_a2a_inbox", "arguments": {}}),
    );
    push(
        &format!("{train_sid}-dup"),
        "t_clean",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // C) Eval-gate session -> DROPPED_EVAL_GATE_SESSION
    push(
        "eval_gate_sess_99",
        "t_eg",
        0,
        "user_msg",
        json!({"content": "Check agent tasks."}),
    );
    push(
        "eval_gate_sess_99",
        "t_eg",
        1,
        "tool_call",
        json!({"name": "vox_a2a_tasks", "arguments": {}}),
    );
    push(
        "eval_gate_sess_99",
        "t_eg",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // D) GUI polling tools (all 3) -> DROPPED_POLLING_TOOL
    for (idx, tool) in [
        "vox_pending_approvals",
        "vox_feedback_list",
        "vox_mesh_nodes",
    ]
    .iter()
    .enumerate()
    {
        let tid = format!("t_poll_{idx}");
        push(
            &train_sid,
            &tid,
            0,
            "user_msg",
            json!({"content": format!("Poll {tool}")}),
        );
        push(
            &train_sid,
            &tid,
            1,
            "tool_call",
            json!({"name": tool, "arguments": {}}),
        );
        push(
            &train_sid,
            &tid,
            2,
            "label",
            json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
        );
    }

    // E) Tool outside catalog -> DROPPED_INVALID_TOOL_CATALOG
    push(
        &train_sid,
        "t_bad_tool",
        0,
        "user_msg",
        json!({"content": "Run imaginary tool."}),
    );
    push(
        &train_sid,
        "t_bad_tool",
        1,
        "tool_call",
        json!({"name": "vox_imaginary_unregistered_tool", "arguments": {}}),
    );
    push(
        &train_sid,
        "t_bad_tool",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // F) Secret + vendor model -> DROPPED_SECRET_OR_VENDOR
    push(
        &train_sid,
        "t_sec",
        0,
        "user_msg",
        json!({"content": "Use token ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 and claude-3-opus."}),
    );
    push(
        &train_sid,
        "t_sec",
        1,
        "tool_call",
        json!({"name": "vox_a2a_ack", "arguments": {}}),
    );
    push(
        &train_sid,
        "t_sec",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // G) Held-out overlap -> DROPPED_HELDOUT_FIREWALL
    push(
        &train_sid,
        "t_ho",
        0,
        "user_msg",
        json!({"content": heldout_prompt}),
    );
    push(
        &train_sid,
        "t_ho",
        1,
        "tool_call",
        json!({"name": "vox_a2a_history", "arguments": {}}),
    );
    push(
        &train_sid,
        "t_ho",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // H) Salvage overlap -> DROPPED_SALVAGE_FIREWALL
    push(
        &train_sid,
        "t_salv",
        0,
        "user_msg",
        json!({"content": salvage_snippet}),
    );
    push(
        &train_sid,
        "t_salv",
        1,
        "tool_call",
        json!({"name": "vox_a2a_broadcast", "arguments": {}}),
    );
    push(
        &train_sid,
        "t_salv",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // I) MENS-produced positive WITHOUT external oracle -> DROPPED_MENS_WITHOUT_ORACLE
    push(
        &train_sid,
        "t_mens_no_oracle",
        0,
        "user_msg",
        json!({"content": "Continue agent run."}),
    );
    push(
        &train_sid,
        "t_mens_no_oracle",
        1,
        "llm_response",
        json!({
            "content": "Continuing",
            "provenance": {"model_id": "vox-foundation/vox-mens-harness-qwen35-4b", "provider": "vox_local"}
        }),
    );
    push(
        &train_sid,
        "t_mens_no_oracle",
        2,
        "tool_call",
        json!({"name": "vox_agent_continue", "arguments": {}}),
    );
    push(
        &train_sid,
        "t_mens_no_oracle",
        3,
        "label",
        json!({"signal": "reask_resolution", "value": "positive", "source": "reask_detector", "confidence": 0.9}),
    );

    // J) MENS-produced positive WITH external oracle -> ADMITTED
    push(
        &train_sid,
        "t_mens_oracle",
        0,
        "user_msg",
        json!({"content": "Assess task health with verified cargo test gate."}),
    );
    push(
        &train_sid,
        "t_mens_oracle",
        1,
        "llm_response",
        json!({
            "content": "Assessing",
            "provenance": {"model_id": "vox-foundation/vox-mens-harness-qwen35-4b", "provider": "vox_local"}
        }),
    );
    push(
        &train_sid,
        "t_mens_oracle",
        2,
        "tool_call",
        json!({"name": "vox_agent_assess", "arguments": {}}),
    );
    push(
        &train_sid,
        "t_mens_oracle",
        3,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // K) Whole-session holdout -> goes to eval_records only, NOT training snapshot
    push(
        &holdout_sid,
        "t_eval_only",
        0,
        "user_msg",
        json!({"content": "Fetch agent event log for session audit."}),
    );
    push(
        &holdout_sid,
        "t_eval_only",
        1,
        "tool_call",
        json!({"name": "vox_agent_events", "arguments": {}}),
    );
    push(
        &holdout_sid,
        "t_eval_only",
        2,
        "label",
        json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
    );

    // L) Low-diversity flood (6 distinct prompts sharing identical response skeleton) -> pruned by diversity gate
    for i in 0..6 {
        let tid = format!("t_flood_{i}");
        push(
            &train_sid,
            &tid,
            0,
            "user_msg",
            json!({"content": format!("Check inbox iteration number {i} for workspace health")}),
        );
        push(
            &train_sid,
            &tid,
            1,
            "tool_call",
            json!({"name": "vox_a2a_inbox", "arguments": {}}),
        );
        push(
            &train_sid,
            &tid,
            2,
            "label",
            json!({"signal": "verification_passed", "value": "positive", "source": "verification_gate", "confidence": 1.0}),
        );
    }

    let out = run_learner_pipeline(
        &events,
        &policy,
        &AdmissionConfig {
            repo_root: root,
            snapshot_id: "test_snap_v98".to_string(),
            ..Default::default()
        },
    )
    .expect("run learner pipeline");

    let rep = &out.sealed.report;
    assert_eq!(rep.dropped_eval_gate_session, 1);
    assert_eq!(rep.dropped_polling_tool, 3);
    assert_eq!(rep.dropped_invalid_tool_catalog, 1);
    assert_eq!(rep.dropped_secret_or_vendor, 1);
    assert_eq!(rep.dropped_heldout_firewall, 1);
    assert_eq!(rep.dropped_salvage_firewall, 1);
    assert_eq!(rep.dropped_mens_without_oracle, 1);
    assert_eq!(rep.dropped_duplicate, 1);
    assert!(
        rep.dropped_low_diversity >= 5,
        "expected diversity pruning >= 5, got {}",
        rep.dropped_low_diversity
    );

    assert_eq!(out.sealed.eval_records.len(), 1);
    assert!(out.sealed.eval_records[0].prompt.contains("session audit"));
    assert!(
        out.sealed
            .records
            .iter()
            .all(|r| r.provenance.origin == "live_session"
                && !r.source_event_ids.is_empty()
                && r.policy_version.as_deref() == Some("2026-12-03.v1")
                && r.verify_integrity()
                && !r.prompt.contains("session audit"))
    );
    assert!(
        out.sealed
            .records
            .iter()
            .any(|r| r.response.contains("vox_agent_assess")),
        "MENS turn with external oracle must be admitted"
    );
}

#[test]
fn third_party_importers_exclude_vendor_completions_and_tag_origin() {
    let dir = tempfile::tempdir().expect("tempdir");

    let cc_path = dir.path().join("claude_sample.jsonl");
    let cc_canary_text = "VENDOR_CLAUDE_COMPLETION_MUST_NEVER_APPEAR";
    let cc_canary_think = "VENDOR_CLAUDE_THINKING_MUST_NEVER_APPEAR";
    std::fs::write(
        &cc_path,
        format!(
            "{}\n{}\n{}\n",
            json!({"type":"user","sessionId":"cc-1","timestamp":"2026-12-01T10:00:00Z","message":{"role":"user","content":"Check inbox via tool"}}),
            json!({"type":"assistant","sessionId":"cc-1","timestamp":"2026-12-01T10:00:01Z","message":{"role":"assistant","content":[{"type":"thinking","thinking":cc_canary_think},{"type":"text","text":cc_canary_text},{"type":"tool_use","id":"tu_1","name":"vox_a2a_inbox","input":{}}]}}),
            json!({"type":"user","sessionId":"cc-1","timestamp":"2026-12-01T10:00:02Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tu_1","is_error":false,"content":"test result: ok. 1 passed"}]}})
        ),
    )
    .unwrap();

    let cc_events = import_claude_code_jsonl(&cc_path).expect("import claude code");
    let cc_dump = serde_json::to_string(&cc_events).unwrap();
    assert!(!cc_dump.contains(cc_canary_text));
    assert!(!cc_dump.contains(cc_canary_think));
    assert!(cc_events.iter().any(|e| e.event_type == "user_msg"));
    assert!(cc_events.iter().any(|e| e.event_type == "tool_call"));
    assert!(cc_events.iter().any(|e| e.event_type == "tool_result"));
    assert!(
        cc_events
            .iter()
            .any(|e| e.event_type == "label" && e.payload["signal"] == "oracle_outcome")
    );
    assert!(
        cc_events
            .iter()
            .all(|e| e.payload["origin"] == "claude_code_transcript")
    );

    let ag_dir = dir.path().join("ag-session-42/.system_generated/logs");
    std::fs::create_dir_all(&ag_dir).unwrap();
    let ag_path = ag_dir.join("transcript.jsonl");
    let ag_canary_text = "VENDOR_AG_CONTENT_MUST_NEVER_APPEAR";
    let ag_canary_think = "VENDOR_AG_THINKING_MUST_NEVER_APPEAR";
    std::fs::write(
        &ag_path,
        format!(
            "{}\n{}\n{}\n",
            json!({"type":"USER_INPUT","created_at":"2026-12-01T11:00:00Z","content":"List A2A history"}),
            json!({"type":"PLANNER_RESPONSE","created_at":"2026-12-01T11:00:01Z","content":ag_canary_text,"thinking":ag_canary_think,"tool_calls":[{"name":"vox_a2a_history","args":{}}]}),
            json!({"type":"GENERIC","created_at":"2026-12-01T11:00:02Z","status":"DONE","content":"Command exited with code 0."})
        ),
    )
    .unwrap();

    let ag_events = import_antigravity_jsonl(&ag_path).expect("import antigravity");
    let ag_dump = serde_json::to_string(&ag_events).unwrap();
    assert!(!ag_dump.contains(ag_canary_text));
    assert!(!ag_dump.contains(ag_canary_think));
    assert!(ag_events.iter().any(|e| e.event_type == "user_msg"));
    assert!(ag_events.iter().any(|e| e.event_type == "tool_call"));
    assert!(ag_events.iter().any(|e| e.event_type == "tool_result"));
    assert!(
        ag_events
            .iter()
            .any(|e| e.event_type == "label" && e.payload["signal"] == "oracle_outcome")
    );
    assert!(
        ag_events
            .iter()
            .all(|e| e.payload["origin"] == "antigravity_transcript")
    );
}
