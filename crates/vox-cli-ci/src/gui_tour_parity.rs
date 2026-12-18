//! BLAKE3 Merkle provenance and parity gate for Vox Axis auto-tour WebP captures (`CAPTURE-04`).
//!
//! Validates `docs-astro/src/data/tour-manifest.v1.json`,
//! `docs-astro/src/data/cv-before-after.v1.json`, `docs-astro/src/data/carousels.ts`,
//! and all `1280w`/`2560w` Light & Dark `.webp` captures + `axis_hero_tour.webp` against
//! the live GUI source tree using `vox_crypto::secure_hash` (BLAKE3).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use regex::Regex;
use serde_json::{Map, Value, json};
use walkdir::WalkDir;

/// Maximum byte budget for `docs/src/assets/axis/axis_hero_tour.webp` (`1 MiB` at 2560w).
pub const MAX_AXIS_HERO_TOUR_BYTES: u64 = 1_048_576;

/// Maximum Stage-1 compact JSON repair digest token budget (`TOK-04`).
pub const MAX_STAGE1_DIGEST_TOKENS: u64 = 250;

/// Minimum required surface count in `tour-manifest.v1.json`.
pub const MIN_SURFACE_REGISTRY_TOTAL: u64 = 33;

/// Minimum capture date floor (`YYYY-MM-DD`) blocking pre-v11.4 stale Nov 19 captures.
pub const MIN_CAPTURED_AT_DATE: &str = "2026-12-09";

const GUI_SOURCE_DIRS: &[&str] = &[
    "crates/vox-gui/vox_src",
    "crates/vox-gui/ui/src",
    "crates/vox-gui/ui/tokens",
    "crates/vox-gui/ui/public/assets/romanesque",
    "contracts/gui",
];

const GUI_SOURCE_FILES: &[&str] = &["contracts/frontend/surface-ownership.v1.yaml"];

const SKIPPED_NAMES: &[&str] = &["node_modules", "dist", ".DS_Store"];

const TOUR_MANIFEST_REL: &str = "docs-astro/src/data/tour-manifest.v1.json";
const CV_BEFORE_AFTER_REL: &str = "docs-astro/src/data/cv-before-after.v1.json";
const CAROUSELS_TS_REL: &str = "docs-astro/src/data/carousels.ts";
const HERO_TOUR_WEBP_REL: &str = "docs/src/assets/axis/axis_hero_tour.webp";
const HERO_BANNER_WEBP_REL: &str = "docs/src/assets/axis/vox_hero_banner.webp";

/// Minimum pixel width for any Axis screenshot a doc may embed (phase 646).
pub const MIN_DOC_SCREENSHOT_WIDTH: u64 = 2560;
const SURFACE_REGISTRY_TS_REL: &str =
    "crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts";
/// Doc roots scanned for Axis screenshot references (files or directories).
const DOC_REF_ROOTS: &[&str] = &[
    "docs/src",
    "docs-astro/src",
    "README.md",
    "crates/vox-gui/README.md",
];
const DOC_REF_EXTS: &[&str] = &["md", "mdx", "astro", "ts", "tsx"];
/// Filenames under `assets/axis/` that are diagrams, not screenshots (CONTEXT D-04).
const DIAGRAM_NAME_MARKERS: &[&str] = &[
    "architecture",
    "diagram",
    "-arch.",
    "flywheel.webp",
    "studio-formats",
];

/// Every `viewKey` in the generated SURFACE_REGISTRY must have a manifest `surfaces` entry.
fn check_surface_coverage(
    root: &Path,
    obj: &Map<String, Value>,
    declared_slugs: &BTreeSet<&str>,
    violations: &mut Vec<String>,
) {
    let Ok(ts) = fs::read_to_string(root.join(SURFACE_REGISTRY_TS_REL)) else {
        violations.push(format!(
            "missing {SURFACE_REGISTRY_TS_REL} (cannot verify `surfaces` coverage)"
        ));
        return;
    };
    let surfaces = obj.get("surfaces").and_then(Value::as_object);
    let key_re = Regex::new(r"viewKey:\s*'([^']+)'").unwrap();
    for cap in key_re.captures_iter(&ts) {
        let key = &cap[1];
        let Some(entry) = surfaces.and_then(|m| m.get(key)) else {
            violations.push(format!(
                "SURFACE_REGISTRY viewKey `{key}` has no `surfaces` entry in {TOUR_MANIFEST_REL}"
            ));
            continue;
        };
        match entry.get("capture").and_then(Value::as_str) {
            Some("live") => {
                let slug = entry.get("slug").and_then(Value::as_str).unwrap_or("");
                if !declared_slugs.contains(slug) {
                    violations.push(format!(
                        "surface `{key}` is `capture: live` but slug {slug:?} is not in `tour_slides`/`extra_slides`"
                    ));
                }
            }
            Some("skip")
                if entry
                    .get("reason")
                    .and_then(Value::as_str)
                    .is_some_and(|r| !r.is_empty()) => {}
            _ => violations.push(format!(
                "surface `{key}` needs `capture: live` or `capture: skip` with a `reason`"
            )),
        }
    }
}

/// Map a doc reference to its repo-relative path if it is an in-scope Axis screenshot.
fn in_scope_screenshot(reference: &str) -> Option<String> {
    let tail = &reference[reference.find("assets/")?..];
    let (canon, name) = if let Some(rest) = tail.strip_prefix("assets/axis/") {
        (format!("docs/src/assets/axis/{rest}"), rest)
    } else if let Some(rest) = tail.strip_prefix("assets/screens/") {
        (format!("crates/vox-gui/assets/screens/{rest}"), rest)
    } else {
        return None;
    };
    let is_diagram =
        !name.starts_with("hd/") && DIAGRAM_NAME_MARKERS.iter().any(|m| name.contains(m));
    (!is_diagram).then_some(canon)
}

/// Every in-scope Axis screenshot referenced by a doc must be a manifest asset at >= 2560px.
fn check_doc_refs(root: &Path, obj: &Map<String, Value>, violations: &mut Vec<String>) {
    let assets = obj.get("assets").and_then(Value::as_object);
    let aliases = obj.get("aliases").and_then(Value::as_object);
    let ref_re =
        Regex::new(r"assets/(?:axis|screens)/[A-Za-z0-9_./-]+?\.(?:webp|png|jpe?g|gif)").unwrap();
    for rel_root in DOC_REF_ROOTS {
        for entry in WalkDir::new(root.join(rel_root))
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            let ext_ok = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| DOC_REF_EXTS.contains(&e));
            if !entry.file_type().is_file()
                || !ext_ok
                || rel.starts_with("docs/src/archive/")
                || rel.contains(".generated.")
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(path) else {
                continue;
            };
            for (i, line) in text.lines().enumerate() {
                for m in ref_re.find_iter(line) {
                    let Some(canon) = in_scope_screenshot(m.as_str()) else {
                        continue;
                    };
                    let loc = format!("{rel}:{}", i + 1);
                    match assets.and_then(|a| a.get(&canon)) {
                        None => {
                            let hint = aliases
                                .and_then(|a| a.get(&canon))
                                .and_then(Value::as_str)
                                .map(|to| format!(" (legacy alias: repoint to `{to}`)"))
                                .unwrap_or_default();
                            violations
                                .push(format!("{loc}: `{canon}` not in manifest `assets`{hint}"));
                        }
                        Some(meta) => {
                            let w = meta.get("width").and_then(Value::as_u64).unwrap_or(0);
                            if w < MIN_DOC_SCREENSHOT_WIDTH {
                                violations.push(format!(
                                    "{loc}: `{canon}` is {w}px, narrower than {MIN_DOC_SCREENSHOT_WIDTH}px"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One deterministic entry in the GUI source Merkle manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSourceEntry {
    pub rel_path: String,
    pub byte_len: u64,
    pub file_blake3: String,
}

/// Entrypoint for `vox ci gui-tour-parity`.
///
/// Defaults to `--check` when `write_fingerprint` is `false`. If both
/// `--write-fingerprint` and `--check` are passed, writes the fingerprint first
/// and then runs full validation.
pub fn run(root: &Path, check: bool, write_fingerprint: bool) -> Result<()> {
    if write_fingerprint {
        let digest = write_fingerprint_in(root)?;
        println!(
            "gui-tour-parity --write-fingerprint OK (gui_source_blake3={})",
            &digest[..12.min(digest.len())]
        );
        if check {
            check_in(root)?;
            println!("gui-tour-parity --check OK");
        }
        return Ok(());
    }
    check_in(root)?;
    println!("gui-tour-parity --check OK");
    Ok(())
}

fn should_skip_component(name: &str) -> bool {
    SKIPPED_NAMES.contains(&name)
}

fn to_repo_rel_forward_slash(root: &Path, path: &Path) -> Result<String> {
    let rel = path
        .strip_prefix(root)
        .with_context(|| format!("strip root {} from {}", root.display(), path.display()))?;
    let mut parts = Vec::new();
    for comp in rel.components() {
        let s = comp
            .as_os_str()
            .to_str()
            .ok_or_else(|| anyhow!("non-UTF-8 path under GUI tree: {}", path.display()))?;
        parts.push(s);
    }
    Ok(parts.join("/"))
}

fn blake3_hex(bytes: &[u8]) -> String {
    vox_crypto::hex_encode(&vox_crypto::secure_hash(bytes))
}

/// Compute the canonical BLAKE3 Merkle digest over sorted `(repo_rel_path, byte_len, file_blake3)`
/// tuples across all Vox Axis GUI source roots and contracts.
pub fn compute_gui_source_merkle_blake3(root: &Path) -> Result<(String, Vec<GuiSourceEntry>)> {
    let mut by_rel: BTreeMap<String, GuiSourceEntry> = BTreeMap::new();

    for dir_rel in GUI_SOURCE_DIRS {
        let dir_abs = root.join(dir_rel);
        if !dir_abs.exists() {
            continue;
        }
        let walker = WalkDir::new(&dir_abs).follow_links(false).into_iter();
        for entry in walker.filter_entry(|e| {
            e.file_name()
                .to_str()
                .map(|name| !should_skip_component(name))
                .unwrap_or(false)
        }) {
            let entry =
                entry.with_context(|| format!("walk GUI source dir {}", dir_abs.display()))?;
            if !entry.file_type().is_file() {
                continue;
            }
            let abs = entry.path();
            let rel_path = to_repo_rel_forward_slash(root, abs)?;
            let bytes = fs::read(abs).with_context(|| format!("read {}", abs.display()))?;
            let file_blake3 = blake3_hex(&bytes);
            by_rel.insert(
                rel_path.clone(),
                GuiSourceEntry {
                    rel_path,
                    byte_len: bytes.len() as u64,
                    file_blake3,
                },
            );
        }
    }

    for file_rel in GUI_SOURCE_FILES {
        let abs = root.join(file_rel);
        if !abs.is_file() {
            continue;
        }
        let rel_path = to_repo_rel_forward_slash(root, &abs)?;
        let bytes = fs::read(&abs).with_context(|| format!("read {}", abs.display()))?;
        let file_blake3 = blake3_hex(&bytes);
        by_rel.insert(
            rel_path.clone(),
            GuiSourceEntry {
                rel_path,
                byte_len: bytes.len() as u64,
                file_blake3,
            },
        );
    }

    if by_rel.is_empty() {
        bail!(
            "gui-tour-parity: found zero GUI source files under {} (expected crates/vox-gui/** and contracts/gui/**)",
            root.display()
        );
    }

    let entries: Vec<GuiSourceEntry> = by_rel.into_values().collect();
    let mut merkle_buf = Vec::with_capacity(entries.len() * 128 + 32);
    merkle_buf.extend_from_slice(b"vox-gui-tour-merkle-v1\n");
    for e in &entries {
        merkle_buf.extend_from_slice(e.rel_path.as_bytes());
        merkle_buf.push(0);
        merkle_buf.extend_from_slice(e.byte_len.to_string().as_bytes());
        merkle_buf.push(0);
        merkle_buf.extend_from_slice(e.file_blake3.as_bytes());
        merkle_buf.push(b'\n');
    }

    let root_blake3 = blake3_hex(&merkle_buf);
    Ok((root_blake3, entries))
}

fn is_valid_slide_slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn parse_string_list(val: Option<&Value>, field_name: &str, required: bool) -> Result<Vec<String>> {
    let Some(v) = val else {
        if required {
            bail!("missing required array `{field_name}` in {TOUR_MANIFEST_REL}");
        }
        return Ok(Vec::new());
    };
    let arr = v
        .as_array()
        .ok_or_else(|| anyhow!("`{field_name}` in {TOUR_MANIFEST_REL} must be a JSON array"))?;
    if required && arr.is_empty() {
        bail!("`{field_name}` in {TOUR_MANIFEST_REL} must not be empty");
    }
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let s = item
            .as_str()
            .map(str::trim)
            .filter(|s| is_valid_slide_slug(s))
            .ok_or_else(|| {
                anyhow!("`{field_name}[{idx}]` in {TOUR_MANIFEST_REL} must match `^[a-z0-9-]+$`")
            })?;
        out.push(s.to_string());
    }
    Ok(out)
}

fn expected_hd_asset_rel_paths(
    tour_slides: &[String],
    extra_slides: &[String],
    single_theme_slides: &[String],
) -> Vec<String> {
    let mut slugs = Vec::new();
    let mut seen = BTreeSet::new();
    for slug in tour_slides
        .iter()
        .chain(extra_slides.iter())
        .map(String::as_str)
        .chain(["cv-flywheel-before", "cv-flywheel-after"])
    {
        if seen.insert(slug.to_string()) {
            slugs.push(slug.to_string());
        }
    }

    let mut paths = Vec::with_capacity(slugs.len() * 4);
    for slug in slugs {
        for theme in ["light", "dark"] {
            for width in [1280u32, 2560u32] {
                paths.push(format!(
                    "docs/src/assets/axis/hd/{slug}-{theme}-{width}.webp"
                ));
            }
        }
    }
    // Single-theme captures (e.g. `theme-travertine`): `{slug}-{width}.webp`, no light/dark pair.
    for slug in single_theme_slides {
        for width in [1280u32, 2560u32] {
            paths.push(format!("docs/src/assets/axis/hd/{slug}-{width}.webp"));
        }
    }
    paths
}

/// Recompute and write `gui_source_blake3`, `gui_source_file_count`,
/// and per-asset `blake3` & `bytes` inside `assets` in `docs-astro/src/data/tour-manifest.v1.json`.
pub fn write_fingerprint_in(root: &Path) -> Result<String> {
    let manifest_path = root.join(TOUR_MANIFEST_REL);
    let raw = fs::read_to_string(&manifest_path)
        .with_context(|| format!("read {}", manifest_path.display()))?;
    let mut doc: Value = serde_json::from_str(&raw)
        .with_context(|| format!("parse JSON in {}", manifest_path.display()))?;
    let obj = doc
        .as_object_mut()
        .ok_or_else(|| anyhow!("{TOUR_MANIFEST_REL} root must be a JSON object"))?;

    let (tree_blake3, entries) = compute_gui_source_merkle_blake3(root)?;
    let tour_slides = parse_string_list(obj.get("tour_slides"), "tour_slides", true)?;
    let extra_slides = parse_string_list(obj.get("extra_slides"), "extra_slides", false)?;

    let single_theme_slides =
        parse_string_list(obj.get("single_theme_slides"), "single_theme_slides", false)?;
    let mut required_assets =
        expected_hd_asset_rel_paths(&tour_slides, &extra_slides, &single_theme_slides);
    required_assets.push(HERO_TOUR_WEBP_REL.to_string());
    if root.join(HERO_BANNER_WEBP_REL).is_file() {
        required_assets.push(HERO_BANNER_WEBP_REL.to_string());
    }

    let mut existing_assets: Map<String, Value> = obj
        .remove("assets")
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();

    // Populate `sorted_assets` strictly from canonical `required_assets` confined under
    // `docs/src/assets/axis/*.webp` (never hashing arbitrary pre-existing keys, and pruning orphans).
    let mut sorted_assets = Map::new();
    let mut sorted_required = required_assets;
    sorted_required.sort();
    sorted_required.dedup();
    let axis_prefix = root.join("docs/src/assets/axis");
    let canonical_axis_prefix = fs::canonicalize(&axis_prefix).ok();

    for rel_path in &sorted_required {
        if !rel_path.starts_with("docs/src/assets/axis/")
            || !rel_path.ends_with(".webp")
            || Path::new(rel_path)
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            bail!("gui-tour-parity --write-fingerprint: disallowed asset path `{rel_path}`");
        }
        let abs = root.join(rel_path);
        if !abs.is_file() {
            bail!(
                "gui-tour-parity --write-fingerprint: missing required capture asset {}",
                rel_path
            );
        }
        if let (Some(canon_prefix), Ok(canon_abs)) =
            (&canonical_axis_prefix, fs::canonicalize(&abs))
            && !canon_abs.starts_with(canon_prefix)
        {
            bail!(
                "gui-tour-parity --write-fingerprint: asset `{rel_path}` escapes `docs/src/assets/axis`"
            );
        }
        let bytes = fs::read(&abs).with_context(|| format!("read {}", abs.display()))?;
        let digest = blake3_hex(&bytes);
        let len = bytes.len() as u64;
        let mut meta = match existing_assets.remove(rel_path) {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        };
        meta.insert("blake3".to_string(), Value::String(digest));
        meta.insert("bytes".to_string(), json!(len));
        sorted_assets.insert(rel_path.clone(), Value::Object(meta));
    }

    obj.remove("gui_source_sha256");
    obj.insert(
        "gui_source_blake3".to_string(),
        Value::String(tree_blake3.clone()),
    );
    obj.insert("gui_source_file_count".to_string(), json!(entries.len()));
    if !obj.contains_key("captured_at") {
        obj.insert(
            "captured_at".to_string(),
            Value::String(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
        );
    }
    obj.insert("assets".to_string(), Value::Object(sorted_assets));

    let mut serialized = serde_json::to_string_pretty(&doc)?;
    serialized.push('\n');
    fs::write(&manifest_path, serialized)
        .with_context(|| format!("write {}", manifest_path.display()))?;

    Ok(tree_blake3)
}

fn strip_ts_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.char_indices().peekable();
    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;

    while let Some((_, c)) = chars.next() {
        if in_single {
            out.push(c);
            if c == '\\' {
                if let Some((_, esc)) = chars.next() {
                    out.push(esc);
                }
                continue;
            }
            if c == '\'' {
                in_single = false;
            }
        } else if in_double {
            out.push(c);
            if c == '\\' {
                if let Some((_, esc)) = chars.next() {
                    out.push(esc);
                }
                continue;
            }
            if c == '"' {
                in_double = false;
            }
        } else if in_backtick {
            out.push(c);
            if c == '\\' {
                if let Some((_, esc)) = chars.next() {
                    out.push(esc);
                }
                continue;
            }
            if c == '`' {
                in_backtick = false;
            }
        } else if c == '/' && chars.peek().is_some_and(|(_, n)| *n == '/') {
            let _ = chars.next();
            for (_, lc) in chars.by_ref() {
                if lc == '\n' {
                    out.push('\n');
                    break;
                }
            }
        } else if c == '/' && chars.peek().is_some_and(|(_, n)| *n == '*') {
            let _ = chars.next();
            while let Some((_, bc)) = chars.next() {
                if bc == '\n' {
                    out.push('\n');
                } else if bc == '*' && chars.peek().is_some_and(|(_, n)| *n == '/') {
                    let _ = chars.next();
                    break;
                }
            }
        } else {
            if c == '\'' {
                in_single = true;
            } else if c == '"' {
                in_double = true;
            } else if c == '`' {
                in_backtick = true;
            }
            out.push(c);
        }
    }
    out
}

/// Extract all `image: { base: '...' }` capture base slugs from `carousels.ts`.
pub fn extract_carousel_image_bases(carousels_ts: &str) -> Result<Vec<String>> {
    let cleaned = strip_ts_comments(carousels_ts);
    let re = Regex::new(r#"image\s*:\s*\{[^}]*?\bbase\s*:\s*['"]([^'"]+)['"]"#)
        .expect("valid carousel image.base regex");
    let mut bases = Vec::new();
    for cap in re.captures_iter(&cleaned) {
        if let Some(m) = cap.get(1) {
            let slug = m.as_str().trim();
            if !slug.is_empty() {
                bases.push(slug.to_string());
            }
        }
    }
    Ok(bases)
}

fn validate_asset_against_manifest(
    rel_path: &str,
    actual_bytes: &[u8],
    assets_map: Option<&Map<String, Value>>,
    violations: &mut Vec<String>,
) {
    let Some(map) = assets_map.filter(|m| !m.is_empty()) else {
        violations.push(format!(
            "missing or empty `assets` map in {TOUR_MANIFEST_REL} (cannot verify `{rel_path}` BLAKE3)"
        ));
        return;
    };
    let entry = map.get(rel_path).or_else(|| {
        rel_path
            .strip_prefix("docs/src/")
            .and_then(|short| map.get(short))
    });
    let Some(entry_val) = entry else {
        violations.push(format!(
            "missing `assets[\"{rel_path}\"]` entry in {TOUR_MANIFEST_REL}"
        ));
        return;
    };
    let expected_blake3 = entry_val
        .get("blake3")
        .and_then(Value::as_str)
        .unwrap_or("");
    if expected_blake3.is_empty() {
        violations.push(format!(
            "`assets[\"{rel_path}\"].blake3` is missing or empty in {TOUR_MANIFEST_REL}"
        ));
        return;
    }
    let actual_blake3 = blake3_hex(actual_bytes);
    if actual_blake3 != expected_blake3 {
        violations.push(format!(
            "asset BLAKE3 drift for `{rel_path}`: manifest={expected_blake3}, disk={actual_blake3}"
        ));
    }
    if let Some(expected_bytes) = entry_val.get("bytes").and_then(Value::as_u64) {
        let actual_len = actual_bytes.len() as u64;
        if actual_len != expected_bytes {
            violations.push(format!(
                "asset byte-length drift for `{rel_path}`: manifest={expected_bytes}, disk={actual_len}"
            ));
        }
    }
}

/// Validate `tour-manifest.v1.json`, `cv-before-after.v1.json`, `carousels.ts`,
/// and all `.webp` captures under `root`. Fails closed on any drift or budget breach.
pub fn check_in(root: &Path) -> Result<()> {
    let manifest_path = root.join(TOUR_MANIFEST_REL);
    let manifest_raw = fs::read_to_string(&manifest_path)
        .with_context(|| format!("read {}", manifest_path.display()))?;
    let manifest: Value = serde_json::from_str(&manifest_raw)
        .with_context(|| format!("parse JSON in {}", manifest_path.display()))?;
    let obj = manifest
        .as_object()
        .ok_or_else(|| anyhow!("{TOUR_MANIFEST_REL} root must be a JSON object"))?;

    let mut violations: Vec<String> = Vec::new();

    // 1. BLAKE3 GUI source tree Merkle match (legacy `gui_source_sha256` rejected)
    if obj.contains_key("gui_source_sha256") {
        violations.push(format!(
            "legacy `gui_source_sha256` field must not appear in {TOUR_MANIFEST_REL}; use `gui_source_blake3` exclusively"
        ));
    }
    let (computed_blake3, _entries) = compute_gui_source_merkle_blake3(root)?;
    match obj
        .get("gui_source_blake3")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        Some(manifest_blake3) => {
            if manifest_blake3 != computed_blake3 {
                violations.push(format!(
                    "`gui_source_blake3` drift in {TOUR_MANIFEST_REL}: manifest={manifest_blake3}, computed={computed_blake3}"
                ));
            }
        }
        None => {
            violations.push(format!(
                "missing or empty `gui_source_blake3` in {TOUR_MANIFEST_REL} (computed={computed_blake3})"
            ));
        }
    }

    // 2. surface_registry_total >= 33
    let surface_total = obj
        .get("surface_registry_total")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if surface_total < MIN_SURFACE_REGISTRY_TOTAL {
        violations.push(format!(
            "`surface_registry_total` in {TOUR_MANIFEST_REL} is {surface_total} (< {MIN_SURFACE_REGISTRY_TOTAL})"
        ));
    }

    // 3. captured_at >= "2026-12-09"
    match obj
        .get("captured_at")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(captured_at) => {
            let date_prefix = captured_at.get(..10).unwrap_or("");
            let valid_iso_date = date_prefix.len() == 10
                && date_prefix.as_bytes()[4] == b'-'
                && date_prefix.as_bytes()[7] == b'-'
                && date_prefix
                    .bytes()
                    .enumerate()
                    .all(|(idx, b)| idx == 4 || idx == 7 || b.is_ascii_digit());
            if !valid_iso_date || date_prefix < MIN_CAPTURED_AT_DATE {
                violations.push(format!(
                    "`captured_at` in {TOUR_MANIFEST_REL} is {captured_at:?} (must be ISO-8601 >= {MIN_CAPTURED_AT_DATE})"
                ));
            }
        }
        None => {
            violations.push(format!(
                "missing `captured_at` in {TOUR_MANIFEST_REL} (must be >= {MIN_CAPTURED_AT_DATE})"
            ));
        }
    }

    // 4. HD WebP matrix + optional per-asset BLAKE3 verification
    let tour_slides = parse_string_list(obj.get("tour_slides"), "tour_slides", true)?;
    let extra_slides = parse_string_list(obj.get("extra_slides"), "extra_slides", false)?;
    let assets_map = obj.get("assets").and_then(Value::as_object);

    let single_theme_slides =
        parse_string_list(obj.get("single_theme_slides"), "single_theme_slides", false)?;
    for rel_path in expected_hd_asset_rel_paths(&tour_slides, &extra_slides, &single_theme_slides) {
        let abs = root.join(&rel_path);
        match fs::read(&abs) {
            Ok(bytes) => {
                if bytes.is_empty() {
                    violations.push(format!("empty 0-byte WebP capture: {rel_path}"));
                } else {
                    validate_asset_against_manifest(&rel_path, &bytes, assets_map, &mut violations);
                }
            }
            Err(_) => {
                violations.push(format!("missing required WebP capture: {rel_path}"));
            }
        }
    }

    // 5. Animated hero tour WebP exists, <= MAX_AXIS_HERO_TOUR_BYTES, and matches manifest BLAKE3
    let hero_abs = root.join(HERO_TOUR_WEBP_REL);
    match fs::read(&hero_abs) {
        Ok(bytes) => {
            let len = bytes.len() as u64;
            if len == 0 {
                violations.push(format!("empty 0-byte hero tour WebP: {HERO_TOUR_WEBP_REL}"));
            } else if len > MAX_AXIS_HERO_TOUR_BYTES {
                violations.push(format!(
                    "`{HERO_TOUR_WEBP_REL}` is {len} bytes (> {MAX_AXIS_HERO_TOUR_BYTES} budget)"
                ));
            }
            validate_asset_against_manifest(
                HERO_TOUR_WEBP_REL,
                &bytes,
                assets_map,
                &mut violations,
            );
            let gui_hero_mirror = root.join("crates/vox-gui/assets/tours/axis_hero_tour.webp");
            if gui_hero_mirror.is_file()
                && let Ok(mirror_bytes) = fs::read(&gui_hero_mirror)
                && blake3_hex(&mirror_bytes) != blake3_hex(&bytes)
            {
                violations.push(
                    "`crates/vox-gui/assets/tours/axis_hero_tour.webp` drifted from `docs/src/assets/axis/axis_hero_tour.webp`"
                        .to_string(),
                );
            }
        }
        Err(_) => {
            violations.push(format!("missing hero tour WebP: {HERO_TOUR_WEBP_REL}"));
        }
    }

    // 5b. 2560 hero banner (when present) matches its manifest BLAKE3
    if let Ok(bytes) = fs::read(root.join(HERO_BANNER_WEBP_REL)) {
        validate_asset_against_manifest(HERO_BANNER_WEBP_REL, &bytes, assets_map, &mut violations);
    }

    if let Some(map) = assets_map {
        for key in map.keys() {
            if !key.starts_with("docs/src/assets/axis/")
                || !key.ends_with(".webp")
                || Path::new(key)
                    .components()
                    .any(|c| !matches!(c, std::path::Component::Normal(_)))
            {
                violations.push(format!(
                    "disallowed or unconfined asset key `{key}` in {TOUR_MANIFEST_REL}"
                ));
            }
        }
    }

    // 6. cv-before-after.v1.json budgets (`stage1_digest_tokens <= 250`, `after.axe_violations == 0`, confined WebP URLs)
    let cv_url_re =
        Regex::new(r"^/assets/axis/hd/[a-z0-9-]+-(light|dark)-(1280|2560)\.webp$").unwrap();
    let cv_path = root.join(CV_BEFORE_AFTER_REL);
    match fs::read_to_string(&cv_path) {
        Ok(cv_raw) => match serde_json::from_str::<Value>(&cv_raw) {
            Ok(cv_doc) => {
                match cv_doc.get("stage1_digest_tokens").and_then(Value::as_u64) {
                    Some(tokens) if tokens <= MAX_STAGE1_DIGEST_TOKENS => {}
                    Some(tokens) => violations.push(format!(
                        "`stage1_digest_tokens` in {CV_BEFORE_AFTER_REL} is {tokens} (> {MAX_STAGE1_DIGEST_TOKENS} budget)"
                    )),
                    None => violations.push(format!(
                        "missing integer `stage1_digest_tokens` in {CV_BEFORE_AFTER_REL}"
                    )),
                }
                match cv_doc
                    .get("after")
                    .and_then(|a| a.get("axe_violations"))
                    .and_then(Value::as_u64)
                {
                    Some(0) => {}
                    Some(v) => violations.push(format!(
                        "`after.axe_violations` in {CV_BEFORE_AFTER_REL} is {v} (must be 0)"
                    )),
                    None => violations.push(format!(
                        "missing integer `after.axe_violations` in {CV_BEFORE_AFTER_REL}"
                    )),
                }
                for phase in ["before", "after"] {
                    for slot in ["light_1280", "light_2560", "dark_1280", "dark_2560"] {
                        if let Some(url_val) = cv_doc.get(phase).and_then(|p| p.get(slot)) {
                            let ok = url_val.as_str().is_some_and(|u| cv_url_re.is_match(u));
                            if !ok {
                                violations.push(format!(
                                    "`{phase}.{slot}` in {CV_BEFORE_AFTER_REL} must match `^/assets/axis/hd/[a-z0-9-]+-(light|dark)-(1280|2560)\\.webp$`"
                                ));
                            }
                        }
                    }
                }
            }
            Err(e) => violations.push(format!("invalid JSON in {CV_BEFORE_AFTER_REL}: {e}")),
        },
        Err(_) => violations.push(format!("missing {CV_BEFORE_AFTER_REL}")),
    }

    // 7. Every `image.base` in `docs-astro/src/data/carousels.ts` appears in `tour_slides` or `extra_slides`
    let carousels_path = root.join(CAROUSELS_TS_REL);
    match fs::read_to_string(&carousels_path) {
        Ok(carousels_ts) => {
            let bases = extract_carousel_image_bases(&carousels_ts)?;
            if bases.is_empty() {
                violations.push(format!(
                    "found zero `image.base` entries in {CAROUSELS_TS_REL}"
                ));
            }
            let declared: BTreeSet<&str> = tour_slides
                .iter()
                .chain(extra_slides.iter())
                .map(String::as_str)
                .collect();
            for base in bases {
                if !declared.contains(base.as_str()) {
                    violations.push(format!(
                        "`image.base` {base:?} in {CAROUSELS_TS_REL} is missing from `tour_slides` / `extra_slides` in {TOUR_MANIFEST_REL}"
                    ));
                }
            }
        }
        Err(_) => violations.push(format!("missing {CAROUSELS_TS_REL}")),
    }

    // 8. Phase 646: registry coverage + doc references (>= 2560px, in manifest)
    let declared_slugs: BTreeSet<&str> = tour_slides
        .iter()
        .chain(extra_slides.iter())
        .map(String::as_str)
        .collect();
    check_surface_coverage(root, obj, &declared_slugs, &mut violations);
    check_doc_refs(root, obj, &mut violations);

    if !violations.is_empty() {
        bail!(
            "gui-tour-parity failed with {} violation(s):\n  - {}\nRemediation: run `vox run scripts/docs/refresh-axis-tour.vox` (or `vox ci gui-tour-parity --write-fingerprint` after encoding).",
            violations.len(),
            violations.join("\n  - ")
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write_file_p(root: &Path, rel: &str, bytes: &[u8]) {
        let abs = root.join(rel);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(abs, bytes).unwrap();
    }

    fn seed_valid_workspace() -> TempDir {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        // Seed all 6 GUI source roots/files + ignored noise files (`node_modules`, `dist`, `.DS_Store`)
        write_file_p(
            root,
            "crates/vox-gui/vox_src/HarnessHealthView.vox",
            b"component HarnessHealthVuvDeck() { <div /> }\n",
        );
        write_file_p(
            root,
            "crates/vox-gui/ui/src/App.tsx",
            b"export function App() { return null; }\n",
        );
        write_file_p(
            root,
            "crates/vox-gui/ui/tokens/semantic.json",
            b"{\"bg\":\"#f6f1e7\"}\n",
        );
        write_file_p(
            root,
            "crates/vox-gui/ui/public/assets/romanesque/plate-carrara.webp",
            b"RIFF____WEBPVP8 ",
        );
        write_file_p(
            root,
            "contracts/gui/surface-registry.v1.yaml",
            b"schema_version: 1\n",
        );
        write_file_p(
            root,
            "contracts/frontend/surface-ownership.v1.yaml",
            b"schema_version: 1\n",
        );
        // Ignored noise that must never alter the Merkle hash
        write_file_p(
            root,
            "crates/vox-gui/ui/src/node_modules/pkg/index.js",
            b"ignored",
        );
        write_file_p(root, "crates/vox-gui/ui/src/dist/bundle.js", b"ignored");
        write_file_p(root, "crates/vox-gui/ui/src/.DS_Store", b"ignored");

        let tour_slides = ["urbs-civilization", "harness-health"];
        let extra_slides = ["vox-search", "scientia"];
        for slug in tour_slides
            .iter()
            .chain(extra_slides.iter())
            .chain(["cv-flywheel-before", "cv-flywheel-after"].iter())
        {
            for theme in ["light", "dark"] {
                for w in [1280, 2560] {
                    let rel = format!("docs/src/assets/axis/hd/{slug}-{theme}-{w}.webp");
                    let payload = format!("RIFF-WEBP-{slug}-{theme}-{w}");
                    write_file_p(root, &rel, payload.as_bytes());
                }
            }
        }
        write_file_p(root, HERO_TOUR_WEBP_REL, &vec![b'W'; 120_000]);

        let manifest = json!({
            "schema_version": 2,
            "captured_at": "2026-12-09T12:00:00Z",
            "surface_registry_total": 33,
            "tour_slides": tour_slides,
            "extra_slides": extra_slides,
            "surfaces": {
                "gamify": { "capture": "live", "slug": "urbs-civilization" },
                "harness-health": { "capture": "live", "slug": "harness-health" },
                "vox-search": { "capture": "live", "slug": "vox-search" },
                "scientia": { "capture": "live", "slug": "scientia" },
            },
            "aliases": {
                "docs/src/assets/axis/old-arcane.webp":
                    "docs/src/assets/axis/hd/vox-search-light-2560.webp",
            },
        });
        write_file_p(
            root,
            SURFACE_REGISTRY_TS_REL,
            b"export const SURFACE_REGISTRY = [\n  { viewKey: 'gamify', tier: 'live_backend' },\n  { viewKey: 'harness-health', tier: 'live_backend' },\n  { viewKey: 'vox-search', tier: 'live_backend' },\n  { viewKey: 'scientia', tier: 'live_backend' },\n  { viewKey: null, tier: 'none' },\n];\n",
        );
        write_file_p(
            root,
            TOUR_MANIFEST_REL,
            serde_json::to_string_pretty(&manifest).unwrap().as_bytes(),
        );

        let cv = json!({
            "schema_version": 1,
            "stage1_digest_tokens": 94,
            "stage1_token_budget": 250,
            "before": { "axe_violations": 4 },
            "after": { "axe_violations": 0 }
        });
        write_file_p(
            root,
            CV_BEFORE_AFTER_REL,
            serde_json::to_string_pretty(&cv).unwrap().as_bytes(),
        );

        let carousels = r#"
// Comment mentioning image: { base: 'not-real', alt: 'ignored' }
export interface CarouselSlide {
  image?: { base: string; alt: string };
}
export const guiTour = [
  { id: '1', image: { base: 'urbs-civilization', alt: 'Urbs' } },
  { id: '2', image: { base: "harness-health", alt: "Harness" } },
];
export const subsystems = [
  { id: 'k', image: { base: 'vox-search', alt: 'Search' } },
  { id: 's', image: { base: 'scientia', alt: 'Scientia' } },
];
"#;
        write_file_p(root, CAROUSELS_TS_REL, carousels.as_bytes());

        write_fingerprint_in(root).expect("initial write-fingerprint must succeed");
        // `write_fingerprint_in` records bytes + blake3 only; widths come from the encoder.
        let manifest_path = root.join(TOUR_MANIFEST_REL);
        let mut doc: Value =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        for (key, meta) in doc["assets"].as_object_mut().unwrap() {
            let w = if key.ends_with("-2560.webp") {
                2560
            } else {
                1280
            };
            meta["width"] = json!(w);
        }
        fs::write(&manifest_path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
        tmp
    }

    fn doc_check(root: &Path, doc_body: &str) -> String {
        write_file_p(root, "docs/src/tutorials/t.md", doc_body.as_bytes());
        check_in(root)
            .map(|()| String::new())
            .unwrap_or_else(|e| e.to_string())
    }

    #[test]
    fn doc_ref_to_2560_manifest_asset_passes() {
        let tmp = seed_valid_workspace();
        let err = doc_check(
            tmp.path(),
            "![x](/assets/axis/hd/vox-search-dark-2560.webp)\n",
        );
        assert_eq!(err, "", "2560 manifest asset must pass");
    }

    #[test]
    fn doc_ref_narrower_than_2560_fails() {
        let tmp = seed_valid_workspace();
        let err = doc_check(
            tmp.path(),
            "![x](/assets/axis/hd/vox-search-dark-1280.webp)\n",
        );
        assert!(err.contains("narrower than 2560"), "got: {err}");
    }

    #[test]
    fn doc_ref_not_in_manifest_fails() {
        let tmp = seed_valid_workspace();
        let err = doc_check(tmp.path(), "![x](../assets/axis/nope.webp)\n");
        assert!(err.contains("not in manifest"), "got: {err}");
    }

    #[test]
    fn doc_ref_to_legacy_alias_fails_with_repoint_hint() {
        let tmp = seed_valid_workspace();
        let err = doc_check(tmp.path(), "![x](/assets/axis/old-arcane.webp)\n");
        assert!(err.contains("legacy alias"), "got: {err}");
        assert!(err.contains("vox-search-light-2560"), "got: {err}");
    }

    #[test]
    fn out_of_scope_rasters_are_ignored() {
        let tmp = seed_valid_workspace();
        let body =
            "![d](/assets/diagrams/foo.webp) ![a](/assets/axis/axis_dual_mode_architecture.webp)\n";
        assert_eq!(doc_check(tmp.path(), body), "");
    }

    #[test]
    fn registry_view_key_missing_from_surfaces_fails() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(
            root,
            SURFACE_REGISTRY_TS_REL,
            b"export const R = [{ viewKey: 'brand-new-view', tier: 'live_backend' }];\n",
        );
        let err = check_in(root).unwrap_err().to_string();
        assert!(err.contains("brand-new-view"), "got: {err}");
    }

    #[test]
    fn write_fingerprint_then_check_passes_and_ignores_excluded_noise() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        check_in(root).expect("freshly fingerprinted workspace must pass --check");

        let (digest_before, entries) = compute_gui_source_merkle_blake3(root).unwrap();
        assert_eq!(
            entries.len(),
            7,
            "node_modules, dist, and .DS_Store must be excluded"
        );

        // Mutating excluded files must keep `--check` green with identical Merkle root.
        write_file_p(root, "crates/vox-gui/ui/src/.DS_Store", b"changed-ds-store");
        write_file_p(
            root,
            "crates/vox-gui/ui/src/node_modules/pkg/index.js",
            b"changed-nm",
        );
        let (digest_after, _) = compute_gui_source_merkle_blake3(root).unwrap();
        assert_eq!(digest_before, digest_after);
        check_in(root).expect("excluded noise mutation must not break --check");
    }

    #[test]
    fn single_theme_slides_are_kept_hashed_and_verified() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        let rels = [
            "docs/src/assets/axis/hd/theme-travertine-1280.webp",
            "docs/src/assets/axis/hd/theme-travertine-2560.webp",
        ];
        for rel in rels {
            write_file_p(root, rel, rel.as_bytes());
        }
        let manifest_path = root.join(TOUR_MANIFEST_REL);
        let mut doc: Value =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        doc["single_theme_slides"] = json!(["theme-travertine"]);
        fs::write(&manifest_path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();

        write_fingerprint_in(root).expect("write-fingerprint must keep single-theme assets");
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        for rel in rels {
            assert!(doc["assets"].get(rel).is_some(), "pruned {rel}");
        }
        // Widths are recorded by the encoder; the seeded paired assets carry them, so restore.
        let mut doc = doc;
        for (key, meta) in doc["assets"].as_object_mut().unwrap() {
            meta["width"] = json!(if key.ends_with("-2560.webp") {
                2560
            } else {
                1280
            });
        }
        fs::write(&manifest_path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
        check_in(root).expect("single-theme assets must pass --check");

        write_file_p(root, rels[1], b"TAMPERED");
        let err = check_in(root)
            .expect_err("tampered single-theme asset")
            .to_string();
        assert!(err.contains("asset BLAKE3 drift"), "got: {err}");

        fs::remove_file(root.join(rels[1])).unwrap();
        let err = check_in(root)
            .expect_err("missing single-theme asset")
            .to_string();
        assert!(err.contains("missing required WebP capture"), "got: {err}");
    }

    #[test]
    fn mutated_gui_source_file_fails_closed() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(
            root,
            "crates/vox-gui/vox_src/HarnessHealthView.vox",
            b"component HarnessHealthVuvDeck() { <span>mutated</span> }\n",
        );
        let err = check_in(root)
            .expect_err("mutated .vox GUI source must fail closed")
            .to_string();
        assert!(
            err.contains("gui_source_blake3"),
            "expected gui_source_blake3 drift error, got: {err}"
        );
    }

    #[test]
    fn missing_or_tampered_webp_fails_closed() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();

        // 1. Tamper bytes of an existing HD WebP (triggers per-asset BLAKE3 mismatch)
        let target_rel = "docs/src/assets/axis/hd/urbs-civilization-dark-2560.webp";
        write_file_p(root, target_rel, b"TAMPERED-WEBP-BYTES");
        let tamper_err = check_in(root)
            .expect_err("tampered WebP bytes must fail per-asset blake3 check")
            .to_string();
        assert!(
            tamper_err.contains("asset BLAKE3 drift"),
            "expected per-asset BLAKE3 drift error, got: {tamper_err}"
        );

        // 2. Truncate to 0 bytes (simulates missing/corrupt capture without deleting paths)
        write_file_p(root, target_rel, b"");
        let empty_err = check_in(root)
            .expect_err("empty WebP capture must fail closed")
            .to_string();
        assert!(
            empty_err.contains("empty 0-byte WebP capture"),
            "expected empty capture error, got: {empty_err}"
        );

        // 3. Test missing `.webp` on a workspace lacking one required variant
        let tmp_missing = TempDir::new().unwrap();
        let mroot = tmp_missing.path();
        write_file_p(mroot, "crates/vox-gui/vox_src/A.vox", b"fn a() {}\n");
        let (blake3, _) = compute_gui_source_merkle_blake3(mroot).unwrap();
        write_file_p(
            mroot,
            TOUR_MANIFEST_REL,
            serde_json::to_string_pretty(&json!({
                "gui_source_blake3": blake3,
                "captured_at": "2026-12-09T12:00:00Z",
                "surface_registry_total": 33,
                "tour_slides": ["urbs-civilization"],
            }))
            .unwrap()
            .as_bytes(),
        );
        write_file_p(mroot, HERO_TOUR_WEBP_REL, b"RIFF-HERO");
        write_file_p(
            mroot,
            CV_BEFORE_AFTER_REL,
            b"{\"stage1_digest_tokens\": 80, \"after\": {\"axe_violations\": 0}}",
        );
        write_file_p(
            mroot,
            CAROUSELS_TS_REL,
            b"export const x = [{ image: { base: 'urbs-civilization', alt: 'x' } }];",
        );
        let missing_err = check_in(mroot)
            .expect_err("missing .webp capture must fail closed")
            .to_string();
        assert!(
            missing_err.contains("missing required WebP capture"),
            "expected missing WebP error, got: {missing_err}"
        );
    }

    #[test]
    fn oversized_axis_hero_tour_webp_fails_closed() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(
            root,
            HERO_TOUR_WEBP_REL,
            &vec![b'X'; (MAX_AXIS_HERO_TOUR_BYTES as usize) + 1],
        );
        // Re-fingerprint so only the size budget check trips
        write_fingerprint_in(root).unwrap();
        let err = check_in(root)
            .expect_err("oversized axis_hero_tour.webp must fail closed")
            .to_string();
        assert!(
            err.contains("axis_hero_tour.webp")
                && err.contains(&MAX_AXIS_HERO_TOUR_BYTES.to_string()),
            "expected hero byte budget error, got: {err}"
        );
    }

    #[test]
    fn stage1_digest_tokens_over_budget_or_nonzero_axe_fails_closed() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(
            root,
            CV_BEFORE_AFTER_REL,
            serde_json::to_string_pretty(&json!({
                "schema_version": 1,
                "stage1_digest_tokens": 251,
                "after": { "axe_violations": 1 }
            }))
            .unwrap()
            .as_bytes(),
        );
        let err = check_in(root)
            .expect_err("stage1_digest_tokens > 250 and after.axe_violations > 0 must fail closed")
            .to_string();
        assert!(
            err.contains("stage1_digest_tokens") && err.contains("251"),
            "got: {err}"
        );
        assert!(err.contains("after.axe_violations"), "got: {err}");
    }

    #[test]
    fn stale_captured_at_or_unregistered_carousel_base_fails_closed() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();

        // Stale Nov 19 timestamp + unlisted carousel `image.base`
        let manifest_path = root.join(TOUR_MANIFEST_REL);
        let mut doc: Value =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        doc["captured_at"] = Value::String("2026-11-19T07:22:00Z".to_string());
        fs::write(&manifest_path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();

        write_file_p(
            root,
            CAROUSELS_TS_REL,
            b"export const guiTour = [{ image: { base: 'unlisted-slide', alt: 'x' } }];",
        );

        let err = check_in(root)
            .expect_err("stale captured_at and unlisted carousel base must fail closed")
            .to_string();
        assert!(err.contains("captured_at"), "got: {err}");
        assert!(err.contains("unlisted-slide"), "got: {err}");
    }

    #[test]
    fn empty_or_missing_assets_map_fails_closed() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();

        let manifest_path = root.join(TOUR_MANIFEST_REL);
        let mut doc: Value =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        assert!(
            doc.get("gui_source_sha256").is_none(),
            "BLAKE3 digest must not be mislabeled gui_source_sha256"
        );
        doc.as_object_mut().unwrap().remove("assets");
        fs::write(&manifest_path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();

        let err = check_in(root)
            .expect_err("missing assets map must fail closed")
            .to_string();
        assert!(
            err.contains("missing or empty `assets` map"),
            "expected missing assets map error, got: {err}"
        );
    }
}
