//! Vox public-identifier rename registry and primitive-tag lookup.
//!
//! Test support for `rename_consistency_test.rs`. Was the standalone
//! `vox-rename-registry` crate until v11.8 (its only consumer was this test).

pub mod primitive_tags;
pub mod renames;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_include_core_gui_tags() {
        assert!(primitive_tags::is_primitive("stack"));
        assert!(primitive_tags::is_primitive("button"));
        assert!(!primitive_tags::is_primitive("not-a-real-primitive"));
        assert!(!primitive_tags::all_primitives().is_empty());
    }
}
