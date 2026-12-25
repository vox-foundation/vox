#![cfg(feature = "populi")]
use clap::Parser;
use vox_populi::transport::PopuliTransportState;

#[derive(Parser)]
struct Root {
    #[arg(long, global = true)]
    offline: bool,
}

#[test]
fn offline_flag_sets_env_before_state_is_built() {
    assert!(
        !PopuliTransportState::new()
            .offline_mode
            .load(std::sync::atomic::Ordering::SeqCst)
    );
    let r = Root::parse_from(["x", "--offline"]);
    vox_ml_cli::commands::populi_cli::apply_offline_flag(r.offline);
    assert!(
        PopuliTransportState::new()
            .offline_mode
            .load(std::sync::atomic::Ordering::SeqCst)
    );
}
