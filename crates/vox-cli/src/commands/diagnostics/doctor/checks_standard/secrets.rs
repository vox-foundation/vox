use super::super::common::Check;
use crate::commands::ci::run_body::run_body_helpers;

pub async fn run(_auto_heal: bool, checks: &mut Vec<Check>) {
    run_from(&std::env::current_dir().unwrap_or_default(), checks);
}

/// Both rows lint the Vox source tree, so they exist only inside a checkout.
fn run_from(start: &std::path::Path, checks: &mut Vec<Check>) {
    let Some(cwd) = crate::contributor_mode::locate_workspace_root_from(start) else {
        return;
    };

    // 1. Check Secrets Parity
    match run_body_helpers::run_secrets_parity(&cwd) {
        Ok(_) => {
            checks.push(Check::pass(
                "Secrets Parity",
                "contract (managed-env-names.v1.json) and docs are in sync with live code"
                    .to_string(),
            ));
        }
        Err(e) => {
            checks.push(Check::fail(
                "Secrets Parity",
                format!("{}. Run `vox ci secrets-contracts` or update docs.", e),
            ));
        }
    }

    // 2. Check Secret Env Guard (direct reads)
    // This is expensive if we scan all files, so we only do a shallow check or changed files
    // In doctor, we probably want to know if the current workspace state is "guard-compliant"
    match run_body_helpers::run_secret_env_guard(&cwd, false) {
        Ok(_) => {
            checks.push(Check::pass(
                "Secret Env Guard",
                "no direct secret env reads found in changed files".to_string(),
            ));
        }
        Err(e) => {
            checks.push(Check::fail(
                "Secret Env Guard",
                format!("{}. Migrate to secrets.resolve().", e),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_tree_lints_are_absent_outside_a_checkout() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut checks = Vec::new();
        run_from(tmp.path(), &mut checks);
        assert!(checks.is_empty());
    }
}
