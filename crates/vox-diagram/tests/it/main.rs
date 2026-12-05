//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]

mod fence_scan;
mod fix_safety;
mod fmt_props;
mod freeze_corpus;
mod grammar_card;
mod hostile_props;
mod limits_adversarial;
mod mermaid_corpus;
mod mermaid_export;
mod mermaid_export_props;
mod mermaid_export_seq;
mod mermaid_fixpoint;
mod mermaid_import;
mod mermaid_import_limits;
mod mermaid_import_props;
mod mermaid_import_review;
mod mermaid_import_seq;
mod mermaid_import_state;
mod mermaid_import_traps;
mod mermaid_import_words;
mod mermaid_roundtrip;
mod mermaid_unsupported;
mod migration_fidelity;
mod repair_props;
mod sequence_check;
mod sequence_corpus;
mod sequence_dsl;
mod sequence_ir;
mod sequence_mermaid;
mod sequence_props;
mod sequence_repair_review;
#[allow(dead_code)]
#[path = "../support/mod.rs"]
mod support;
mod svg_corpus;
mod svg_determinism;
mod svg_errors;
mod svg_geometry_props;
mod svg_hostile;
mod svg_render;
mod svg_sequence;
mod svg_sequence_geometry;
mod svg_sequence_safety;
mod svg_theme;
