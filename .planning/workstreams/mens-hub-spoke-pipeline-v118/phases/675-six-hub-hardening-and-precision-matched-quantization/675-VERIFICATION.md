# Phase 675 Verification

| Command | Result |
|---|---|
| `cargo test -p vox-quantize --features engine` | 74 passed; 0 failed |
| `cargo test -p vox-populi --features mens-train --lib vllm_lora` | 8 passed; 0 failed |
| `cargo test -p vox-populi --features mens-train --lib hub_sync` | 32 passed; 0 failed; 1 ignored |
| `cargo test -p vox-populi --features mens-train --lib hub_card` | 124 passed; 0 failed; 1 ignored |
| `cargo test -p vox-populi --features mens-train --lib macos_metal` | 10 passed; 0 failed |
| `cargo test -p vox-ml-cli --lib eval_gate` | 87 passed; 0 failed |
| `cargo test -p vox-ml-cli --lib commands::mens::hub` | 8 passed; 0 failed |
| `cargo test -p vox-ml-cli --features mens-hf-hub --lib commands::mens::hub` | 11 passed; 0 failed |
| `cargo run -p vox-arch-check` | exit 0 |
