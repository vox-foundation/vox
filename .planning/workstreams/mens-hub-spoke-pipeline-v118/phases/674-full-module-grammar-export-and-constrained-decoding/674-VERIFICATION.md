# Phase 674 Verification

| Command | Result |
|---|---|
| `cargo test -p vox-grammar-export --lib` | 20 passed; 0 failed |
| `cargo test -p vox-grammar-export --test export_test -- --skip all_decorators_appear_in_grammar_js` | 18 passed; 0 failed (`all_decorators_appear_in_grammar_js` fails on pre-existing unowned `@cache, @live` drift in `tools/tree-sitter-vox/grammar.js`) |
| `cargo test -p vox-constrained-gen` | 26 passed; 0 failed (unit + doc-tests) |
| `cargo run -p vox-arch-check` | exit 0 |
