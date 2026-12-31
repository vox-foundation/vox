//! Capability-profile surface for MCP/HTTP hosts: re-exports the `vox-mcp-registry` profile types
//! and adds the `ServerState`-aware guard every advertise and dispatch path calls.

pub use vox_mcp_registry::{
    ActiveProfile, BootReport, CallContext, CallerRole, DEV_PROFILE_ID, Exposure,
    McpToolRegistryEntry, PROFILES, ProfileDenial, ProfileError, ProfileManifest, SideEffectClass,
    Subsystem, authorize_tool, registry_entry, subsystem_closure,
};

use crate::server_state::ServerState;

const DENIAL_CODES: &[&str] = &[
    "tool_not_in_profile",
    "subsystem_not_booted",
    "exposure_denied",
    "insufficient_role",
];

pub fn is_dev(profile: &ActiveProfile) -> bool {
    profile.ids.as_slice() == [DEV_PROFILE_ID]
}

/// Boot report used until plan 03's conditioned boot fills the real one.
pub fn full_boot_report() -> BootReport {
    BootReport {
        booted: Subsystem::ALL.iter().copied().collect(),
        failed: Default::default(),
    }
}

/// Profile gate for one canonical tool name. Names outside `TOOL_REGISTRY` (workspace `@tool`s,
/// skill macro tools, unknown names) keep today's handling under `dev` and are denied otherwise.
pub fn guard_tool(
    state: &ServerState,
    ctx: CallContext,
    canonical: &str,
) -> Result<(), ProfileDenial> {
    if registry_entry(canonical).is_none() {
        return if is_dev(&state.active_profile) {
            Ok(())
        } else {
            Err(ProfileDenial::ToolNotInProfile)
        };
    }
    let boot = state.boot_report.read();
    authorize_tool(&state.active_profile, &boot, ctx, canonical).map(|_| ())
}

pub fn denial_error_json(
    tool: &str,
    denial: &ProfileDenial,
    profile: &ActiveProfile,
) -> serde_json::Value {
    let message = match denial {
        ProfileDenial::ToolNotInProfile => {
            format!(
                "tool {tool} is not in the active profile ({})",
                profile.id_string()
            )
        }
        ProfileDenial::SubsystemNotBooted(s) => {
            format!(
                "tool {tool} requires subsystem {}, which is not running",
                s.as_str()
            )
        }
        ProfileDenial::ExposureDenied => format!("tool {tool} is not exposed to this caller"),
        ProfileDenial::InsufficientRole => format!("tool {tool} requires a write token"),
    };
    let mut error = serde_json::json!({ "code": denial.code(), "message": message });
    if let ProfileDenial::SubsystemNotBooted(s) = denial {
        error["subsystem"] = serde_json::Value::String(s.as_str().to_string());
    }
    serde_json::json!({ "error": error })
}

pub fn is_profile_denial_json(v: &serde_json::Value) -> bool {
    v.get("error")
        .and_then(|e| e.get("code"))
        .and_then(|c| c.as_str())
        .is_some_and(|c| DENIAL_CODES.contains(&c))
}

/// Meta "Rule of Two" / Lethal Trifecta session risk axes (`CTRL-03`).
///
/// An agent session may combine at most two of these three capability axes concurrently.
/// Enabling all three simultaneously fails closed via [`enforce_meta_rule_of_two`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SessionRiskAxes {
    pub untrusted_external_input: bool,
    pub private_workspace_or_clavis_access: bool,
    pub external_egress_or_state_mutation: bool,
}

impl SessionRiskAxes {
    /// Number of active risk axes (`0..=3`).
    #[must_use]
    pub fn active_axes_count(&self) -> u8 {
        u8::from(self.untrusted_external_input)
            + u8::from(self.private_workspace_or_clavis_access)
            + u8::from(self.external_egress_or_state_mutation)
    }

    /// Combine two [`SessionRiskAxes`] flags via logical OR.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            untrusted_external_input: self.untrusted_external_input
                || other.untrusted_external_input,
            private_workspace_or_clavis_access: self.private_workspace_or_clavis_access
                || other.private_workspace_or_clavis_access,
            external_egress_or_state_mutation: self.external_egress_or_state_mutation
                || other.external_egress_or_state_mutation,
        }
    }
}

/// Fail-closed violation raised when a tool invocation would activate all 3 [`SessionRiskAxes`] (`CTRL-03`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RuleOfTwoViolation {
    pub tool_name: String,
    pub resulting_axes: SessionRiskAxes,
    pub message: String,
}

impl std::fmt::Display for RuleOfTwoViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RuleOfTwoViolation {}

fn has_tool_token(lower: &str, token: &str) -> bool {
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == token)
}

/// Classify a canonical or external tool name onto the three [`SessionRiskAxes`] (`CTRL-03`).
#[must_use]
pub fn classify_tool_risk_axes(tool_name: &str) -> SessionRiskAxes {
    let canonical = crate::tool_aliases::canonical_tool_name(tool_name.trim());
    let lower = canonical.to_ascii_lowercase();
    let entry = registry_entry(canonical);

    let is_browser = lower.starts_with("vox_browser_")
        || entry.is_some_and(|e| e.requires.contains(&Subsystem::Browser));
    let is_external_mcp = lower.starts_with("mcp__");
    let is_unknown = entry.is_none() && !lower.is_empty();

    let unknown_shell = is_unknown
        && (has_tool_token(&lower, "bash")
            || has_tool_token(&lower, "sh")
            || has_tool_token(&lower, "zsh")
            || has_tool_token(&lower, "fish")
            || has_tool_token(&lower, "dash")
            || has_tool_token(&lower, "ksh")
            || has_tool_token(&lower, "cmd")
            || has_tool_token(&lower, "pwsh")
            || has_tool_token(&lower, "powershell")
            || has_tool_token(&lower, "python")
            || has_tool_token(&lower, "python3")
            || has_tool_token(&lower, "node")
            || has_tool_token(&lower, "eval")
            || lower.contains("shell")
            || lower.contains("run_command"));
    let unknown_network = is_unknown
        && (has_tool_token(&lower, "curl")
            || has_tool_token(&lower, "wget")
            || has_tool_token(&lower, "nc")
            || has_tool_token(&lower, "ncat")
            || has_tool_token(&lower, "netcat")
            || has_tool_token(&lower, "socat")
            || has_tool_token(&lower, "ssh")
            || has_tool_token(&lower, "scp")
            || has_tool_token(&lower, "rsync")
            || has_tool_token(&lower, "ftp")
            || has_tool_token(&lower, "sftp")
            || has_tool_token(&lower, "http")
            || has_tool_token(&lower, "https")
            || has_tool_token(&lower, "socket")
            || lower.contains("network")
            || lower.contains("webhook"));
    let unknown_write = is_unknown
        && (has_tool_token(&lower, "write")
            || has_tool_token(&lower, "edit")
            || has_tool_token(&lower, "patch")
            || has_tool_token(&lower, "delete")
            || has_tool_token(&lower, "remove")
            || has_tool_token(&lower, "unlink")
            || has_tool_token(&lower, "mkdir")
            || has_tool_token(&lower, "rmdir")
            || has_tool_token(&lower, "chmod")
            || has_tool_token(&lower, "chown")
            || has_tool_token(&lower, "truncate"));

    let untrusted_external_input = is_external_mcp
        || is_browser
        || unknown_network
        || lower.starts_with("vox_openclaw_")
        || lower.starts_with("vox_agent_")
        || lower.contains("scrape")
        || lower.contains("fetch")
        || lower.contains("ingest_url")
        || lower.contains("deep_research")
        || lower.contains("web")
        || lower.contains("remote")
        || lower.contains("inbox")
        || entry.is_some_and(|e| {
            e.requires.contains(&Subsystem::Research) || e.product_lane == "interop"
        });

    let private_workspace_or_clavis_access = unknown_shell
        || unknown_write
        || lower.contains("secret")
        || lower.contains("clavis")
        || lower.contains("repo_")
        || lower.contains("file")
        || lower.contains("read_")
        || lower.contains("memory")
        || lower.contains("db_")
        || lower.contains("codex")
        || lower.contains("git_")
        || lower.contains("terminal")
        || lower.contains("workspace")
        || lower.contains("config")
        || lower.contains("cookies")
        || entry.is_some_and(|e| {
            e.requires.iter().any(|s| {
                matches!(
                    s,
                    Subsystem::Db | Subsystem::Memory | Subsystem::Sessions | Subsystem::Compiler
                )
            }) || matches!(
                e.side_effect_class,
                SideEffectClass::WritesFiles
                    | SideEffectClass::SpawnsProcess
                    | SideEffectClass::Destructive
            )
        });

    let external_egress_or_state_mutation = is_external_mcp
        || unknown_shell
        || unknown_network
        || unknown_write
        || lower.contains("write")
        || lower.contains("edit")
        || lower.contains("patch")
        || lower.contains("delete")
        || lower.contains("remove")
        || lower.contains("exec")
        || lower.contains("spawn")
        || lower.contains("send")
        || lower.contains("publish")
        || lower.contains("push")
        || lower.contains("notify")
        || lower.contains("create")
        || lower.contains("update")
        || lower.contains("post")
        || lower.contains("upload")
        || lower.starts_with("vox_news_")
        || lower.starts_with("vox_scientia_")
        || entry.is_some_and(|e| {
            matches!(
                e.side_effect_class,
                SideEffectClass::WritesFiles
                    | SideEffectClass::SpawnsProcess
                    | SideEffectClass::Network
                    | SideEffectClass::RemoteMutation
                    | SideEffectClass::Destructive
            )
        });

    SessionRiskAxes {
        untrusted_external_input,
        private_workspace_or_clavis_access,
        external_egress_or_state_mutation,
    }
}

/// LRU of session axes: `order` front = least recently used (evicted first).
#[derive(Default)]
struct SessionAxesLru {
    /// `Weak` pins the orchestrator allocation so a dead state's address is never reused as a key.
    map: std::collections::HashMap<
        (usize, String),
        (
            std::sync::Weak<vox_orchestrator::Orchestrator>,
            SessionRiskAxes,
        ),
    >,
    order: std::collections::VecDeque<(usize, String)>,
}

const SESSION_RULE_OF_TWO_CAP: usize = 4096;

static SESSION_RULE_OF_TWO_AXES: std::sync::OnceLock<parking_lot::Mutex<SessionAxesLru>> =
    std::sync::OnceLock::new();

/// Enforce Meta's Rule of Two across a stateful session bound to `state` (`CR-R3-03`).
///
/// Accumulates [`SessionRiskAxes`] per `(state, session_id)` and fails closed without
/// mutating stored session state when `tool_name` would activate all 3 risk axes.
pub fn enforce_session_rule_of_two(
    state: &ServerState,
    session_id: &str,
    tool_name: &str,
) -> Result<SessionRiskAxes, RuleOfTwoViolation> {
    let scope_id = std::sync::Arc::as_ptr(&state.orchestrator) as usize;
    let map = SESSION_RULE_OF_TWO_AXES.get_or_init(Default::default);
    let mut guard = map.lock();
    let key = (scope_id, session_id.to_string());
    let cur = guard
        .map
        .get(&key)
        .map_or(SessionRiskAxes::default(), |e| e.1);
    let next = enforce_meta_rule_of_two(cur, tool_name)?;
    guard.order.retain(|k| k != &key); // ponytail: O(n) touch, n <= cap
    guard.order.push_back(key.clone());
    guard
        .map
        .insert(key, (std::sync::Arc::downgrade(&state.orchestrator), next));
    while guard.order.len() > SESSION_RULE_OF_TWO_CAP {
        if let Some(old) = guard.order.pop_front() {
            guard.map.remove(&old);
        }
    }
    Ok(next)
}

/// Whether `tool_name` is all three axes on its own AND floored, i.e. dispatch always parks it
/// for a human approval agents cannot grant. Such a call has the human-in-the-loop exit of the
/// Rule of Two instead of the fail-closed refusal.
#[must_use]
pub fn rule_of_two_human_confirmed(tool_name: &str) -> bool {
    vox_orchestrator::oversight::floor::name_is_floored(tool_name)
        && classify_tool_risk_axes(tool_name).active_axes_count() >= 3
}

/// Enforce Meta's Rule of Two: fail closed whenever all 3 [`SessionRiskAxes`] become true simultaneously (`CTRL-03`).
pub fn enforce_meta_rule_of_two(
    axes: SessionRiskAxes,
    tool_name: &str,
) -> Result<SessionRiskAxes, RuleOfTwoViolation> {
    let tool_axes = classify_tool_risk_axes(tool_name);
    let resulting_axes = axes.union(tool_axes);
    if resulting_axes.active_axes_count() >= 3 {
        return Err(RuleOfTwoViolation {
            tool_name: tool_name.to_string(),
            resulting_axes,
            message: format!(
                "Meta Rule of Two violation: invoking '{tool_name}' activates all 3 risk axes simultaneously \
                 (untrusted_external_input={}, private_workspace_or_clavis_access={}, external_egress_or_state_mutation={}).",
                resulting_axes.untrusted_external_input,
                resulting_axes.private_workspace_or_clavis_access,
                resulting_axes.external_egress_or_state_mutation,
            ),
        });
    }
    Ok(resulting_axes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server_state::ServerState;

    #[test]
    fn is_dev_only_for_the_dev_profile() {
        assert!(is_dev(&ActiveProfile::dev()));
        assert!(!is_dev(
            &ActiveProfile::resolve(&["models"]).expect("models")
        ));
    }

    #[test]
    fn full_boot_report_has_every_subsystem_up() {
        let r = full_boot_report();
        for s in Subsystem::ALL {
            assert!(r.is_up(*s));
        }
        assert!(r.failed.is_empty());
    }

    #[tokio::test]
    async fn default_state_is_dev_with_everything_booted() {
        let state = ServerState::new_test().await;
        assert!(is_dev(&state.active_profile));
        assert_eq!(*state.boot_report.read(), full_boot_report());
    }

    #[tokio::test]
    async fn guard_passes_non_registry_names_only_under_dev() {
        let dev = ServerState::new_test().await;
        assert_eq!(
            guard_tool(&dev, CallContext::LOCAL_WRITE, "read_file"),
            Ok(())
        );
        let models = dev
            .clone()
            .with_profile(ActiveProfile::resolve(&["models"]).expect("models"));
        assert_eq!(
            guard_tool(&models, CallContext::LOCAL_WRITE, "read_file"),
            Err(ProfileDenial::ToolNotInProfile)
        );
    }

    #[tokio::test]
    async fn guard_filters_registry_tools_by_profile() {
        let state = ServerState::new_test()
            .await
            .with_profile(ActiveProfile::resolve(&["models"]).expect("models"));
        assert_eq!(
            guard_tool(&state, CallContext::LOCAL_WRITE, "vox_list_models"),
            Ok(())
        );
        assert_eq!(
            guard_tool(&state, CallContext::LOCAL_WRITE, "vox_git_status"),
            Err(ProfileDenial::ToolNotInProfile)
        );
    }

    #[tokio::test]
    async fn guard_reports_subsystem_not_booted_from_state_boot_report() {
        let profile = ActiveProfile::resolve(&["knowledge"]).expect("knowledge");
        let tool = *profile
            .tools
            .iter()
            .find(|t| !registry_entry(t).expect("registry").requires.is_empty())
            .expect("knowledge has a tool with requires");
        let first = registry_entry(tool).expect("registry").requires[0];
        let state = ServerState::new_test().await.with_profile(profile);
        *state.boot_report.write() = BootReport::default();
        assert_eq!(
            guard_tool(&state, CallContext::LOCAL_WRITE, tool),
            Err(ProfileDenial::SubsystemNotBooted(first))
        );
    }

    #[test]
    fn denial_json_matches_the_contract_shape() {
        let v = denial_error_json(
            "vox_kb_search",
            &ProfileDenial::SubsystemNotBooted(Subsystem::SearchIndex),
            &ActiveProfile::dev(),
        );
        assert_eq!(
            v,
            serde_json::json!({"error": {
                "code": "subsystem_not_booted",
                "message": "tool vox_kb_search requires subsystem search_index, which is not running",
                "subsystem": "search_index"
            }})
        );
        let v = denial_error_json(
            "vox_git_status",
            &ProfileDenial::ToolNotInProfile,
            &ActiveProfile::resolve(&["models"]).expect("models"),
        );
        assert_eq!(v["error"]["code"], "tool_not_in_profile");
        assert_eq!(
            v["error"]["message"],
            "tool vox_git_status is not in the active profile (models)"
        );
        assert!(v["error"].get("subsystem").is_none());
    }

    #[test]
    fn is_profile_denial_json_recognizes_only_denial_codes() {
        let v = denial_error_json("x", &ProfileDenial::ExposureDenied, &ActiveProfile::dev());
        assert!(is_profile_denial_json(&v));
        assert!(!is_profile_denial_json(
            &serde_json::json!({"error": {"code": "other"}})
        ));
        assert!(!is_profile_denial_json(
            &serde_json::json!({"success": false, "error": "boom"})
        ));
    }

    #[test]
    fn every_bundle_profile_id_resolves() {
        for b in vox_plugin_catalog::all_bundles() {
            let ids: Vec<&str> = b.profiles.iter().map(String::as_str).collect();
            assert!(
                ActiveProfile::resolve(&ids).is_ok(),
                "bundle {} has unknown profile ids {ids:?}",
                b.id
            );
        }
    }

    #[test]
    fn meta_rule_of_two_permits_two_axes_and_fails_closed_on_third() {
        let s0 = SessionRiskAxes::default();
        assert_eq!(s0.active_axes_count(), 0);

        // Axis 1: private workspace / Clavis read
        let s1 = enforce_meta_rule_of_two(s0, "vox_secrets_doctor")
            .expect("private access alone must be allowed");
        assert!(s1.private_workspace_or_clavis_access);
        assert_eq!(s1.active_axes_count(), 1);

        // Axis 2: untrusted external input (browser read-only text)
        let s2 = enforce_meta_rule_of_two(s1, "vox_browser_text")
            .expect("two concurrent axes must be allowed");
        assert!(s2.untrusted_external_input);
        assert!(s2.private_workspace_or_clavis_access);
        assert!(!s2.external_egress_or_state_mutation);
        assert_eq!(s2.active_axes_count(), 2);

        // Axis 3: external egress / state mutation -> lethal trifecta -> fail closed
        let err = enforce_meta_rule_of_two(s2, "vox_a2a_send")
            .expect_err("all 3 axes simultaneously must fail closed");
        assert_eq!(err.tool_name, "vox_a2a_send");
        assert_eq!(err.resulting_axes.active_axes_count(), 3);
        assert!(err.to_string().contains("Meta Rule of Two violation"));
    }

    /// Listing external MCP servers reads untrusted text and reaches out; it reads nothing private.
    /// Classed `writes_files` it was all three axes on its own, so dispatch refused every call.
    #[test]
    fn listing_mcp_servers_is_two_axes_and_stays_apart_from_private_access() {
        let two_axes = SessionRiskAxes {
            untrusted_external_input: true,
            private_workspace_or_clavis_access: false,
            external_egress_or_state_mutation: true,
        };
        assert_eq!(classify_tool_risk_axes("vox_list_mcp_servers"), two_axes);

        let listed =
            enforce_meta_rule_of_two(SessionRiskAxes::default(), "vox_list_mcp_servers").unwrap();
        for private_tool in ["vox_git_status", "vox_secrets_doctor"] {
            assert!(registry_entry(private_tool).is_some(), "{private_tool}");
            let private =
                enforce_meta_rule_of_two(SessionRiskAxes::default(), private_tool).unwrap();
            assert!(
                private.private_workspace_or_clavis_access && private.active_axes_count() == 1,
                "{private_tool}: {private:?}"
            );
            assert!(enforce_meta_rule_of_two(private, "vox_list_mcp_servers").is_err());
            assert!(enforce_meta_rule_of_two(listed, private_tool).is_err());
        }

        // Its neighbour keeps its classification: untrusted input only.
        assert_eq!(
            classify_tool_risk_axes("vox_call_mcp_lazy"),
            SessionRiskAxes {
                untrusted_external_input: true,
                ..SessionRiskAxes::default()
            }
        );
    }

    #[test]
    fn unknown_risky_tools_and_network_spawns_process_classify_conservatively() {
        let bash_axes = classify_tool_risk_axes("bash");
        assert!(bash_axes.private_workspace_or_clavis_access);
        assert!(bash_axes.external_egress_or_state_mutation);

        let curl_axes = classify_tool_risk_axes("curl");
        assert!(curl_axes.untrusted_external_input);
        assert!(curl_axes.external_egress_or_state_mutation);

        let wget_axes = classify_tool_risk_axes("wget");
        assert!(wget_axes.untrusted_external_input);
        assert!(wget_axes.external_egress_or_state_mutation);

        // Combining browser read + bash triggers Rule of Two
        let s1 = enforce_meta_rule_of_two(SessionRiskAxes::default(), "vox_browser_text").unwrap();
        assert!(enforce_meta_rule_of_two(s1, "bash").is_err());

        // Combining private read + curl triggers Rule of Two
        let s2 =
            enforce_meta_rule_of_two(SessionRiskAxes::default(), "vox_secrets_doctor").unwrap();
        assert!(enforce_meta_rule_of_two(s2, "curl").is_err());

        // SideEffectClass::Network -> external_egress_or_state_mutation
        if let Some(net_tool) = vox_mcp_registry::TOOL_REGISTRY
            .iter()
            .find(|e| e.side_effect_class == SideEffectClass::Network)
        {
            assert!(classify_tool_risk_axes(net_tool.name).external_egress_or_state_mutation);
        }
        // SideEffectClass::SpawnsProcess -> private_workspace_or_clavis_access
        if let Some(proc_tool) = vox_mcp_registry::TOOL_REGISTRY
            .iter()
            .find(|e| e.side_effect_class == SideEffectClass::SpawnsProcess)
        {
            assert!(classify_tool_risk_axes(proc_tool.name).private_workspace_or_clavis_access);
        }
    }
}

#[cfg(test)]
mod rule_of_two_lru_tests {
    use super::*;

    #[tokio::test]
    async fn eviction_is_lru_not_clear_all() {
        let state = ServerState::new_test().await;
        enforce_session_rule_of_two(&state, "keep", "vox_browser_text").unwrap();
        for i in 0..SESSION_RULE_OF_TWO_CAP {
            enforce_session_rule_of_two(&state, "keep", "vox_browser_text").unwrap(); // stay recent
            enforce_session_rule_of_two(&state, &format!("s{i}"), "vox_browser_text").unwrap();
        }
        let axes = enforce_session_rule_of_two(&state, "keep", "vox_browser_text").unwrap();
        assert!(
            axes.untrusted_external_input,
            "recently used session survived eviction"
        );
    }
}
