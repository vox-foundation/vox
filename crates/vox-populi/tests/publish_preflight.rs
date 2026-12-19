#![cfg(feature = "mens-hf-hub")]

use std::path::Path;
use vox_populi::mens::hub_sync::{run_publish_preflight, set_publish_preflight};

#[test]
fn installed_preflight_refuses_publish() {
    assert!(run_publish_preflight(Path::new("."), true).is_ok());
    set_publish_preflight(|_, passed| {
        anyhow::ensure!(passed, "gate not passed");
        anyhow::bail!("no live endpoint receipt")
    });
    assert!(run_publish_preflight(Path::new("."), true).is_err());
}
