//! Consumer scan for the screenshot SSOT (`SHOT-03`): who shows which image, and what is
//! unlisted, orphaned, duplicated, missing alt text or addressed by a fragile path.
//!
//! Only real image syntax counts (`<img src/srcset>`, `<source srcset>`, `![alt](path)`);
//! fenced code, inline code and HTML comments are blanked first. `docs/src/archive` is skipped.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path};

use anyhow::{Context, Result, anyhow};
use regex::Regex;
use serde_json::{Map, Value};
use walkdir::WalkDir;

use crate::gui_tour_parity::registry_view_keys;

/// Directories whose raster files must all be listed in `tour-manifest.v1.json`.
pub const SCREENSHOT_DIRS: &[&str] = &[
    "docs/src/assets/axis",
    "crates/vox-gui/assets/tours",
    "docs-astro/assets/tours",
    SCREENS_REL,
];

/// vox-gui README surface screens: byte copies of `hd/` captures (`readme_mirror_themes`).
pub const SCREENS_REL: &str = "crates/vox-gui/assets/screens";

/// README mirror path of a shot theme: `{id}.webp` for light, `{id}-{theme}.webp` otherwise.
pub fn mirror_rel(id: &str, theme: &str) -> String {
    match theme {
        "light" => format!("{SCREENS_REL}/{id}.webp"),
        t => format!("{SCREENS_REL}/{id}-{t}.webp"),
    }
}

/// One captured (shot, theme): its output files and, when README-mirrored, `(source, mirror)`.
#[derive(Debug, Clone)]
pub struct ShotTheme {
    pub id: String,
    pub theme: String,
    pub outputs: Vec<String>,
    pub mirror: Option<(String, String)>,
    /// Authored `pending_consumer` reason: the capture is kept (a registered surface needs a
    /// shot) but not shown anywhere yet, so the orphan rule is waived for it.
    pub pending: Option<String>,
}

const README_SOURCES: &[&str] = &[
    "README.md",
    "crates/vox-gui/README.md",
    "docs-astro/README.md",
];
const CAROUSELS_REL: &str = "docs-astro/src/data/carousels.ts";
const CV_REL: &str = "docs-astro/src/data/cv-before-after.v1.json";
const RASTER_EXT: &[&str] = &["webp", "png", "jpg", "jpeg", "gif", "avif"];

/// `true` when `rel` lives under one of [`SCREENSHOT_DIRS`].
pub fn in_screenshot_dir(rel: &str) -> bool {
    SCREENSHOT_DIRS
        .iter()
        .any(|d| rel.strip_prefix(d).is_some_and(|r| r.starts_with('/')))
}

/// One place that shows an image.
#[derive(Debug, Clone)]
pub struct ImageRef {
    /// Repo-relative file containing the reference.
    pub source: String,
    pub needs_alt: bool,
    pub alt: String,
    /// Expanded from `carousels.ts`, whose `image.base` is validated by its own gate.
    pub from_carousel: bool,
}

/// Every resolved reference (asset repo-relative path -> refs) plus path-hygiene violations.
#[derive(Debug, Default)]
pub struct Scan {
    pub refs: BTreeMap<String, Vec<ImageRef>>,
    pub violations: Vec<String>,
}

impl Scan {
    /// Sorted, de-duplicated source files that show `path`.
    pub fn consumers_of(&self, path: &str) -> Vec<String> {
        let set: BTreeSet<&str> = self
            .refs
            .get(path)
            .into_iter()
            .flatten()
            .map(|r| r.source.as_str())
            .collect();
        set.into_iter().map(str::to_string).collect()
    }
}

/// One authored `non_shots[]` entry: a diagram or site tour that lives in a screenshot dir.
#[derive(Debug, Clone)]
pub struct NonShot {
    pub path: String,
    pub reason: String,
    pub mirrors: Vec<String>,
}

fn is_plain_rel(p: &str) -> bool {
    !p.is_empty()
        && Path::new(p)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Parse the authored `non_shots[]`; every path must be a plain relative path.
pub fn parse_non_shots(obj: &Map<String, Value>) -> Result<Vec<NonShot>> {
    let Some(arr) = obj.get("non_shots").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        let s = |k: &str| {
            item.get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
        };
        let (path, reason) = (s("path"), s("reason"));
        if !is_plain_rel(path)
            || !in_screenshot_dir(path)
            || reason.is_empty()
            || s("kind").is_empty()
        {
            return Err(anyhow!(
                "`non_shots[{i}]` needs a plain `path` inside a screenshot dir, a `kind` and a `reason`"
            ));
        }
        let mirrors: Vec<String> = item
            .get("mirrors")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        if let Some(bad) = mirrors.iter().find(|m| !is_plain_rel(m)) {
            return Err(anyhow!(
                "`non_shots[{i}].mirrors` entry `{bad}` is not a plain relative path"
            ));
        }
        out.push(NonShot {
            path: path.to_string(),
            reason: reason.to_string(),
            mirrors,
        });
    }
    Ok(out)
}

enum Resolved {
    Path(String),
    Escapes,
    Ignore,
}

fn resolve(source: &str, raw: &str) -> Resolved {
    let raw = raw.split(['?', '#']).next().unwrap_or("").trim();
    if raw.is_empty() || raw.contains("://") || raw.starts_with("//") || raw.starts_with("data:") {
        return Resolved::Ignore;
    }
    let (mut parts, rest): (Vec<String>, &str) = if let Some(r) = raw.strip_prefix("/assets/") {
        (vec!["docs".into(), "src".into(), "assets".into()], r)
    } else if raw.starts_with('/') {
        return Resolved::Ignore;
    } else {
        let dir = Path::new(source).parent().unwrap_or(Path::new(""));
        (
            dir.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect(),
            raw,
        )
    };
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." if parts.pop().is_none() => return Resolved::Escapes,
            ".." => {}
            s => parts.push(s.to_string()),
        }
    }
    Resolved::Path(parts.join("/"))
}

struct Rx {
    comment: Regex,
    code: Regex,
    tag: Regex,
    attr: Regex,
    alt: Regex,
    md: Regex,
}

impl Rx {
    fn new() -> Self {
        let re = |p: &str| Regex::new(p).expect("valid consumer-scan regex");
        Rx {
            comment: re(r"(?s)<!--.*?-->"),
            code: re(r"`[^`\n]*`"),
            tag: re(r#"(?is)<(img|source)\b((?:"[^"]*"|'[^']*'|[^>"'])*)>"#),
            attr: re(r#"(?is)(?:^|\s)(src|srcset)\s*=\s*(?:"([^"]*)"|'([^']*)')"#),
            alt: re(r#"(?is)(?:^|\s)alt\s*=\s*(?:"([^"]*)"|'([^']*)'|(\{))"#),
            md: re(r"!\[((?:[^\]\\]|\\.)*)\]\(\s*(<[^>]*>|[^)\s]+)"),
        }
    }

    /// Blank fenced code, comments and (for md/mdx/README) inline code, keeping line count.
    fn clean(&self, text: &str, strip_inline: bool) -> String {
        let mut fence = false;
        let kept: Vec<&str> = text
            .lines()
            .map(|l| {
                let t = l.trim_start();
                if t.starts_with("```") || t.starts_with("~~~") {
                    fence = !fence;
                    ""
                } else if fence {
                    ""
                } else {
                    l
                }
            })
            .collect();
        let joined = self.comment.replace_all(&kept.join("\n"), " ").into_owned();
        if strip_inline {
            self.code.replace_all(&joined, " ").into_owned()
        } else {
            joined
        }
    }

    /// `(raw path, alt, needs_alt)` for every image reference in `cleaned`.
    fn refs(&self, cleaned: &str) -> Vec<(String, String, bool)> {
        let mut out = Vec::new();
        for cap in self.tag.captures_iter(cleaned) {
            let is_img = cap[1].eq_ignore_ascii_case("img");
            let attrs = &cap[2];
            let alt = self.alt.captures(attrs).map_or(String::new(), |a| {
                a.get(1)
                    .or(a.get(2))
                    .map_or("{expr}", |m| m.as_str())
                    .to_string()
            });
            for a in self.attr.captures_iter(attrs) {
                let val = a.get(2).or(a.get(3)).map_or("", |m| m.as_str());
                if a[1].eq_ignore_ascii_case("src") {
                    out.push((val.to_string(), alt.clone(), is_img));
                } else {
                    for cand in val.split(',') {
                        if let Some(u) = cand.split_whitespace().next() {
                            out.push((u.to_string(), alt.clone(), is_img));
                        }
                    }
                }
            }
        }
        for cap in self.md.captures_iter(cleaned) {
            let raw = cap[2].trim_matches(['<', '>']).to_string();
            out.push((raw, cap[1].to_string(), true));
        }
        out
    }
}

fn add(scan: &mut Scan, path: String, r: ImageRef) {
    scan.refs.entry(path).or_default().push(r);
}

fn scan_text_file(scan: &mut Scan, rx: &Rx, root: &Path, rel: &str, inline: bool) {
    let Ok(text) = fs::read_to_string(root.join(rel)) else {
        return;
    };
    for (raw, alt, needs_alt) in rx.refs(&rx.clean(&text, inline)) {
        match resolve(rel, &raw) {
            Resolved::Ignore => {}
            Resolved::Escapes => scan.violations.push(format!(
                "{rel}: image path `{raw}` escapes the repository root"
            )),
            Resolved::Path(p) => {
                let screenshot = in_screenshot_dir(&p);
                if screenshot && rel.starts_with("docs/src/") && !raw.starts_with("/assets/") {
                    scan.violations.push(format!(
                        "{rel}: screenshot `{raw}` must be an absolute `/assets/...` path (relative paths are re-encoded by astro:assets and escape the SSOT)"
                    ));
                }
                let r = ImageRef {
                    source: rel.to_string(),
                    needs_alt: needs_alt && screenshot,
                    alt,
                    from_carousel: false,
                };
                add(scan, p, r);
            }
        }
    }
}

/// Scan docs pages, the three READMEs, docs-astro components, `carousels.ts` and the CV loupe JSON.
pub fn scan_consumers(root: &Path) -> Result<Scan> {
    let (mut scan, rx) = (Scan::default(), Rx::new());
    let mut files: Vec<(String, bool)> = README_SOURCES
        .iter()
        .map(|r| (r.to_string(), true))
        .collect();
    let roots = [
        ("docs/src", &["md", "mdx"][..], true),
        ("docs-astro/src/components", &["astro"][..], false),
    ];
    for (dir, exts, inline) in roots {
        let walker = WalkDir::new(root.join(dir))
            .into_iter()
            .filter_entry(|e| e.file_name() != "archive" && e.file_name() != "node_modules");
        for e in walker.flatten().filter(|e| e.file_type().is_file()) {
            let ext_ok = e
                .path()
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| exts.contains(&x));
            if let (true, Ok(rel)) = (ext_ok, e.path().strip_prefix(root)) {
                files.push((rel.to_string_lossy().replace('\\', "/"), inline));
            }
        }
    }
    for (rel, inline) in files {
        scan_text_file(&mut scan, &rx, root, &rel, inline);
    }
    scan_carousels(&mut scan, root);
    scan_cv(&mut scan, root);
    Ok(scan)
}

fn scan_carousels(scan: &mut Scan, root: &Path) {
    let Ok(ts) = fs::read_to_string(root.join(CAROUSELS_REL)) else {
        return;
    };
    let ts = crate::gui_tour_parity::strip_ts_comments(&ts);
    let block = Regex::new(r"image\s*:\s*\{([^}]*)\}").expect("valid regex");
    let base = Regex::new(r#"\bbase\s*:\s*['"]([^'"]+)['"]"#).expect("valid regex");
    let alt = Regex::new(r#"\balt\s*:\s*(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)")"#)
        .expect("valid regex");
    for b in block.captures_iter(&ts) {
        let Some(base) = base.captures(&b[1]).map(|c| c[1].to_string()) else {
            continue;
        };
        let alt = alt
            .captures(&b[1])
            .and_then(|c| c.get(1).or(c.get(2)).map(|m| m.as_str().to_string()))
            .unwrap_or_default();
        for theme in ["light", "dark"] {
            for w in [1280, 2560] {
                let r = ImageRef {
                    source: CAROUSELS_REL.into(),
                    needs_alt: true,
                    alt: alt.clone(),
                    from_carousel: true,
                };
                add(
                    scan,
                    format!("docs/src/assets/axis/hd/{base}-{theme}-{w}.webp"),
                    r,
                );
            }
        }
    }
}

fn scan_cv(scan: &mut Scan, root: &Path) {
    let Ok(raw) = fs::read_to_string(root.join(CV_REL)) else {
        return;
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        return;
    };
    for phase in ["before", "after"] {
        for slot in ["light_1280", "light_2560", "dark_1280", "dark_2560"] {
            let url = doc
                .get(phase)
                .and_then(|p| p.get(slot))
                .and_then(Value::as_str);
            if let Some(Resolved::Path(p)) = url.map(|u| resolve(CV_REL, u)) {
                let r = ImageRef {
                    source: CV_REL.into(),
                    needs_alt: false,
                    alt: String::new(),
                    from_carousel: false,
                };
                add(scan, p, r);
            }
        }
    }
}

fn hash_file(root: &Path, rel: &str) -> Option<String> {
    let bytes = fs::read(root.join(rel)).ok()?;
    Some(vox_crypto::hex_encode(&vox_crypto::secure_hash(&bytes)))
}

/// All SSOT-wide consumer checks. `shot_themes` = every captured (shot, theme), `tours` = each
/// animated tour's mirror paths. Returns violation lines (empty = clean).
pub fn check_consumers(
    root: &Path,
    obj: &Map<String, Value>,
    shot_themes: &[ShotTheme],
    tours: &[Vec<String>],
) -> Result<Vec<String>> {
    let outputs: BTreeSet<&str> = shot_themes
        .iter()
        .flat_map(|t| &t.outputs)
        .map(String::as_str)
        .collect();
    let non_shots = parse_non_shots(obj).context("invalid `non_shots`")?;
    let scan = scan_consumers(root)?;
    let mut v = scan.violations.clone();

    // Surface coverage: every registered view is the `view` of at least one shot.
    let covered: BTreeSet<&str> = obj
        .get("shots")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("view")?.as_str())
        .collect();
    for view in registry_view_keys(root)? {
        if !covered.contains(view.as_str()) {
            v.push(format!("surface coverage: registered view `{view}` has no shot in shots[] (add one with view `{view}`)"));
        }
    }

    // Mirror families: files allowed to be byte-identical.
    let mut family: BTreeMap<&str, usize> = BTreeMap::new();
    let mut known: BTreeSet<&str> = outputs.clone();
    let mirrors: Vec<&(String, String)> = shot_themes
        .iter()
        .filter_map(|t| t.mirror.as_ref())
        .collect();
    for (k, (src, dst)) in mirrors.iter().enumerate() {
        family.insert(src, tours.len() + non_shots.len() + k);
        family.insert(dst, tours.len() + non_shots.len() + k);
        known.insert(dst);
    }
    for (i, tour) in tours.iter().enumerate() {
        for p in tour {
            family.insert(p, i);
            known.insert(p);
        }
    }
    for (j, ns) in non_shots.iter().enumerate() {
        for p in std::iter::once(&ns.path).chain(&ns.mirrors) {
            family.insert(p, tours.len() + j);
            known.insert(p);
        }
    }

    for (path, refs) in &scan.refs {
        if in_screenshot_dir(path)
            && !known.contains(path.as_str())
            && refs.iter().any(|r| !r.from_carousel)
        {
            v.push(format!("unlisted screenshot `{path}` (used by {}) is not in shots[], non_shots[] or animated_tours[]", scan.consumers_of(path).join(", ")));
        }
        for r in refs
            .iter()
            .filter(|r| r.needs_alt && r.alt.trim().is_empty())
        {
            v.push(format!("missing alt text for `{path}` in {}", r.source));
        }
    }

    for dir in SCREENSHOT_DIRS {
        for e in WalkDir::new(root.join(dir))
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
        {
            let is_raster = e
                .path()
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| RASTER_EXT.contains(&x));
            let Ok(rel) = e.path().strip_prefix(root) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if is_raster && !known.contains(rel.as_str()) {
                v.push(format!("orphan file `{rel}` is in a screenshot dir but not listed in tour-manifest.v1.json"));
            }
        }
    }

    let used = |paths: &[&str]| paths.iter().any(|p| scan.refs.contains_key(*p));
    for ns in &non_shots {
        let all: Vec<&str> = std::iter::once(ns.path.as_str())
            .chain(ns.mirrors.iter().map(String::as_str))
            .collect();
        if !used(&all) {
            v.push(format!(
                "orphan entry: non_shots `{}` has no consumer ({})",
                ns.path, ns.reason
            ));
        }
    }
    // Every mirror (non-shot copies and README screens) is byte-identical to its source.
    let pairs = non_shots
        .iter()
        .flat_map(|ns| ns.mirrors.iter().map(|m| (&ns.path, m)))
        .chain(mirrors.iter().map(|(s, d)| (s, d)));
    for (src, m) in pairs {
        match (hash_file(root, src), hash_file(root, m)) {
            (Some(a), Some(b)) if a != b => {
                v.push(format!("mirror drift: `{m}` differs from `{src}`"))
            }
            (_, None) => v.push(format!("missing mirror `{m}` of `{src}`")),
            _ => {}
        }
    }
    // Per-(shot, theme): captured only if a page, component or README mirror shows it.
    for t in shot_themes {
        let mirror = t.mirror.as_ref().map(|m| m.1.as_str());
        if t.pending.is_none()
            && !t
                .outputs
                .iter()
                .map(String::as_str)
                .chain(mirror)
                .any(|p| scan.refs.contains_key(p))
        {
            v.push(format!(
                "orphan shot theme: `{}` / `{}` is captured but no page, component or README mirror shows it (drop the theme or add a consumer)",
                t.id, t.theme
            ));
        }
        if let Some(m) = mirror.filter(|m| !scan.refs.contains_key(*m)) {
            v.push(format!(
                "unused mirror `{m}`: declared by readme_mirror_themes but no README shows it"
            ));
        }
    }
    for tour in tours {
        let all: Vec<&str> = tour.iter().map(String::as_str).collect();
        if !used(&all) {
            v.push(format!(
                "orphan entry: animated tour {all:?} has no consumer"
            ));
        }
    }

    let mut by_hash: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for p in &known {
        if let Some(h) = hash_file(root, p) {
            by_hash.entry(h).or_default().push(p);
        }
    }
    for paths in by_hash.values().filter(|p| p.len() > 1) {
        let fams: BTreeSet<Option<&usize>> = paths.iter().map(|p| family.get(p)).collect();
        if fams.len() > 1 || fams.contains(&None) {
            v.push(format!(
                "duplicate screenshots (same BLAKE3, not declared mirrors): {}",
                paths.join(", ")
            ));
        }
    }

    if let Some(assets) = obj.get("assets").and_then(Value::as_object) {
        for (path, entry) in assets.iter().filter(|(p, _)| known.contains(p.as_str())) {
            let want = scan.consumers_of(path);
            let have: Option<Vec<&str>> = entry
                .get("consumers")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).collect());
            if have.as_deref()
                != Some(
                    want.iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .as_slice(),
                )
            {
                v.push(format!("consumer drift for `{path}`: manifest={have:?}, computed={want:?} (run --write-fingerprint)"));
            }
        }
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use crate::gui_tour_parity::tests::{edit_manifest, seed_valid_workspace, write_file_p};
    use crate::gui_tour_parity::{check_in, write_fingerprint_in};
    use crate::image_dims::fake_webp;
    use serde_json::{Value, json};
    use std::fs;
    use tempfile::TempDir;

    const U_L: &str = "/assets/axis/hd/urbs-civilization-light-1280.webp";
    const U_L_REL: &str = "docs/src/assets/axis/hd/urbs-civilization-light-1280.webp";
    const GUI_README: &str = "crates/vox-gui/README.md";
    const DIAGRAM: &str = "docs/src/assets/axis/arch.webp";

    fn err_of(tmp: &TempDir) -> String {
        check_in(tmp.path())
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    }

    fn add_diagram(root: &std::path::Path, mirror: Option<&str>) {
        write_file_p(root, DIAGRAM, &fake_webp(800, 400, "diagram"));
        let mirrors: Vec<&str> = mirror.into_iter().collect();
        edit_manifest(root, |d| {
            d["non_shots"] = json!([{ "path": DIAGRAM, "kind": "diagram", "reason": "test", "mirrors": mirrors }]);
        });
    }

    #[test]
    fn md_mdx_srcset_and_relative_readme_refs_record_consumers() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(
            root,
            "docs/src/a.md",
            format!("![Urbs]({U_L})\n").as_bytes(),
        );
        write_file_p(
            root,
            "docs/src/b.mdx",
            format!("<img src=\"{U_L}\" alt=\"X\">\n").as_bytes(),
        );
        let set = "/assets/axis/hd/harness-health-light-1280.webp 1x,\n /assets/axis/hd/harness-health-light-2560.webp 2x";
        write_file_p(
            root,
            "docs/src/c.md",
            format!("<img\n srcset=\"{set}\"\n alt=\"H\" />\n").as_bytes(),
        );
        write_fingerprint_in(root).unwrap();
        check_in(root).expect("refs resolved and recorded");
        let doc: Value = serde_json::from_str(
            &fs::read_to_string(root.join("docs-astro/src/data/tour-manifest.v1.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            doc["assets"][U_L_REL]["consumers"],
            json!([
                "docs-astro/src/data/carousels.ts",
                "docs/src/a.md",
                "docs/src/b.mdx"
            ])
        );
        let hh = "docs/src/assets/axis/hd/harness-health-light-2560.webp";
        assert_eq!(
            doc["assets"][hh]["consumers"],
            json!(["docs-astro/src/data/carousels.ts", "docs/src/c.md"])
        );
        let tour = "crates/vox-gui/assets/tours/axis_hero_tour.webp";
        assert_eq!(
            doc["assets"][tour]["consumers"],
            json!([GUI_README]),
            "README-relative path"
        );
    }

    #[test]
    fn unlisted_screenshot_ref_fails() {
        let tmp = seed_valid_workspace();
        write_file_p(
            tmp.path(),
            "docs/src/a.md",
            b"![Nope](/assets/axis/hd/nope-light-1280.webp)\n",
        );
        let err = err_of(&tmp);
        assert!(
            err.contains("unlisted screenshot `docs/src/assets/axis/hd/nope-light-1280.webp`"),
            "got: {err}"
        );
    }

    #[test]
    fn relative_screenshot_path_in_a_docs_page_fails() {
        let tmp = seed_valid_workspace();
        write_file_p(
            tmp.path(),
            "docs/src/tutorials/t.md",
            b"![Urbs](../assets/axis/hd/urbs-civilization-light-1280.webp)\n",
        );
        let err = err_of(&tmp);
        assert!(
            err.contains("must be an absolute `/assets/...` path"),
            "got: {err}"
        );
    }

    #[test]
    fn unlisted_file_on_disk_in_a_screenshot_dir_is_an_orphan() {
        let tmp = seed_valid_workspace();
        write_file_p(tmp.path(), "docs/src/assets/axis/stray.webp", b"RIFF-stray");
        let err = err_of(&tmp);
        assert!(
            err.contains("orphan file `docs/src/assets/axis/stray.webp`"),
            "got: {err}"
        );
    }

    #[test]
    fn non_shot_without_a_consumer_is_an_orphan_entry_and_with_one_passes() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        add_diagram(root, None);
        write_fingerprint_in(root).unwrap();
        assert!(err_of(&tmp).contains(&format!("orphan entry: non_shots `{DIAGRAM}`")));
        write_file_p(root, "docs/src/a.md", b"![Arch](/assets/axis/arch.webp)\n");
        write_fingerprint_in(root).unwrap();
        check_in(root).expect("consumed non-shot passes");
    }

    #[test]
    fn identical_listed_files_that_are_not_mirrors_fail_but_declared_mirrors_pass() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(
            root,
            "docs/src/a.md",
            b"![A](/assets/axis/arch.webp)\n![B](/assets/axis/arch-copy.webp)\n",
        );
        write_file_p(
            root,
            "docs/src/assets/axis/arch-copy.webp",
            &fake_webp(800, 400, "diagram"),
        );
        add_diagram(root, None);
        edit_manifest(root, |d| {
            d["non_shots"].as_array_mut().unwrap().push(json!({
                "path": "docs/src/assets/axis/arch-copy.webp", "kind": "diagram", "reason": "t", "mirrors": []
            }));
        });
        write_fingerprint_in(root).unwrap();
        let err = err_of(&tmp);
        assert!(
            err.contains("duplicate screenshots")
                && err.contains("arch-copy.webp")
                && err.contains("arch.webp"),
            "got: {err}"
        );

        add_diagram(root, Some("docs/src/assets/axis/arch-copy.webp"));
        write_fingerprint_in(root).unwrap();
        check_in(root).expect("declared byte-identical mirror is not a duplicate");
    }

    #[test]
    fn mirror_whose_bytes_differ_from_its_source_fails() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        write_file_p(root, "docs/src/a.md", b"![A](/assets/axis/arch.webp)\n");
        write_file_p(
            root,
            "crates/vox-gui/assets/diagrams/arch.webp",
            &fake_webp(800, 400, "other"),
        );
        add_diagram(root, Some("crates/vox-gui/assets/diagrams/arch.webp"));
        write_fingerprint_in(root).unwrap();
        let err = err_of(&tmp);
        assert!(
            err.contains("mirror drift: `crates/vox-gui/assets/diagrams/arch.webp`"),
            "got: {err}"
        );
    }

    #[test]
    fn empty_or_missing_alt_on_a_screenshot_fails() {
        let tmp = seed_valid_workspace();
        write_file_p(
            tmp.path(),
            "docs/src/a.md",
            format!("![]({U_L})\n").as_bytes(),
        );
        write_file_p(
            tmp.path(),
            "docs/src/b.mdx",
            format!("<img src=\"{U_L}\" />\n<img src=\"{U_L}\" alt=\"  \" />\n").as_bytes(),
        );
        let err = err_of(&tmp);
        assert_eq!(err.matches("missing alt text").count(), 3, "got: {err}");
        assert!(err.contains("in docs/src/a.md") && err.contains("in docs/src/b.mdx"));
    }

    #[test]
    fn code_comments_archive_and_css_are_ignored_but_escapes_fail() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        let body = "```md\n![x](/assets/axis/hd/nope-light-1280.webp)\n```\n\
            Inline `<img src=\"/assets/axis/hd/nope2.webp\">` text.\n\
            <!-- ![c](/assets/axis/hd/nope3.webp) -->\n\
            | row | `background: url(../assets/axis/hd/nope4.webp)` |\n\
            <div style=\"background: url(/assets/axis/hd/nope5.webp)\"></div>\n";
        write_file_p(root, "docs/src/a.md", body.as_bytes());
        write_file_p(
            root,
            "docs/src/archive/old.md",
            b"![x](/assets/axis/hd/nope6.webp)\n",
        );
        write_fingerprint_in(root).unwrap();
        check_in(root).expect("code, comments, css and archive must not count");

        write_file_p(root, "docs/src/b.md", b"![Out](../../../outside.png)\n");
        let err = err_of(&tmp);
        assert!(
            err.contains(
                "docs/src/b.md: image path `../../../outside.png` escapes the repository root"
            ),
            "got: {err}"
        );
    }

    #[test]
    fn recorded_consumers_that_differ_from_computed_fail() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        edit_manifest(root, |d| {
            d["assets"][U_L_REL]["consumers"] = json!(["docs/src/bogus.md"])
        });
        let err = err_of(&tmp);
        assert!(
            err.contains(&format!("consumer drift for `{U_L_REL}`")),
            "got: {err}"
        );
        write_file_p(
            root,
            "docs/src/a.md",
            format!("![Urbs]({U_L})\n").as_bytes(),
        );
        assert!(
            err_of(&tmp).contains("consumer drift"),
            "a new page without re-stamping drifts"
        );
    }

    const MIRROR_SRC: &str = "docs/src/assets/axis/hd/mirrored-light-1280.webp";
    const MIRROR_DST: &str = "crates/vox-gui/assets/screens/mirrored.webp";

    /// Adds shot `mirrored` (light, 1280); `mirror` = README mirror declared; `readme` = README shows it.
    fn add_mirrored_shot(root: &std::path::Path, mirror: bool, readme: bool) {
        write_file_p(root, MIRROR_SRC, &fake_webp(1280, 800, "mirrored"));
        edit_manifest(root, |d| {
            let mut shot = json!({
                "id": "mirrored", "view": "harness-health", "state": "mirrored",
                "themes": ["light"], "outputs": [1280]
            });
            if mirror {
                shot["readme_mirror_themes"] = json!(["light"]);
            }
            d["shots"].as_array_mut().unwrap().push(shot);
        });
        if readme {
            let mut text = fs::read_to_string(root.join(GUI_README)).unwrap();
            text.push_str("<img src=\"assets/screens/mirrored.webp\" alt=\"Mirrored\" />\n");
            write_file_p(root, GUI_README, text.as_bytes());
        }
    }

    #[test]
    fn shot_theme_with_no_consumer_is_an_orphan_until_a_readme_mirror_shows_it() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        add_mirrored_shot(root, false, false);
        write_fingerprint_in(root).unwrap();
        let err = err_of(&tmp);
        assert!(
            err.contains("orphan shot theme: `mirrored` / `light`"),
            "got: {err}"
        );
        add_mirrored_shot_mirror(root);
        write_fingerprint_in(root).unwrap();
        check_in(root).expect("a README mirror consumes the shot theme");
    }

    /// Turn the already-added `mirrored` shot into a README-mirrored one.
    fn add_mirrored_shot_mirror(root: &std::path::Path) {
        edit_manifest(root, |d| {
            let shots = d["shots"].as_array_mut().unwrap();
            let s = shots.iter_mut().find(|s| s["id"] == "mirrored").unwrap();
            s["readme_mirror_themes"] = json!(["light"]);
        });
        write_file_p(root, MIRROR_DST, &fake_webp(1280, 800, "mirrored"));
        let mut text = fs::read_to_string(root.join(GUI_README)).unwrap();
        text.push_str("<img src=\"assets/screens/mirrored.webp\" alt=\"Mirrored\" />\n");
        write_file_p(root, GUI_README, text.as_bytes());
    }

    #[test]
    fn readme_mirror_missing_or_with_different_bytes_fails() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        add_mirrored_shot(root, true, true);
        write_file_p(root, MIRROR_DST, &fake_webp(1280, 800, "other bytes"));
        write_fingerprint_in(root).unwrap();
        let err = err_of(&tmp);
        assert!(
            err.contains(&format!("mirror drift: `{MIRROR_DST}`")),
            "got: {err}"
        );

        write_file_p(root, MIRROR_DST, &fake_webp(1280, 800, "mirrored"));
        write_fingerprint_in(root).unwrap();
        check_in(root).expect("byte-identical mirror shown by the README passes");

        fs::remove_file(root.join(MIRROR_DST)).unwrap();
        let err = err_of(&tmp);
        assert!(
            err.contains(&format!("missing mirror `{MIRROR_DST}`")),
            "got: {err}"
        );
    }

    #[test]
    fn pending_consumer_reason_waives_the_orphan_rule_but_a_blank_one_does_not() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        add_mirrored_shot(root, false, false);
        let set_pending = |reason: &str| {
            edit_manifest(root, |d| {
                let shots = d["shots"].as_array_mut().unwrap();
                let s = shots.iter_mut().find(|s| s["id"] == "mirrored").unwrap();
                s["pending_consumer"] = json!(reason);
            });
        };
        set_pending("  ");
        write_fingerprint_in(root).unwrap();
        assert!(err_of(&tmp).contains("orphan shot theme: `mirrored`"));
        set_pending("GUI layout bug; show once fixed");
        write_fingerprint_in(root).unwrap();
        check_in(root).expect("a stated reason keeps the unshown capture");
    }

    #[test]
    fn declared_mirror_that_no_readme_shows_is_unused() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        add_mirrored_shot(root, true, false);
        write_file_p(root, MIRROR_DST, &fake_webp(1280, 800, "mirrored"));
        write_file_p(
            root,
            "docs/src/a.md",
            b"![M](/assets/axis/hd/mirrored-light-1280.webp)\n",
        );
        write_fingerprint_in(root).unwrap();
        let err = err_of(&tmp);
        assert!(
            err.contains(&format!("unused mirror `{MIRROR_DST}`")),
            "got: {err}"
        );
    }

    #[test]
    fn unmirrored_file_in_the_readme_screens_dir_is_an_orphan() {
        let tmp = seed_valid_workspace();
        write_file_p(
            tmp.path(),
            "crates/vox-gui/assets/screens/old-1x.png",
            b"\x89PNG-stale",
        );
        let err = err_of(&tmp);
        assert!(
            err.contains("orphan file `crates/vox-gui/assets/screens/old-1x.png`"),
            "got: {err}"
        );
    }

    #[test]
    fn mirror_of_a_theme_the_shot_does_not_capture_is_rejected() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        add_mirrored_shot(root, true, true);
        edit_manifest(root, |d| {
            let shots = d["shots"].as_array_mut().unwrap();
            let s = shots.iter_mut().find(|s| s["id"] == "mirrored").unwrap();
            s["readme_mirror_themes"] = json!(["dark"]);
        });
        let err = err_of(&tmp);
        assert!(err.contains("readme_mirror_themes"), "got: {err}");
    }

    const REGISTRY_REL: &str = "crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts";

    #[test]
    fn registered_view_with_no_shot_is_a_surface_coverage_violation() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        let ts = fs::read_to_string(root.join(REGISTRY_REL)).unwrap();
        write_file_p(
            root,
            REGISTRY_REL,
            ts.replace("];", "  { viewKey: 'tasks', cliGroup: null },\n];")
                .as_bytes(),
        );
        let err = err_of(&tmp);
        assert!(
            err.contains("surface coverage") && err.contains("`tasks`"),
            "got: {err}"
        );
    }

    #[test]
    fn manifest_covering_every_registry_view_has_no_coverage_violation() {
        let tmp = seed_valid_workspace();
        let err = err_of(&tmp);
        assert!(!err.contains("surface coverage"), "got: {err}");
    }

    #[test]
    fn a_shot_for_the_missing_view_clears_the_coverage_violation() {
        let tmp = seed_valid_workspace();
        let root = tmp.path();
        let ts = fs::read_to_string(root.join(REGISTRY_REL)).unwrap();
        write_file_p(
            root,
            REGISTRY_REL,
            ts.replace("];", "  { viewKey: 'tasks', cliGroup: null },\n];")
                .as_bytes(),
        );
        for theme in ["light"] {
            let rel = format!("docs/src/assets/axis/hd/tasks-{theme}-1280.webp");
            write_file_p(root, &rel, &fake_webp(1280, 800, "tasks"));
        }
        edit_manifest(root, |d| {
            d["shots"].as_array_mut().unwrap().push(json!({
                "id": "tasks", "view": "tasks", "state": "default",
                "themes": ["light"], "outputs": [1280]
            }));
        });
        let err = err_of(&tmp);
        assert!(!err.contains("surface coverage"), "got: {err}");
    }
}
