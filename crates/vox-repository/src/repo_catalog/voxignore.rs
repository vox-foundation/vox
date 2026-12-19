//! `.voxignore` reader — simple line-by-line gitignore-compatible pattern list.
//!
//! Loaded once per query; patterns are applied as additional skip predicates
//! in WalkDir. No globset dep in this MVP — use the existing `glob` crate.

use std::path::Path;

pub struct VoxIgnore {
    patterns: Vec<String>,
}

impl VoxIgnore {
    pub fn load(repo_root: &Path) -> Self {
        let path = repo_root.join(".voxignore");
        let patterns = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .map(str::to_string)
            .collect();
        Self { patterns }
    }

    /// Returns true if `rel_path` (forward-slash, repo-relative) matches any ignore pattern.
    ///
    /// gitignore-style: `dir/` ignores the directory and everything under it at any depth; a
    /// pattern without `/` matches any path component; otherwise it is a glob on the full path.
    pub fn is_ignored(&self, rel_path: &str) -> bool {
        let rel = rel_path.trim_matches('/');
        self.patterns.iter().any(|pat| {
            let pat = pat.trim();
            let (core, dir_only) = match pat.strip_suffix('/') {
                Some(c) => (c.trim_start_matches('/'), true),
                None => (pat.trim_start_matches('/'), false),
            };
            let Ok(p) = glob::Pattern::new(core) else {
                return false;
            };
            if !dir_only && p.matches(rel) {
                return true;
            }
            let comps: Vec<&str> = rel.split('/').collect();
            if core.contains('/') {
                // Anchored multi-component pattern: match each path prefix.
                (1..=comps.len()).any(|n| p.matches(&comps[..n].join("/")))
            } else {
                // Single-name pattern: any component (for `dir/`, the last component is a file
                // only if the caller says so; a trailing-slash rule still hides the subtree).
                comps.iter().any(|c| p.matches(c))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::VoxIgnore;

    #[test]
    fn gitignore_style_dir_name_and_glob_patterns_are_enforced() {
        let v = VoxIgnore {
            patterns: vec!["secrets/".into(), "*.pem".into(), "docs/private/".into()],
        };
        assert!(v.is_ignored("secrets"));
        assert!(v.is_ignored("a/secrets/key.txt"));
        assert!(v.is_ignored("k/cert.pem"));
        assert!(v.is_ignored("docs/private/x.md"));
        assert!(!v.is_ignored("docs/public/x.md"));
        assert!(!v.is_ignored("src/lib.rs"));
    }
}
