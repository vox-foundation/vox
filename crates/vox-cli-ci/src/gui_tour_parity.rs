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

use crate::image_dims::image_dimensions;
use crate::screenshot_consumers::{self, SCREENSHOT_DIRS, ShotTheme, in_screenshot_dir};

/// Maximum Stage-1 compact JSON repair digest token budget (`TOK-04`).
pub const MAX_STAGE1_DIGEST_TOKENS: u64 = 250;

/// Minimum required surface count in `tour-manifest.v1.json`.
pub const MIN_SURFACE_REGISTRY_TOTAL: u64 = 31;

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
const SURFACE_REGISTRY_TS_REL: &str =
    "crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts";
const HD_DIR_REL: &str = "docs/src/assets/axis/hd";
const DOCS_AXIS_PREFIX: &str = "docs/src/assets/axis/";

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
pub fn run(root: &Path, check: bool, write_fingerprint: bool, freshness: Freshness) -> Result<()> {
    if write_fingerprint {
        let digest = write_fingerprint_in(root)?;
        println!(
            "gui-tour-parity --write-fingerprint OK (gui_source_blake3={})",
            &digest[..12.min(digest.len())]
        );
        if check {
            check_in_with(root, freshness)?;
            println!("gui-tour-parity --check OK");
        }
        return Ok(());
    }
    check_in_with(root, freshness)?;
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

const SHOT_THEMES: &[&str] = &["light", "dark", "travertine", "high-contrast"];

/// One authored `shots[]` entry of `tour-manifest.v1.json` (schema_version 2).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shot {
    id: String,
    view: String,
    state: String,
    themes: Vec<String>,
    outputs: Vec<u32>,
    crop: Option<(u64, u64, u64, u64)>,
    /// Themes whose 1280 output is byte-copied into the vox-gui README screens dir.
    readme_mirror_themes: Vec<String>,
    /// Non-empty reason the capture is kept but shown nowhere yet (waives the orphan rule).
    pending_consumer: Option<String>,
}

impl Shot {
    /// One entry per theme: its output files and (when README-mirrored) `(source, mirror)`.
    fn shot_themes(&self) -> Vec<ShotTheme> {
        self.themes
            .iter()
            .map(|theme| ShotTheme {
                id: self.id.clone(),
                theme: theme.clone(),
                outputs: self
                    .outputs
                    .iter()
                    .map(|w| format!("{HD_DIR_REL}/{}-{theme}-{w}.webp", self.id))
                    .collect(),
                mirror: self.readme_mirror_themes.contains(theme).then(|| {
                    (
                        format!("{HD_DIR_REL}/{}-{theme}-1280.webp", self.id),
                        screenshot_consumers::mirror_rel(&self.id, theme),
                    )
                }),
                pending: self.pending_consumer.clone(),
            })
            .collect()
    }

    fn output_rel_paths(&self) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        for theme in &self.themes {
            for w in &self.outputs {
                out.push((
                    format!("docs/src/assets/axis/hd/{}-{theme}-{w}.webp", self.id),
                    *w,
                ));
            }
        }
        out
    }
}

fn u64_field(v: &Value, key: &str) -> Option<u64> {
    v.get(key).and_then(Value::as_u64)
}

/// Parse and validate the optional `capture` + `shots[]` sections.
fn parse_shots(obj: &Map<String, Value>) -> Result<Vec<Shot>> {
    let arr = obj
        .get("shots")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| {
            anyhow!("missing required non-empty array `shots` in {TOUR_MANIFEST_REL}")
        })?;
    let vp = obj
        .get("capture")
        .and_then(|c| c.get("viewport"))
        .ok_or_else(|| anyhow!("`shots` requires `capture.viewport` in {TOUR_MANIFEST_REL}"))?;
    let (vw, vh) = (
        u64_field(vp, "width").unwrap_or(0),
        u64_field(vp, "height").unwrap_or(0),
    );
    if vw == 0 || vh == 0 {
        bail!("`capture.viewport` in {TOUR_MANIFEST_REL} needs positive width and height");
    }
    let mut shots = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| is_valid_slide_slug(s))
            .ok_or_else(|| anyhow!("`shots[{idx}].id` must match `^[a-z0-9-]+$`"))?
            .to_string();
        let text = |k: &str| {
            item.get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .ok_or_else(|| anyhow!("`shots[{idx}].{k}` must be a non-empty string"))
        };
        let (view, state) = (text("view")?, text("state")?);
        let themes: Vec<String> = item
            .get("themes")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
            .ok_or_else(|| anyhow!("`shots[{idx}].themes` must be a non-empty array"))?
            .iter()
            .map(|t| {
                t.as_str()
                    .filter(|t| SHOT_THEMES.contains(t))
                    .map(str::to_string)
                    .ok_or_else(|| {
                        anyhow!("`shots[{idx}].themes` entry must be one of {SHOT_THEMES:?}")
                    })
            })
            .collect::<Result<_>>()?;
        let outputs: Vec<u32> = item
            .get("outputs")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
            .ok_or_else(|| anyhow!("`shots[{idx}].outputs` must be a non-empty array"))?
            .iter()
            .map(|w| {
                w.as_u64()
                    .and_then(|w| u32::try_from(w).ok())
                    .filter(|w| *w > 0)
                    .ok_or_else(|| {
                        anyhow!("`shots[{idx}].outputs` widths must be positive integers")
                    })
            })
            .collect::<Result<_>>()?;
        let mut crop_box = None;
        if let Some(crop) = item.get("crop").filter(|c| !c.is_null()) {
            let f = |k| u64_field(crop, k);
            match (f("x"), f("y"), f("width"), f("height")) {
                (Some(x), Some(y), Some(w), Some(h))
                    if w > 0 && h > 0 && x + w <= vw && y + h <= vh =>
                {
                    crop_box = Some((x, y, w, h));
                }
                _ => {
                    bail!("`shots[{idx}].crop` must be positive and inside the {vw}x{vh} viewport")
                }
            }
        }
        let readme_mirror_themes: Vec<String> = item
            .get("readme_mirror_themes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        if let Some(bad) = readme_mirror_themes
            .iter()
            .find(|t| !themes.contains(t) || !outputs.contains(&1280))
        {
            bail!(
                "`shots[{idx}].readme_mirror_themes` entry `{bad}` needs that theme in `themes` and a 1280 output"
            );
        }
        shots.push(Shot {
            id,
            view,
            state,
            themes,
            outputs,
            crop: crop_box,
            readme_mirror_themes,
            pending_consumer: item
                .get("pending_consumer")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        });
    }
    Ok(shots)
}

/// Every non-null `viewKey: '<key>'` of the generated SURFACE_REGISTRY.
pub fn registry_view_keys(root: &Path) -> Result<BTreeSet<String>> {
    let path = root.join(SURFACE_REGISTRY_TS_REL);
    let ts = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let re = Regex::new(r"viewKey:\s*'([^']+)'").expect("valid viewKey regex");
    Ok(re.captures_iter(&ts).map(|c| c[1].to_string()).collect())
}

/// Each shot's `view` is a registered viewKey and no two shots capture the same
/// (view, state, theme, crop).
fn validate_shots(root: &Path, shots: &[Shot], violations: &mut Vec<String>) -> Result<()> {
    let views = registry_view_keys(root)?;
    let mut seen: BTreeMap<(&str, &str, &str, Option<(u64, u64, u64, u64)>), &str> =
        BTreeMap::new();
    for shot in shots {
        if !views.contains(&shot.view) {
            violations.push(format!(
                "shot `{}` view `{}` is not a viewKey in {SURFACE_REGISTRY_TS_REL}",
                shot.id, shot.view
            ));
        }
        for theme in &shot.themes {
            let key = (
                shot.view.as_str(),
                shot.state.as_str(),
                theme.as_str(),
                shot.crop,
            );
            if let Some(first) = seen.insert(key, &shot.id) {
                violations.push(format!(
                    "shots `{first}` and `{}` capture the same view/state/theme/crop ({} / {} / {theme})",
                    shot.id, shot.view, shot.state
                ));
            }
        }
    }
    Ok(())
}

/// One `animated_tours[]` entry: byte-identical mirrors cut from shot masters.
#[derive(serde::Deserialize)]
struct AnimatedTour {
    paths: Vec<String>,
    stops: Vec<String>,
    theme: String,
    max_bytes: u64,
}

fn parse_animated_tours(obj: &Map<String, Value>) -> Result<Vec<AnimatedTour>> {
    let v = obj
        .get("animated_tours")
        .cloned()
        .unwrap_or_else(|| json!([]));
    serde_json::from_value(v)
        .with_context(|| format!("`animated_tours` in {TOUR_MANIFEST_REL} is malformed"))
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
    let mut required_assets: Vec<String> = Vec::new();
    for shot in parse_shots(obj)? {
        required_assets.extend(shot.output_rel_paths().into_iter().map(|(p, _)| p));
        required_assets.extend(
            shot.shot_themes()
                .into_iter()
                .filter_map(|t| t.mirror.map(|m| m.1)),
        );
    }
    for tour in parse_animated_tours(obj)? {
        required_assets.extend(tour.paths);
    }
    required_assets.extend(
        screenshot_consumers::parse_non_shots(obj)?
            .into_iter()
            .map(|n| n.path),
    );
    let scan = screenshot_consumers::scan_consumers(root)?;

    let mut existing_assets: Map<String, Value> = obj
        .remove("assets")
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();

    // Populate `sorted_assets` strictly from canonical `required_assets` confined under
    // `SCREENSHOT_DIRS` `*.webp` (never hashing arbitrary pre-existing keys, and pruning orphans).
    let mut sorted_assets = Map::new();
    let mut sorted_required = required_assets;
    sorted_required.sort();
    sorted_required.dedup();
    let canonical_dirs: Vec<_> = SCREENSHOT_DIRS
        .iter()
        .filter_map(|d| fs::canonicalize(root.join(d)).ok())
        .collect();

    for rel_path in &sorted_required {
        if !in_screenshot_dir(rel_path)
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
        if let Ok(canon_abs) = fs::canonicalize(&abs)
            && !canonical_dirs.iter().any(|d| canon_abs.starts_with(d))
        {
            bail!(
                "gui-tour-parity --write-fingerprint: asset `{rel_path}` escapes the screenshot dirs"
            );
        }
        let bytes = fs::read(&abs).with_context(|| format!("read {}", abs.display()))?;
        let digest = blake3_hex(&bytes);
        let len = bytes.len() as u64;
        let mut meta = match existing_assets.remove(rel_path) {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        };
        // Dimensions are measured from the image header, never taken from the encoder.
        let (width, height) = image_dimensions(&bytes)
            .with_context(|| format!("measure image header of {rel_path}"))?;
        meta.insert("blake3".to_string(), Value::String(digest));
        meta.insert("bytes".to_string(), json!(len));
        meta.insert("width".to_string(), json!(width));
        meta.insert("height".to_string(), json!(height));
        meta.insert("consumers".to_string(), json!(scan.consumers_of(rel_path)));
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

pub(crate) fn strip_ts_comments(src: &str) -> String {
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
    match image_dimensions(actual_bytes) {
        Ok((w, h)) => {
            let (mw, mh) = (
                u64_field(entry_val, "width"),
                u64_field(entry_val, "height"),
            );
            if mw != Some(u64::from(w)) || mh != Some(u64::from(h)) {
                violations.push(format!(
                    "asset dimension drift for `{rel_path}`: manifest={mw:?}x{mh:?}, header={w}x{h}"
                ));
            }
        }
        Err(e) => violations.push(format!("unreadable image header in `{rel_path}`: {e}")),
    }
}

/// Every declared shot output exists at exactly its declared width, and no
/// `hd/*-<N>.webp` file is narrower than the width its name promises.
fn check_shot_resolution(
    root: &Path,
    shots: &[Shot],
    assets_map: Option<&Map<String, Value>>,
    violations: &mut Vec<String>,
) {
    for shot in shots {
        for (rel, want_w) in shot.output_rel_paths() {
            match fs::read(root.join(&rel)) {
                Ok(bytes) if !bytes.is_empty() => {
                    validate_asset_against_manifest(&rel, &bytes, assets_map, violations);
                    if let Ok((w, _)) = image_dimensions(&bytes)
                        && w != want_w
                    {
                        violations.push(format!(
                            "shot `{}` output `{rel}` is {w}px wide, declared {want_w}px",
                            shot.id
                        ));
                    }
                }
                Ok(_) => violations.push(format!("empty 0-byte shot output: {rel}")),
                Err(_) => violations.push(format!("missing shot output: {rel}")),
            }
        }
    }
    for entry in WalkDir::new(root.join(HD_DIR_REL)).into_iter().flatten() {
        let name = entry.file_name().to_string_lossy();
        let Some(n) = name
            .strip_suffix(".webp")
            .and_then(|stem| stem.rsplit('-').next())
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        if let Ok(bytes) = fs::read(entry.path())
            && let Ok((w, _)) = image_dimensions(&bytes)
            && w < n
        {
            violations.push(format!(
                "`{name}` is {w}px wide but its name promises {n}px (upscaled or truncated)"
            ));
        }
    }
}

/// Animated tours: every stop is a captured shot, each mirror exists within `max_bytes`,
/// matches the manifest hash, and all mirrors are byte-identical.
fn check_animated_tours(
    root: &Path,
    obj: &Map<String, Value>,
    shots: &[Shot],
    assets_map: Option<&Map<String, Value>>,
    violations: &mut Vec<String>,
) -> Result<()> {
    for tour in parse_animated_tours(obj)? {
        for stop in &tour.stops {
            if !shots
                .iter()
                .any(|s| &s.id == stop && s.themes.contains(&tour.theme))
            {
                violations.push(format!(
                    "animated tour stop `{stop}` is not a shot captured in theme `{}`",
                    tour.theme
                ));
            }
        }
        let mut read: Vec<(&str, Vec<u8>)> = Vec::new();
        for rel in &tour.paths {
            let confined = rel.starts_with("docs/src/assets/axis/")
                || rel.starts_with("crates/vox-gui/assets/tours/");
            if !confined || !rel.ends_with(".webp") || rel.contains("..") {
                violations.push(format!(
                    "animated tour path `{rel}` is not a confined .webp path"
                ));
                continue;
            }
            let bytes = match fs::read(root.join(rel)) {
                Ok(b) if b.is_empty() => {
                    violations.push(format!("empty 0-byte animated tour WebP: {rel}"));
                    continue;
                }
                Ok(b) => b,
                Err(_) => {
                    violations.push(format!("missing animated tour WebP: {rel}"));
                    continue;
                }
            };
            let len = bytes.len() as u64;
            if len > tour.max_bytes {
                violations.push(format!(
                    "`{rel}` is {len} bytes (> {} budget)",
                    tour.max_bytes
                ));
            }
            validate_asset_against_manifest(rel, &bytes, assets_map, violations);
            read.push((rel, bytes));
        }
        // The docs entry is the manifest-verified anchor; every other path is compared to it
        // by BLAKE3, never to whichever path happened to be listed first.
        if !tour.paths.iter().any(|p| p.starts_with(DOCS_AXIS_PREFIX)) {
            violations.push(format!(
                "animated tour {:?} lists no `{DOCS_AXIS_PREFIX}` entry (the manifest-verified anchor its mirrors are compared to)",
                tour.paths
            ));
        }
        if let Some((anchor_rel, anchor_bytes)) =
            read.iter().find(|(r, _)| r.starts_with(DOCS_AXIS_PREFIX))
        {
            let anchor_hash = blake3_hex(anchor_bytes);
            for (rel, bytes) in read.iter().filter(|(r, _)| r != anchor_rel) {
                if blake3_hex(bytes) != anchor_hash {
                    violations.push(format!(
                        "animated tour mirror `{rel}` drifted from the verified docs entry `{anchor_rel}`"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// How `check_in_with` treats ONE condition: screenshots older than the GUI source.
///
/// OWNER DECISION (646-DECISIONS.md, 2026-12-18, `advisory-on-pr`): this is the single
/// deliberate loosening of this fail-closed gate. A scheduled bot (`axis-tour-refresh.yml`)
/// recaptures and opens a draft PR, so a GUI pull request only warns that the
/// `gui_source_blake3` Merkle drifted. Nothing else is downgraded: pixel tampering, missing
/// or orphan or duplicate shots, alt text, resolution, mirrors and consumers stay violations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    /// Merkle drift is a violation (the bot, the refresh script and `--check` use this).
    Strict,
    /// Merkle drift is a warning on stdout (the PR gate: `--advisory-freshness`, pre-push).
    Advisory,
}

/// Validate `tour-manifest.v1.json`, `cv-before-after.v1.json`, `carousels.ts`,
/// and all `.webp` captures under `root`. Fails closed on any drift or budget breach.
pub fn check_in(root: &Path) -> Result<()> {
    check_in_with(root, Freshness::Strict)
}

/// `check_in` with the freshness policy chosen by the caller; prints any warnings.
pub fn check_in_with(root: &Path, freshness: Freshness) -> Result<()> {
    for w in check_in_report(root, freshness)? {
        println!("warning: {w}");
    }
    Ok(())
}

/// Returns the warnings (only ever non-empty in `Advisory`); `Err` carries every violation.
fn check_in_report(root: &Path, freshness: Freshness) -> Result<Vec<String>> {
    let mut warnings: Vec<String> = Vec::new();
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
                let msg = format!(
                    "`gui_source_blake3` drift in {TOUR_MANIFEST_REL}: manifest={manifest_blake3}, computed={computed_blake3}"
                );
                match freshness {
                    Freshness::Strict => violations.push(msg),
                    Freshness::Advisory => warnings.push(format!(
                        "screenshots are older than the GUI source ({msg}); the scheduled Axis Tour Refresh job will open a draft PR"
                    )),
                }
            }
        }
        None => {
            violations.push(format!(
                "missing or empty `gui_source_blake3` in {TOUR_MANIFEST_REL} (computed={computed_blake3})"
            ));
        }
    }

    // 2. surface_registry_total >= MIN_SURFACE_REGISTRY_TOTAL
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

    // 4. Shots: legacy lists gone, views registered, no duplicates, outputs at declared widths
    for legacy in ["tour_slides", "extra_slides"] {
        if obj.contains_key(legacy) {
            violations.push(format!(
                "legacy `{legacy}` must not appear in {TOUR_MANIFEST_REL}; declare every screenshot in `shots[]`"
            ));
        }
    }
    let assets_map = obj.get("assets").and_then(Value::as_object);
    let shots = parse_shots(obj)?;
    validate_shots(root, &shots, &mut violations)?;
    check_shot_resolution(root, &shots, assets_map, &mut violations);

    // 5. Animated tours: stops are shots, mirrors are byte-identical and within budget
    check_animated_tours(root, obj, &shots, assets_map, &mut violations)?;

    // 5b. Non-shots (diagrams, site tour) exist and match their recorded hash; then consumers
    let non_shots = screenshot_consumers::parse_non_shots(obj)?;
    for ns in &non_shots {
        match fs::read(root.join(&ns.path)) {
            Ok(b) if !b.is_empty() => {
                validate_asset_against_manifest(&ns.path, &b, assets_map, &mut violations)
            }
            _ => violations.push(format!("missing or empty non-shot file: {}", ns.path)),
        }
    }
    let shot_themes: Vec<ShotTheme> = shots.iter().flat_map(Shot::shot_themes).collect();
    for (_, mirror) in shot_themes.iter().filter_map(|t| t.mirror.as_ref()) {
        if let Ok(bytes) = fs::read(root.join(mirror)) {
            validate_asset_against_manifest(mirror, &bytes, assets_map, &mut violations);
        }
    }
    let tour_paths: Vec<Vec<String>> = parse_animated_tours(obj)?
        .into_iter()
        .map(|t| t.paths)
        .collect();
    violations.extend(screenshot_consumers::check_consumers(
        root,
        obj,
        &shot_themes,
        &tour_paths,
    )?);

    if let Some(map) = assets_map {
        for key in map.keys() {
            if !in_screenshot_dir(key)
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

    // 7. Every `image.base` in `docs-astro/src/data/carousels.ts` is a shot id
    let carousels_path = root.join(CAROUSELS_TS_REL);
    match fs::read_to_string(&carousels_path) {
        Ok(carousels_ts) => {
            let bases = extract_carousel_image_bases(&carousels_ts)?;
            if bases.is_empty() {
                violations.push(format!(
                    "found zero `image.base` entries in {CAROUSELS_TS_REL}"
                ));
            }
            let declared: BTreeSet<&str> = shots.iter().map(|s| s.id.as_str()).collect();
            for base in bases {
                if !declared.contains(base.as_str()) {
                    violations.push(format!(
                        "`image.base` {base:?} in {CAROUSELS_TS_REL} is not a shot id in `shots[]` of {TOUR_MANIFEST_REL}"
                    ));
                }
            }
        }
        Err(_) => violations.push(format!("missing {CAROUSELS_TS_REL}")),
    }

    if !violations.is_empty() {
        bail!(
            "gui-tour-parity failed with {} violation(s):\n  - {}\nRemediation: run `vox run scripts/docs/refresh-axis-tour.vox` (or `vox ci gui-tour-parity --write-fingerprint` after encoding).",
            violations.len(),
            violations.join("\n  - ")
        );
    }

    Ok(warnings)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::image_dims::fake_webp;
    use tempfile::TempDir;

    pub(crate) fn write_file_p(root: &Path, rel: &str, bytes: &[u8]) {
        let abs = root.join(rel);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(abs, bytes).unwrap();
    }

    const TOUR_DOCS: &str = "docs/src/assets/axis/axis_hero_tour.webp";
    const TOUR_GUI: &str = "crates/vox-gui/assets/tours/axis_hero_tour.webp";

    pub(crate) fn seed_valid_workspace() -> TempDir {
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

        // (id, view, state, themes, outputs, crop)
        let shots = [
            ("urbs-civilization", "gamify", "urbs"),
            ("harness-health", "harness-health", "default"),
            ("cv-flywheel-before", "harness-health", "pass1-seeded"),
            ("vox-search", "vox-search", "default"),
            ("scientia", "scientia", "default"),
        ];
        let mut shot_json = Vec::new();
        for (id, view, state) in shots {
            for theme in ["light", "dark"] {
                for w in [1280, 2560] {
                    let rel = format!("docs/src/assets/axis/hd/{id}-{theme}-{w}.webp");
                    let tag = format!("RIFF-WEBP-{id}-{theme}-{w}");
                    write_file_p(root, &rel, &fake_webp(w, w / 8 * 5, &tag));
                }
            }
            shot_json.push(json!({
                "id": id, "view": view, "state": state,
                "themes": ["light", "dark"], "outputs": [1280, 2560]
            }));
        }
        let mut tour = fake_webp(1280, 800, "tour");
        tour.resize(120_000, b'W');
        write_file_p(root, TOUR_DOCS, &tour);
        write_file_p(root, TOUR_GUI, &tour);
        for theme in ["light", "dark"] {
            for w in [752u32, 1504] {
                let rel = format!("docs/src/assets/axis/hd/hero-{theme}-{w}.webp");
                write_file_p(root, &rel, &fake_webp(w, w / 3, &rel));
            }
        }
        shot_json.push(json!({
            "id": "hero", "view": "harness", "state": "hero",
            "themes": ["light", "dark"],
            "crop": { "x": 0, "y": 0, "width": 752, "height": 250 },
            "outputs": [752, 1504]
        }));
        write_file_p(
            root,
            SURFACE_REGISTRY_TS_REL,
            b"export const SURFACE_REGISTRY = [\n  { viewKey: null, cliGroup: 'add' },\n  { viewKey: 'gamify', cliGroup: null },\n  { viewKey: 'harness', cliGroup: null },\n  { viewKey: 'harness-health', cliGroup: null },\n  { viewKey: 'vox-search', cliGroup: null },\n  { viewKey: 'scientia', cliGroup: null },\n];\n",
        );

        let manifest = json!({
            "schema_version": 2,
            "captured_at": "2026-12-09T12:00:00Z",
            "surface_registry_total": 33,
            "capture": { "viewport": { "width": 1440, "height": 900 }, "dpr": 2 },
            "shots": shot_json,
            "animated_tours": [{
                "paths": [TOUR_DOCS, TOUR_GUI],
                "stops": ["urbs-civilization", "harness-health"],
                "theme": "light", "frame_width": 1280, "delay_ms": 6800,
                "max_bytes": 491_520
            }],
        });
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
        // Every fixture (shot, theme) needs a consumer (`orphan shot theme`): the hero and the
        // CV frame are shown by one fixture page, the rest by the carousels above.
        let hd = "/assets/axis/hd";
        write_file_p(
            root,
            "docs/src/fixture-shots.md",
            format!(
                "![Hero]({hd}/hero-light-752.webp)\n![Hero dark]({hd}/hero-dark-752.webp)\n\
                 ![CV before]({hd}/cv-flywheel-before-light-1280.webp)\n\
                 ![CV before dark]({hd}/cv-flywheel-before-dark-1280.webp)\n"
            )
            .as_bytes(),
        );
        write_file_p(
            root,
            "crates/vox-gui/README.md",
            b"# GUI\n\n<img src=\"assets/tours/axis_hero_tour.webp\" alt=\"Five-stop Axis tour\" />\n",
        );

        write_fingerprint_in(root).expect("initial write-fingerprint must succeed");
        tmp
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

    fn make_gui_source_stale(root: &Path) {
        write_file_p(
            root,
            "crates/vox-gui/vox_src/HarnessHealthView.vox",
            b"component HarnessHealthVuvDeck() { <span>newer than the shots</span> }\n",
        );
    }

    #[test]
    fn advisory_freshness_turns_only_gui_source_drift_into_a_warning() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        make_gui_source_stale(root);
        assert!(
            check_in_report(root, Freshness::Strict).is_err(),
            "strict must still fail on drift"
        );
        let warnings = check_in_report(root, Freshness::Advisory)
            .expect("advisory must pass when only the GUI source drifted");
        assert_eq!(warnings.len(), 1, "got: {warnings:?}");
        assert!(
            warnings[0].contains("manifest=") && warnings[0].contains("computed="),
            "warning must name both hashes, got: {}",
            warnings[0]
        );
        check_in(root).expect_err("check_in stays strict");
        check_in_with(root, Freshness::Advisory).expect("advisory passes");
    }

    /// The owner loosened ONE condition. Each integrity breaker below is applied to a
    /// workspace whose GUI source is ALSO stale, and Advisory must still fail it.
    #[test]
    fn advisory_freshness_keeps_every_integrity_check_blocking() {
        type Break = fn(&Path);
        let cases: [(&str, &str, Break); 6] = [
            ("pixel tampering", "asset BLAKE3 drift", |r| {
                write_file_p(r, HERO_L_1504, b"TAMPERED-WEBP-BYTES")
            }),
            ("resolution below declared", "declared 1504px", |r| {
                write_file_p(r, HERO_L_1504, &fake_webp(1000, 333, "short"));
                write_fingerprint_in(r).unwrap();
            }),
            ("empty capture", "empty 0-byte shot output", |r| {
                write_file_p(r, HERO_L_1504, b"")
            }),
            (
                "orphan file",
                "orphan file `docs/src/assets/axis/stray.webp`",
                |r| write_file_p(r, "docs/src/assets/axis/stray.webp", b"RIFF-stray"),
            ),
            ("missing alt text", "missing alt text", |r| {
                write_file_p(
                    r,
                    "docs/src/a.md",
                    b"![](/assets/axis/hd/hero-light-1504.webp)\n",
                )
            }),
            ("duplicate shot", "harness-health-copy", |r| {
                edit_manifest(r, |d| {
                    let mut dup = d["shots"][1].clone();
                    dup["id"] = json!("harness-health-copy");
                    d["shots"].as_array_mut().unwrap().push(dup);
                })
            }),
        ];
        for (name, expect, breaker) in cases {
            let tmp = seed_valid_workspace();
            let root = tmp.path();
            breaker(root);
            make_gui_source_stale(root);
            let err = check_in_report(root, Freshness::Advisory)
                .expect_err(&format!("{name} must fail in advisory mode"))
                .to_string();
            assert!(
                err.contains(expect),
                "{name}: expected {expect:?}, got: {err}"
            );
            assert!(
                !err.contains("`gui_source_blake3` drift"),
                "{name}: the freshness line must not be a violation in advisory mode, got: {err}"
            );
        }
    }

    #[test]
    fn advisory_freshness_does_not_excuse_a_missing_fingerprint() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| {
            d.as_object_mut().unwrap().remove("gui_source_blake3");
        });
        let err = check_in_report(root, Freshness::Advisory)
            .expect_err("a missing fingerprint is not a stale one")
            .to_string();
        assert!(
            err.contains("missing or empty `gui_source_blake3`"),
            "got: {err}"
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
            empty_err.contains("empty 0-byte shot output"),
            "expected empty capture error, got: {empty_err}"
        );

        // 3. Test missing `.webp` on a workspace lacking one required variant
        let tmp_missing = TempDir::new().unwrap();
        let mroot = tmp_missing.path();
        write_file_p(mroot, "crates/vox-gui/vox_src/A.vox", b"fn a() {}\n");
        let (blake3, _) = compute_gui_source_merkle_blake3(mroot).unwrap();
        write_file_p(
            mroot,
            SURFACE_REGISTRY_TS_REL,
            b"{ viewKey: 'gamify', cliGroup: null }",
        );
        write_file_p(
            mroot,
            TOUR_MANIFEST_REL,
            serde_json::to_string_pretty(&json!({
                "gui_source_blake3": blake3,
                "captured_at": "2026-12-09T12:00:00Z",
                "surface_registry_total": 33,
                "capture": { "viewport": { "width": 1440, "height": 900 }, "dpr": 2 },
                "shots": [{
                    "id": "urbs-civilization", "view": "gamify", "state": "urbs",
                    "themes": ["light"], "outputs": [1280]
                }],
            }))
            .unwrap()
            .as_bytes(),
        );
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
            missing_err.contains("missing shot output"),
            "expected missing WebP error, got: {missing_err}"
        );
    }

    #[test]
    fn oversized_axis_hero_tour_webp_fails_closed() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        let mut big = fake_webp(1280, 800, "big");
        big.resize(491_520 + 1, b'X');
        write_file_p(root, TOUR_DOCS, &big);
        write_file_p(root, TOUR_GUI, &big);
        // Re-fingerprint so only the size budget check trips
        write_fingerprint_in(root).unwrap();
        let err = check_in(root)
            .expect_err("oversized axis_hero_tour.webp must fail closed")
            .to_string();
        assert!(
            err.contains("axis_hero_tour.webp") && err.contains("491520"),
            "expected 491_520 byte budget error, got: {err}"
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

    const HERO_L_1504: &str = "docs/src/assets/axis/hd/hero-light-1504.webp";

    pub(crate) fn edit_manifest(root: &Path, f: impl FnOnce(&mut Value)) {
        let p = root.join(TOUR_MANIFEST_REL);
        let mut doc: Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        f(&mut doc);
        fs::write(&p, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
    }

    #[test]
    fn seeded_hero_shot_is_measured_and_passes() {
        let tmp = seed_valid_workspace();
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(tmp.path().join(TOUR_MANIFEST_REL)).unwrap())
                .unwrap();
        assert_eq!(doc["assets"][HERO_L_1504]["width"], 1504);
        assert_eq!(doc["assets"][HERO_L_1504]["height"], 501);
        check_in(tmp.path()).expect("seeded hero must pass");
    }

    #[test]
    fn file_narrower_than_its_width_suffix_fails() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        let rel = "docs/src/assets/axis/hd/urbs-civilization-dark-2560.webp";
        write_file_p(root, rel, &fake_webp(1280, 800, "upscaled-source"));
        write_fingerprint_in(root).unwrap(); // manifest now agrees with the header
        let err = check_in(root)
            .expect_err("1280px file named -2560 must fail")
            .to_string();
        assert!(err.contains("promises 2560px"), "got: {err}");
    }

    #[test]
    fn manifest_width_disagreeing_with_header_fails() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| d["assets"][HERO_L_1504]["width"] = json!(999));
        let err = check_in(root)
            .expect_err("manifest/header width mismatch")
            .to_string();
        assert!(
            err.contains(&format!("asset dimension drift for `{HERO_L_1504}`")),
            "got: {err}"
        );
        assert_eq!(
            err.matches("asset dimension drift").count(),
            1,
            "got: {err}"
        );
    }

    #[test]
    fn shot_output_narrower_than_declared_fails() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(root, HERO_L_1504, &fake_webp(1000, 333, "short"));
        write_fingerprint_in(root).unwrap();
        let err = check_in(root)
            .expect_err("1000px hero declared 1504")
            .to_string();
        assert!(err.contains("declared 1504px"), "got: {err}");
    }

    #[test]
    fn unsafe_shot_id_or_crop_outside_viewport_is_rejected() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| d["shots"][0]["id"] = json!("../evil"));
        assert!(
            check_in(root)
                .unwrap_err()
                .to_string()
                .contains("shots[0].id")
        );
        edit_manifest(root, |d| {
            d["shots"][0]["id"] = json!("hero");
            d["shots"][0]["crop"]["width"] = json!(1441);
        });
        assert!(check_in(root).unwrap_err().to_string().contains("crop"));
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

    #[test]
    fn legacy_slide_lists_are_a_violation() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| d["tour_slides"] = json!(["urbs-civilization"]));
        let err = check_in(root).unwrap_err().to_string();
        assert!(err.contains("legacy `tour_slides`"), "got: {err}");
    }

    #[test]
    fn two_shots_capturing_the_same_view_state_theme_crop_fail_naming_both() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| {
            let mut dup = d["shots"][1].clone();
            dup["id"] = json!("harness-health-copy");
            d["shots"].as_array_mut().unwrap().push(dup);
        });
        let err = check_in(root).unwrap_err().to_string();
        assert!(
            err.contains("`harness-health`") && err.contains("`harness-health-copy`"),
            "got: {err}"
        );
    }

    #[test]
    fn shot_view_missing_from_the_registry_fails() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| d["shots"][0]["view"] = json!("no-such-view"));
        let err = check_in(root).unwrap_err().to_string();
        assert!(
            err.contains("`urbs-civilization`") && err.contains("`no-such-view`"),
            "got: {err}"
        );
    }

    #[test]
    fn registry_view_keys_skips_null_entries() {
        let tmp = seed_valid_workspace();
        let keys = registry_view_keys(tmp.path()).unwrap();
        assert!(keys.contains("harness-health") && keys.contains("gamify"));
        assert!(!keys.contains("add"), "cliGroup values are not viewKeys");
        assert_eq!(keys.len(), 5);
    }

    #[test]
    fn animated_tour_mirrors_must_be_byte_identical_and_stops_must_be_shots() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        let mut other = fake_webp(1280, 800, "tour");
        other.resize(120_001, b'W');
        write_file_p(root, TOUR_GUI, &other);
        let err = check_in(root).unwrap_err().to_string();
        assert!(err.contains("drifted from"), "got: {err}");

        edit_manifest(root, |d| {
            d["animated_tours"][0]["stops"][0] = json!("not-a-shot")
        });
        let err = check_in(root).unwrap_err().to_string();
        assert!(err.contains("stop `not-a-shot`"), "got: {err}");
    }

    #[test]
    fn animated_tour_must_list_a_docs_entry_as_its_verified_anchor() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| {
            d["animated_tours"][0]["paths"] = json!([TOUR_GUI])
        });
        fs::remove_file(root.join(TOUR_DOCS)).unwrap();
        write_fingerprint_in(root).unwrap();
        let err = check_in(root).unwrap_err().to_string();
        assert!(
            err.contains("lists no `docs/src/assets/axis/` entry"),
            "got: {err}"
        );
    }

    #[test]
    fn non_docs_mirror_is_compared_to_the_docs_entry_whatever_the_path_order() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| {
            d["animated_tours"][0]["paths"] = json!([TOUR_GUI, TOUR_DOCS])
        });
        let mut other = fake_webp(1280, 800, "tour");
        other.resize(120_001, b'W');
        write_file_p(root, TOUR_GUI, &other);
        write_fingerprint_in(root).unwrap(); // manifest agrees with the tampered mirror
        let err = check_in(root).unwrap_err().to_string();
        assert!(
            err.contains(&format!(
                "mirror `{TOUR_GUI}` drifted from the verified docs entry `{TOUR_DOCS}`"
            )),
            "got: {err}"
        );
        assert!(
            !err.contains(&format!("mirror `{TOUR_DOCS}`")),
            "got: {err}"
        );
    }
}
