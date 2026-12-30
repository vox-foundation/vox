//! The smoke that `vox ci release-build` runs on the shipped program, run here
//! on the debug build of the same default features.

use std::path::Path;

#[test]
fn release_smoke_passes_on_the_default_build() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if let Err(e) = vox_cli::commands::ci::release_smoke::smoke_vox_binary(
        Path::new(env!("CARGO_BIN_EXE_vox")),
        &repo_root,
    ) {
        panic!("{e:#}");
    }
}
