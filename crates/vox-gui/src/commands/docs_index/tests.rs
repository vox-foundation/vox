use super::*;
use std::path::Path;

#[test]
fn parses_frontmatter_title_and_description() {
    let md = "---\ntitle: Mesh SSOT\ndescription: Seven phases of mesh work\ncategory: architecture\n---\n\n# Body\n";
    let fm = parse_frontmatter(md).expect("frontmatter");
    assert_eq!(fm.title, "Mesh SSOT");
    assert_eq!(fm.description, "Seven phases of mesh work");
    assert_eq!(fm.category.as_deref(), Some("architecture"));
}

#[test]
fn missing_frontmatter_returns_none() {
    assert!(parse_frontmatter("# Just a heading\n").is_none());
}

#[test]
fn strips_surrounding_quotes() {
    let md = "---\ntitle: \"Quoted Title\"\ndescription: 'single'\n---\nbody";
    let fm = parse_frontmatter(md).expect("frontmatter");
    assert_eq!(fm.title, "Quoted Title");
    assert_eq!(fm.description, "single");
}

#[test]
fn excludes_architecture_category() {
    let fm = Frontmatter {
        title: "Arch".into(),
        description: String::new(),
        category: Some("architecture".into()),
    };
    assert!(!is_help_doc(&fm, Path::new("docs/src/architecture/foo.md"),));
}

#[test]
fn includes_how_to() {
    let fm = Frontmatter {
        title: "How".into(),
        description: String::new(),
        category: Some("how-to".into()),
    };
    assert!(is_help_doc(&fm, Path::new("docs/src/how-to/foo.md"),));
}

#[test]
fn rejects_path_traversal_outside_docs_root() {
    let root = Path::new("/repo/docs/src");
    assert!(resolve_path_under_root(root, "../../../etc/passwd").is_err());
    assert!(resolve_path_under_root(root, "reference/../../outside.md").is_err());
}

#[test]
fn accepts_relative_help_doc_under_root() {
    let root = Path::new("/repo/docs/src");
    let resolved = resolve_path_under_root(root, "reference/cli.md").expect("resolve");
    assert!(resolved.ends_with("reference/cli.md"));
}

#[test]
fn resolves_workspace_paths_without_double_docs_src_prefix() {
    let repo = Path::new("/repo");
    let lib = Path::new("/home/user/.vox/library");

    let src_doc =
        resolve_workspace_doc_path(repo, Some(lib), "docs/src/reference/cli.md").expect("src");
    assert_eq!(src_doc, PathBuf::from("/repo/docs/src/reference/cli.md"));

    let wiki_doc = resolve_workspace_doc_path(repo, Some(lib), "docs/wiki/interfaces-and-apis.md")
        .expect("wiki");
    assert_eq!(
        wiki_doc,
        PathBuf::from("/repo/docs/wiki/interfaces-and-apis.md")
    );

    let contract_yaml = resolve_workspace_doc_path(
        repo,
        Some(lib),
        "contracts/documentation/kb-taxonomy.v1.yaml",
    )
    .expect("contract");
    assert_eq!(
        contract_yaml,
        PathBuf::from("/repo/contracts/documentation/kb-taxonomy.v1.yaml")
    );

    let crate_rs =
        resolve_workspace_doc_path(repo, Some(lib), "crates/vox-gui/src/main.rs").expect("rs");
    assert_eq!(crate_rs, PathBuf::from("/repo/crates/vox-gui/src/main.rs"));

    let lib_doc =
        resolve_workspace_doc_path(repo, Some(lib), "~/.vox/library/notes.md").expect("lib");
    assert_eq!(lib_doc, PathBuf::from("/home/user/.vox/library/notes.md"));
}

#[test]
fn rejects_env_secrets_and_traversal_in_workspace_doc_resolver() {
    let repo = Path::new("/repo");
    let lib = Path::new("/home/user/.vox/library");

    assert!(resolve_workspace_doc_path(repo, Some(lib), ".env").is_err());
    assert!(resolve_workspace_doc_path(repo, Some(lib), ".env.local").is_err());
    assert!(resolve_workspace_doc_path(repo, Some(lib), "../../../etc/passwd").is_err());
    assert!(resolve_workspace_doc_path(repo, Some(lib), "~/.ssh/id_rsa.txt").is_err());
}
