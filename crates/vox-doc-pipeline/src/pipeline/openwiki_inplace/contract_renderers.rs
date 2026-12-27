//! Fast parameterized contract & crate-overview `openwiki:auto` region renderers.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use serde_yaml::Value;
use vox_bounded_fs::read_utf8_path_capped;

use crate::pipeline::openwiki::{DeepCrateSymbol, extract_deep_crate_symbols, parse_layers_toml};

use super::CanonicalAutoSyncError;
use super::region_renderers::{escape_region_cell as esc, relative_link_path as rel_link};

const CRATE_SYMBOL_CAP: usize = 12;
const CONTRACT_ROW_CAP: usize = 40;

type FileStamp = (u64, Option<SystemTime>);
type FileCache<T> = OnceLock<Mutex<HashMap<PathBuf, (FileStamp, Arc<T>)>>>;
static CACHE: FileCache<Value> = OnceLock::new();
static LAYERS_CACHE: FileCache<HashMap<String, (u8, String)>> = OnceLock::new();
static SYMBOLS_CACHE: FileCache<Vec<DeepCrateSymbol>> = OnceLock::new();

fn jailed_canon(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    let bad = |c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    };
    if rel.is_empty() || p.is_absolute() || p.components().any(bad) {
        return Err(format!("unsafe relative path `{rel}`"));
    }
    let root_canon = root
        .canonicalize()
        .map_err(|e| format!("canonicalize root: {e}"))?;
    let canon = root
        .join(rel)
        .canonicalize()
        .map_err(|e| format!("missing {rel}: {e}"))?;
    if !canon.starts_with(&root_canon) {
        return Err(format!("path `{rel}` escapes repository root"));
    }
    Ok(canon)
}

fn cached_file<T>(
    slot: &'static FileCache<T>,
    root: &Path,
    rel: &str,
    load: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<Arc<T>, String> {
    let canon = jailed_canon(root, rel)?;
    let meta = fs::metadata(&canon).map_err(|e| format!("stat: {e}"))?;
    let stamp = (meta.len(), meta.modified().ok());
    let lock = slot.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(g) = lock.lock()
        && let Some((prev, val)) = g.get(&canon)
        && *prev == stamp
    {
        return Ok(Arc::clone(val));
    }
    let arc = Arc::new(load(&canon)?);
    if let Ok(mut g) = lock.lock() {
        g.insert(canon, (stamp, Arc::clone(&arc)));
    }
    Ok(arc)
}

fn load_layers_map(root: &Path) -> Arc<HashMap<String, (u8, String)>> {
    cached_file(
        &LAYERS_CACHE,
        root,
        "docs/src/architecture/layers.toml",
        |c| {
            let raw = read_utf8_path_capped(c).unwrap_or_default();
            Ok(parse_layers_toml(&raw)
                .into_iter()
                .map(|e| (e.name, (e.layer, e.kind)))
                .collect())
        },
    )
    .unwrap_or_default()
}

fn load_crate_symbols(root: &Path, rel: &str) -> Arc<Vec<DeepCrateSymbol>> {
    cached_file(&SYMBOLS_CACHE, root, rel, |c| {
        Ok(extract_deep_crate_symbols(
            &read_utf8_path_capped(c).unwrap_or_default(),
            rel,
        ))
    })
    .unwrap_or_default()
}

#[derive(Clone, Copy)]
enum Kind {
    Cli,
    Mcp,
    Env,
}

fn syn_err(f: &str, line: usize, msg: String) -> CanonicalAutoSyncError {
    CanonicalAutoSyncError::MarkerSyntax {
        rel_path: f.into(),
        line,
        message: msg,
    }
}

fn load_yaml(root: &Path, rel: &str) -> Result<Arc<Value>, String> {
    cached_file(&CACHE, root, rel, |c| {
        let raw = read_utf8_path_capped(c).map_err(|e| format!("read: {e}"))?;
        serde_yaml::from_str(&raw).map_err(|e| format!("parse: {e}"))
    })
}

fn yseq<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k)
        .and_then(Value::as_sequence)
        .map_or(&[], Vec::as_slice)
}

fn ystr<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn cell(val: Option<&str>, d: &str, code: bool) -> String {
    match val {
        Some(s) if code => format!("`{}`", esc(s, d)),
        Some(s) => esc(s, d),
        None => "—".into(),
    }
}

fn cargo_description(toml: &str) -> Option<String> {
    let mut in_pkg = false;
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            in_pkg = line == "[package]";
            continue;
        }
        let Some((k, rhs)) = in_pkg.then(|| line.split_once('=')).flatten() else {
            continue;
        };
        if k.trim() != "description" {
            continue;
        }
        let v = rhs.trim();
        let q = v.chars().next().filter(|&c| c == '"' || c == '\'')?;
        let (mut out, mut it) = (String::new(), v[1..].chars());
        while let Some(c) = it.next() {
            if q == '"' && c == '\\' {
                out.extend(it.next());
            } else if c == q {
                return (!out.trim().is_empty()).then(|| out.trim().into());
            } else {
                out.push(c);
            }
        }
    }
    None
}

fn check_crate(root: &Path, name: &str, f: &str, ln: usize) -> Result<(), CanonicalAutoSyncError> {
    let err = |m| syn_err(f, ln, m);
    let ok = !name.is_empty()
        && name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'));
    if !ok {
        return Err(err(format!("invalid `crate-overview:` crate `{name}`")));
    }
    let rel = format!("crates/{name}/Cargo.toml");
    if !root.join(&rel).is_file() {
        return Err(err(format!("`crate-overview:{name}` missing `{rel}`")));
    }
    jailed_canon(root, &rel).map_err(err)?;
    Ok(())
}

fn render_crate(root: &Path, d: &str, name: &str) -> Result<String, CanonicalAutoSyncError> {
    let man_rel = format!("crates/{name}/Cargo.toml");
    let man_canon = jailed_canon(root, &man_rel).map_err(CanonicalAutoSyncError::Io)?;
    let man_raw = read_utf8_path_capped(&man_canon)
        .map_err(|e| CanonicalAutoSyncError::Io(format!("read `{man_rel}`: {e}")))?;
    let layers = load_layers_map(root);
    let le = layers.get(name);
    let layer = le.map_or_else(|| "—".into(), |(l, _)| format!("`L{l}`"));
    let kind = cell(Some(le.map_or("library", |(_, k)| k.as_str())), d, true);
    let api_rel = format!("docs/src/api/{name}.generated.md");
    let api = if root.join(&api_rel).is_file() {
        format!(" · **API:** [`{name}`]({})", rel_link(d, &api_rel))
    } else {
        String::new()
    };
    let mh = rel_link(d, &man_rel);
    let mut out = format!(
        "- **Crate:** `{name}` · **Layer:** {layer} · **Kind:** {kind} · **Manifest:** [`{man_rel}`]({mh}){api}\n"
    );
    if let Some(desc) = cargo_description(&man_raw) {
        out.push_str(&format!("- **Description:** {}\n", esc(&desc, d)));
    }
    let Some(rel) = ["lib.rs", "main.rs"]
        .iter()
        .map(|f| format!("crates/{name}/src/{f}"))
        .find(|r| root.join(r).is_file())
    else {
        return Ok(out.trim_end().into());
    };
    let syms = load_crate_symbols(root, &rel);
    if syms.is_empty() {
        return Ok(out.trim_end().into());
    }
    let href = rel_link(d, &rel);
    out.push_str("\n| Kind | Symbol | Source Anchor |\n|---|---|---|\n");
    for s in syms.iter().take(CRATE_SYMBOL_CAP) {
        let rng = if s.end_line > s.start_line {
            format!("L{}-L{}", s.start_line, s.end_line)
        } else {
            format!("L{}", s.start_line)
        };
        let (k, n) = (esc(&s.kind, d), esc(&s.name, d));
        out.push_str(&format!(
            "| `{k}` | `{n}` | [`{rel}#{rng}`]({href}#{rng}) |\n"
        ));
    }
    if syms.len() > CRATE_SYMBOL_CAP {
        out.push_str(&format!(
            "\n_Showing top {CRATE_SYMBOL_CAP} of {} exported symbols from [`{rel}`]({href})._\n",
            syms.len()
        ));
    }
    Ok(out.trim_end().into())
}

fn kind_spec(k: Kind) -> (&'static str, &'static str, &'static str) {
    match k {
        Kind::Cli => (
            "contracts/cli/command-registry.yaml",
            "operations",
            "| Command | Status | Product Lane | Feature Gate |\n|---|---|---|---|\n",
        ),
        Kind::Mcp => (
            "contracts/mcp/tool-registry.canonical.yaml",
            "tools",
            "| Tool | Description | Subsystem / Lane |\n|---|---|---|\n",
        ),
        Kind::Env => (
            "contracts/config/env-vars.v1.yaml",
            "variables",
            "| Env Var | Description | Default / Notes |\n|---|---|---|\n",
        ),
    }
}

fn format_item(kind: Kind, item: &Value, np: &str, p: &str, d: &str) -> Option<(String, String)> {
    match kind {
        Kind::Cli => {
            if ystr(item, "surface") != Some("vox-cli") || ystr(item, "status") != Some("active") {
                return None;
            }
            let cmd = yseq(item, "path")
                .iter()
                .filter_map(Value::as_str)
                .flat_map(str::split_whitespace)
                .collect::<Vec<_>>()
                .join(" ");
            let hit = !cmd.is_empty()
                && if np.ends_with(['-', '_', ':']) {
                    cmd.starts_with(np)
                } else {
                    cmd == np || cmd.strip_prefix(np).is_some_and(|r| r.starts_with(' '))
                };
            if !hit {
                return None;
            }
            let lane = cell(ystr(item, "product_lane"), d, true);
            let gate = cell(ystr(item, "feature_gate"), d, true);
            let row = format!("| `vox {}` | `active` | {lane} | {gate} |\n", esc(&cmd, d));
            Some((cmd, row))
        }
        Kind::Mcp => {
            let name = ystr(item, "name").filter(|n| n.starts_with(p))?;
            if ystr(item, "status").is_some_and(|s| s != "active") {
                return None;
            }
            let desc = cell(ystr(item, "description"), d, false);
            let lane = cell(ystr(item, "product_lane"), d, true);
            let row = format!("| `{}` | {desc} | {lane} |\n", esc(name, d));
            Some((name.into(), row))
        }
        Kind::Env => {
            let name = ystr(item, "name").filter(|n| n.starts_with(p))?;
            let mut notes = Vec::new();
            match item.get("default") {
                Some(Value::String(s)) if !s.trim().is_empty() => {
                    notes.push(format!("default: `{}`", esc(s.trim(), d)))
                }
                Some(Value::Number(n)) => notes.push(format!("default: `{n}`")),
                Some(Value::Bool(b)) => notes.push(format!("default: `{b}`")),
                _ => {}
            }
            if item.get("required") == Some(&Value::Bool(true)) {
                notes.push("required".into());
            }
            for (lbl, key) in [("kind", "kind"), ("owner", "owner_crate")] {
                if let Some(s) = ystr(item, key) {
                    notes.push(format!("{lbl}: `{}`", esc(s, d)));
                }
            }
            let n = if notes.is_empty() {
                "—".into()
            } else {
                notes.join(" · ")
            };
            let desc = cell(ystr(item, "description"), d, false);
            let row = format!("| `{}` | {desc} | {n} |\n", esc(name, d));
            Some((name.into(), row))
        }
    }
}

fn collect(kind: Kind, root: &Path, d: &str, p: &str) -> Result<Vec<String>, String> {
    let (reg, seq, _) = kind_spec(kind);
    let doc = load_yaml(root, reg)?;
    let np = p.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut keyed: Vec<_> = yseq(&doc, seq)
        .iter()
        .filter_map(|it| format_item(kind, it, &np, p, d))
        .collect();
    keyed.sort();
    Ok(keyed.into_iter().map(|(_, r)| r).collect())
}

fn parse_kind(id: &str) -> Option<(Kind, &str)> {
    match id.split_once(':')? {
        ("cli-subcommand", p) => Some((Kind::Cli, p)),
        ("mcp-tools", p) => Some((Kind::Mcp, p)),
        ("env-vars", p) => Some((Kind::Env, p)),
        _ => None,
    }
}

pub(super) fn try_validate_contract_region(
    root: &Path,
    id: &str,
    f: &str,
    ln: usize,
) -> Option<Result<(), CanonicalAutoSyncError>> {
    if let Some(name) = id.strip_prefix("crate-overview:") {
        return Some(check_crate(root, name, f, ln));
    }
    let (kind, p) = parse_kind(id)?;
    let err = |m| syn_err(f, ln, m);
    let b = p.as_bytes();
    let ok = !b.is_empty()
        && match kind {
            Kind::Cli => {
                matches!(b[0], b'a'..=b'z' | b'0'..=b'9')
                    && b[1..].iter().all(
                        |&c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b' ' | b'_' | b':' | b'-'),
                    )
            }
            Kind::Mcp | Kind::Env => b
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b':' | b'-')),
        };
    if !ok {
        return Some(Err(err(format!("invalid region prefix in `{id}`"))));
    }
    Some(match collect(kind, root, "", p) {
        Ok(r) if r.is_empty() => Err(err(format!("`{id}` matched 0 entries"))),
        Ok(_) => Ok(()),
        Err(m) => Err(err(m)),
    })
}

pub(super) fn try_render_contract_region(
    root: &Path,
    d: &str,
    id: &str,
) -> Option<Result<String, CanonicalAutoSyncError>> {
    if let Some(name) = id.strip_prefix("crate-overview:") {
        return Some(render_crate(root, d, name));
    }
    let (kind, p) = parse_kind(id)?;
    let (reg, _, hdr) = kind_spec(kind);
    let rows = match collect(kind, root, d, p) {
        Ok(r) => r,
        Err(e) => return Some(Err(CanonicalAutoSyncError::Io(e))),
    };
    let mut out = String::from(hdr);
    out.extend(rows.iter().take(CONTRACT_ROW_CAP).map(String::as_str));
    if rows.len() > CONTRACT_ROW_CAP {
        let ep = esc(&p.split_whitespace().collect::<Vec<_>>().join(" "), d);
        let href = rel_link(d, reg);
        out.push_str(&format!("\n_Showing first {CONTRACT_ROW_CAP} of {} entries for `{ep}` (source: [`{reg}`]({href}))._\n", rows.len()));
    }
    Some(Ok(out.trim_end().into()))
}

#[cfg(all(test, unix))]
mod jail_tests {
    use super::*;

    #[test]
    fn load_crate_symbols_and_jailed_canon_reject_external_symlinks() {
        let ns = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("vox-cr-jail-{}-{ns}", std::process::id()));
        let root = base.join("repo");
        let outside = base.join("outside");
        fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(
            root.join("crates/demo/Cargo.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let secret = outside.join("secret.rs");
        fs::write(&secret, "pub fn leaked_secret_sym() {}\n").unwrap();
        std::os::unix::fs::symlink(&secret, root.join("crates/demo/src/lib.rs")).unwrap();

        assert!(jailed_canon(&root, "crates/demo/src/lib.rs").is_err());
        assert!(jailed_canon(&root, "../secret.rs").is_err());
        assert!(load_crate_symbols(&root, "crates/demo/src/lib.rs").is_empty());
        let rendered = render_crate(&root, "docs/src/reference/demo.md", "demo").unwrap();
        assert!(!rendered.contains("leaked_secret_sym"), "{rendered}");
        let _ = fs::remove_dir_all(&base);
    }
}
