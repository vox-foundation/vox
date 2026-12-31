#![cfg_attr(test, allow(unsafe_code))] // test-only std::env::set_var (unsafe on edition 2024)
//! Trusted MCP caller role (human vs agent) for privileged operations.
//!
//! Derived from the launcher's `VOX_MCP_CALLER_ROLE` environment variable — not from
//! in-band tool request bodies — so an agent cannot assert "human".

use std::sync::OnceLock;

/// Trusted caller role for the current MCP server process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerRole {
    Human,
    Agent,
}

impl CallerRole {
    pub fn from_env() -> Self {
        match std::env::var("VOX_MCP_CALLER_ROLE")
            .ok()
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("human") => CallerRole::Human,
            _ => CallerRole::Agent,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CallerRole::Human => "human",
            CallerRole::Agent => "agent",
        }
    }
}

/// The process-wide trusted role (read once from the launcher's environment).
pub fn trusted_caller_role() -> CallerRole {
    static ROLE: OnceLock<CallerRole> = OnceLock::new();
    *ROLE.get_or_init(CallerRole::from_env)
}

/// Authenticated origin of a tool dispatch call.
///
/// Precedence (highest first):
/// 1. `in_agent_loop` → [`CallerOrigin::AgentToolLoop`] (always wins)
/// 2. [`in_untrusted_external_mcp`] → [`CallerOrigin::ExternalMcp`]
/// 3. [`in_human_remote_operator`] → [`CallerOrigin::HumanRemoteOperator`]
/// 4. `role == CallerRole::Human` → [`CallerOrigin::HumanLocalTauri`]
/// 5. Otherwise → [`CallerOrigin::ExternalMcp`]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerOrigin {
    HumanLocalTauri,
    HumanRemoteOperator,
    AgentToolLoop,
    ExternalMcp,
}

tokio::task_local! {
    /// Set by authenticated remote human operator dispatch paths.
    static HUMAN_REMOTE_OPERATOR: bool;
    /// Set by untrusted external MCP transport handlers so even a launcher
    /// with `VOX_MCP_CALLER_ROLE=human` cannot treat them as local human.
    static UNTRUSTED_EXTERNAL_MCP: bool;
}

/// Run `fut` within the authenticated remote human operator task-local scope.
pub async fn with_human_remote_operator<F: std::future::Future>(fut: F) -> F::Output {
    HUMAN_REMOTE_OPERATOR.scope(true, fut).await
}

/// Whether the current task is inside [`with_human_remote_operator`].
#[must_use]
pub fn in_human_remote_operator() -> bool {
    HUMAN_REMOTE_OPERATOR.try_with(|v| *v).unwrap_or(false)
}

/// Run `fut` within the untrusted external MCP task-local scope.
pub async fn with_untrusted_external_mcp<F: std::future::Future>(fut: F) -> F::Output {
    UNTRUSTED_EXTERNAL_MCP.scope(true, fut).await
}

/// Whether the current task is inside [`with_untrusted_external_mcp`].
#[must_use]
pub fn in_untrusted_external_mcp() -> bool {
    UNTRUSTED_EXTERNAL_MCP.try_with(|v| *v).unwrap_or(false)
}

impl CallerOrigin {
    /// Resolve caller origin from an explicit [`CallerRole`] and whether the
    /// call entered via an in-process agent tool loop.
    #[must_use]
    pub fn resolve_with(role: CallerRole, in_agent_loop: bool) -> Self {
        if in_agent_loop {
            Self::AgentToolLoop
        } else if in_untrusted_external_mcp() {
            Self::ExternalMcp
        } else if in_human_remote_operator() {
            Self::HumanRemoteOperator
        } else if role == CallerRole::Human {
            Self::HumanLocalTauri
        } else {
            Self::ExternalMcp
        }
    }

    /// Resolve caller origin using the process-wide [`trusted_caller_role`].
    #[must_use]
    pub fn resolve(in_agent_loop: bool) -> Self {
        Self::resolve_with(trusted_caller_role(), in_agent_loop)
    }

    /// Return `true` only for authenticated local or remote human operators.
    #[must_use]
    pub fn is_authenticated_human(self) -> bool {
        matches!(self, Self::HumanLocalTauri | Self::HumanRemoteOperator)
    }
}

#[cfg(test)]
mod tests {
    // Rust 2024 made std::env::{set_var,remove_var} unsafe; #[serial] tests.
    #![allow(unsafe_code)]
    use super::{
        CallerOrigin, CallerRole, in_human_remote_operator, in_untrusted_external_mcp,
        trusted_caller_role, with_human_remote_operator, with_untrusted_external_mcp,
    };
    use serial_test::serial;

    #[test]
    #[serial]
    fn caller_role_from_env_only_trusts_human_literal() {
        for (val, expect) in [
            (Some("human"), CallerRole::Human),
            (Some("HUMAN"), CallerRole::Human),
            (Some("  Human  "), CallerRole::Human),
            (Some("agent"), CallerRole::Agent),
            (Some("operator"), CallerRole::Agent),
            (Some(""), CallerRole::Agent),
            (None, CallerRole::Agent),
        ] {
            // SAFETY: `#[serial]` — no concurrent env mutation in this crate's tests.
            unsafe {
                match val {
                    Some(v) => std::env::set_var("VOX_MCP_CALLER_ROLE", v),
                    None => std::env::remove_var("VOX_MCP_CALLER_ROLE"),
                }
            }
            assert_eq!(CallerRole::from_env(), expect, "input {val:?}");
        }
    }

    #[test]
    #[serial]
    fn trusted_caller_role_matches_from_env() {
        // SAFETY: `#[serial]` — no concurrent env mutation in this crate's tests.
        unsafe { std::env::remove_var("VOX_MCP_CALLER_ROLE") };
        assert_eq!(trusted_caller_role(), CallerRole::Agent);
    }

    #[test]
    fn caller_origin_is_authenticated_human_matrix() {
        assert!(CallerOrigin::HumanLocalTauri.is_authenticated_human());
        assert!(CallerOrigin::HumanRemoteOperator.is_authenticated_human());
        assert!(!CallerOrigin::AgentToolLoop.is_authenticated_human());
        assert!(!CallerOrigin::ExternalMcp.is_authenticated_human());
    }

    #[tokio::test]
    async fn caller_origin_resolve_with_precedence_and_task_locals() {
        // Default outside any task-local scope
        assert!(!in_human_remote_operator());
        assert!(!in_untrusted_external_mcp());
        assert_eq!(
            CallerOrigin::resolve_with(CallerRole::Human, false),
            CallerOrigin::HumanLocalTauri
        );
        assert_eq!(
            CallerOrigin::resolve_with(CallerRole::Agent, false),
            CallerOrigin::ExternalMcp
        );
        assert_eq!(
            CallerOrigin::resolve_with(CallerRole::Human, true),
            CallerOrigin::AgentToolLoop
        );
        assert_eq!(
            CallerOrigin::resolve_with(CallerRole::Agent, true),
            CallerOrigin::AgentToolLoop
        );

        // Remote human operator overrides Agent role, loses to in_agent_loop,
        // and does not cross tokio::spawn.
        with_human_remote_operator(async {
            assert!(in_human_remote_operator());
            assert_eq!(
                CallerOrigin::resolve_with(CallerRole::Agent, false),
                CallerOrigin::HumanRemoteOperator
            );
            assert_eq!(
                CallerOrigin::resolve_with(CallerRole::Human, false),
                CallerOrigin::HumanRemoteOperator
            );
            assert_eq!(
                CallerOrigin::resolve_with(CallerRole::Human, true),
                CallerOrigin::AgentToolLoop
            );
            let spawned = tokio::spawn(async { in_human_remote_operator() })
                .await
                .expect("join");
            assert!(!spawned, "human remote operator scope must not cross spawn");

            // Untrusted external MCP overrides both Human role and remote operator,
            // while still losing to in_agent_loop.
            with_untrusted_external_mcp(async {
                assert!(in_untrusted_external_mcp());
                assert_eq!(
                    CallerOrigin::resolve_with(CallerRole::Human, false),
                    CallerOrigin::ExternalMcp
                );
                assert_eq!(
                    CallerOrigin::resolve_with(CallerRole::Agent, false),
                    CallerOrigin::ExternalMcp
                );
                assert_eq!(
                    CallerOrigin::resolve_with(CallerRole::Human, true),
                    CallerOrigin::AgentToolLoop
                );
                let spawned_ext = tokio::spawn(async { in_untrusted_external_mcp() })
                    .await
                    .expect("join");
                assert!(
                    !spawned_ext,
                    "untrusted external MCP scope must not cross spawn"
                );
            })
            .await;

            assert!(!in_untrusted_external_mcp());
        })
        .await;

        assert!(!in_human_remote_operator());
        assert!(!in_untrusted_external_mcp());
    }

    #[tokio::test]
    async fn caller_origin_resolve_delegates_to_trusted_caller_role() {
        let role = trusted_caller_role();
        assert_eq!(CallerOrigin::resolve(true), CallerOrigin::AgentToolLoop);
        assert_eq!(
            CallerOrigin::resolve(false),
            CallerOrigin::resolve_with(role, false)
        );
        with_human_remote_operator(async {
            assert_eq!(
                CallerOrigin::resolve(false),
                CallerOrigin::HumanRemoteOperator
            );
            assert_eq!(CallerOrigin::resolve(true), CallerOrigin::AgentToolLoop);
        })
        .await;
        with_untrusted_external_mcp(async {
            assert_eq!(CallerOrigin::resolve(false), CallerOrigin::ExternalMcp);
            assert_eq!(CallerOrigin::resolve(true), CallerOrigin::AgentToolLoop);
        })
        .await;
    }
}
