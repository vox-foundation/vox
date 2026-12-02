//! Raster JPEG hero banners and live SVG spoke/challenger charts for Hugging Face Hub cards.
//!
//! Embeds the pre-generated 16:9 JPEG banners from `crates/vox-populi/assets/hub/`
//! (including `spokes-architecture.jpg`) and emits `assets/banner.jpg` (per-model card)
//! alongside `assets/overview.jpg`, `assets/spokes-architecture.jpg`, and
//! `assets/spokes-overview.svg` (index hub).

use super::CardContext;
use super::facts::RunRecords;
use super::spoke_reports::{ChallengerRow, PrefixKvSummary, SpokeReports};
use crate::mens::hub_repo::{family_of_model, size_of_pin};
use crate::mens::hub_sync::SizeSyncRow;

const OVERVIEW_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/overview.jpg"
));
const SPOKES_ARCHITECTURE_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/spokes-architecture.jpg"
));
const BANNER_0_8B_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/banner-0.8b.jpg"
));
const BANNER_2B_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/banner-2b.jpg"
));
const BANNER_4B_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/banner-4b.jpg"
));
const BANNER_9B_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/banner-9b.jpg"
));
const BANNER_27B_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/banner-27b.jpg"
));
const BANNER_GENERIC_JPG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hub/banner-generic.jpg"
));

/// Binary asset file written beside a rendered Hub markdown card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedAsset {
    pub rel_path: String,
    pub bytes: Vec<u8>,
}

fn resolved_family(cx: &CardContext<'_>) -> &'static str {
    let pin = cx.base_pin.trim();
    if !pin.is_empty()
        && !pin.eq_ignore_ascii_case("test-pin")
        && (pin.to_ascii_lowercase().contains("qwen3") || size_of_pin(pin).is_some())
    {
        family_of_model(pin)
    } else {
        family_of_model(cx.size)
    }
}

/// Select the per-model JPEG hero banner (`assets/banner.jpg`).
pub fn render_model_assets(cx: &CardContext<'_>, _rec: &RunRecords) -> Vec<RenderedAsset> {
    let size_upper = cx.size.trim().to_ascii_uppercase();
    let family = resolved_family(cx);
    let selected = match (family, size_upper.as_str()) {
        ("qwen3.5", "0.8B") => BANNER_0_8B_JPG,
        ("qwen3.5", "2B") => BANNER_2B_JPG,
        ("qwen3.5", "4B") => BANNER_4B_JPG,
        ("qwen3.5", "9B") => BANNER_9B_JPG,
        ("qwen3.8", "27B") => BANNER_27B_JPG,
        _ => BANNER_GENERIC_JPG,
    };
    vec![RenderedAsset {
        rel_path: "assets/banner.jpg".to_string(),
        bytes: selected.to_vec(),
    }]
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Generate `assets/spokes-overview.svg` comparing all evaluated bases across `agent_episodes`
/// and `rust_bench` alongside spoke gate status badges and Phase 570 Prefix-KV metrics.
pub(crate) fn render_spokes_overview_svg(
    challengers: &[ChallengerRow],
    prefix_kv: Option<&PrefixKvSummary>,
) -> String {
    let width = 920;
    let row_h = 64;
    let rows_count = challengers.len().max(1);
    let chart_top = 132;
    let footer_y = chart_top + rows_count * row_h + 26;
    let height = footer_y + 48;

    let mut out = String::with_capacity(4096);
    out.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-label="Vox Mens Spoke Baselines and Gate Status">"##
    ));
    out.push('\n');
    out.push_str(
        r##"  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#F7F3EA"/>
      <stop offset="100%" stop-color="#EFE8DA"/>
    </linearGradient>
    <linearGradient id="agentBar" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#3D9480"/>
      <stop offset="100%" stop-color="#2E7D6B"/>
    </linearGradient>
    <linearGradient id="rustBar" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#C9A45C"/>
      <stop offset="100%" stop-color="#9A7432"/>
    </linearGradient>
    <linearGradient id="disqBar" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#9C9182"/>
      <stop offset="100%" stop-color="#7A7063"/>
    </linearGradient>
  </defs>
"##,
    );
    out.push_str(&format!(
        r##"  <rect width="{width}" height="{height}" rx="14" fill="url(#bg)" stroke="#C5A566" stroke-width="1.5"/>
  <text x="28" y="38" fill="#231F1A" font-family="Georgia,'Times New Roman',serif" font-size="20" font-weight="700">Vox Mens — Domain Spokes, Challengers &amp; Blocking Gate Status</text>
  <text x="28" y="60" fill="#4A4238" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="12">Measured on agent_episodes (n=72) and rust_bench (n=40) · Blocking McNemar gate (alpha=0.05) holds regressed or non-significant adapters</text>
"##
    ));

    // Spoke status badges row (Vox marble, verdigris, antique gold, warm stone)
    let badges = [
        ("vox-lang: Published", "#2E7D6B", "#E6F2EE", 28, 168),
        ("harness: Gated Base", "#9A7432", "#FBF3E0", 206, 174),
        ("rust: Gated Base", "#9A7432", "#FBF3E0", 390, 152),
        ("embedder: Wired", "#2C5E6B", "#E8F1F2", 552, 148),
        ("decomposed: Retired", "#7A7063", "#EFEAE0", 710, 176),
    ];
    for (label, fg, bg, x, w) in badges {
        out.push_str(&format!(
            r##"  <rect x="{x}" y="74" width="{w}" height="24" rx="12" fill="{bg}" stroke="{fg}" stroke-width="1"/>
  <text x="{tx}" y="90" fill="{fg}" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11" font-weight="600" text-anchor="middle">{label}</text>
"##,
            tx = x + w / 2,
        ));
    }

    // Legend
    out.push_str(
        r##"  <rect x="28" y="108" width="12" height="10" rx="2" fill="url(#agentBar)"/>
  <text x="46" y="117" fill="#4A4238" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11">agent_episodes (n=72)</text>
  <rect x="200" y="108" width="12" height="10" rx="2" fill="url(#rustBar)"/>
  <text x="218" y="117" fill="#4A4238" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11">rust_bench (n=40)</text>
  <rect x="352" y="108" width="12" height="10" rx="2" fill="url(#disqBar)"/>
  <text x="370" y="117" fill="#7A7063" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11">Disqualified challenger</text>
"##,
    );

    let bar_x = 228;
    let bar_max_w = 460.0_f64;

    if challengers.is_empty() {
        out.push_str(&format!(
            r##"  <text x="28" y="{y}" fill="#4A4238" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="13">No spoke baseline report loaded in workspace (contracts/reports/mens-v97-spoke-baselines.json).</text>
"##,
            y = chart_top + 28
        ));
    } else {
        for (idx, row) in challengers.iter().enumerate() {
            let y = chart_top + idx * row_h;
            let agent_w = (row.agent_rate.clamp(0.0, 1.0) * bar_max_w).round() as usize;
            let rust_w = (row.rust_rate.clamp(0.0, 1.0) * bar_max_w).round() as usize;
            let agent_fill = if row.disqualified {
                "url(#disqBar)"
            } else {
                "url(#agentBar)"
            };
            let rust_fill = if row.disqualified {
                "url(#disqBar)"
            } else {
                "url(#rustBar)"
            };
            let name_color = if row.disqualified {
                "#7A7063"
            } else {
                "#231F1A"
            };
            let badge_text = if row.disqualified {
                "DISQUALIFIED"
            } else if idx == 0 {
                "9B LEADER"
            } else if row.short_name.contains("FrogNano") {
                "4B LEADER"
            } else {
                "MONO V2 HELD"
            };
            let badge_color = if row.disqualified {
                "#7A7063"
            } else if idx <= 1 {
                "#2E7D6B"
            } else {
                "#9A7432"
            };

            out.push_str(&format!(
                r##"  <line x1="28" y1="{y}" x2="{x2}" y2="{y}" stroke="#DDD2BC" stroke-width="1"/>
  <text x="28" y="{ny}" fill="{name_color}" font-family="Georgia,'Times New Roman',serif" font-size="13.5" font-weight="700">{name}</text>
  <text x="28" y="{ly}" fill="#7A7063" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="10">{lic} · {badge_text}</text>
  <rect x="{bar_x}" y="{ay}" width="{bw}" height="14" rx="4" fill="#E6DEC8"/>
  <rect x="{bar_x}" y="{ay}" width="{agent_w}" height="14" rx="4" fill="{agent_fill}"/>
  <text x="{atx}" y="{aty}" fill="#231F1A" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">{acell}</text>
  <rect x="{bar_x}" y="{ry}" width="{bw}" height="14" rx="4" fill="#E6DEC8"/>
  <rect x="{bar_x}" y="{ry}" width="{rust_w}" height="14" rx="4" fill="{rust_fill}"/>
  <text x="{atx}" y="{rty}" fill="#4A4238" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">{rcell}</text>
  <circle cx="888" cy="{cy}" r="5" fill="{badge_color}"/>
"##,
                x2 = width - 28,
                ny = y + 24,
                ly = y + 42,
                name = xml_escape(&row.short_name),
                lic = xml_escape(&row.license),
                ay = y + 12,
                bw = bar_max_w as usize,
                atx = bar_x + bar_max_w as usize + 12,
                aty = y + 23,
                acell = xml_escape(&row.agent_cell),
                ry = y + 32,
                rty = y + 43,
                rcell = xml_escape(&row.rust_cell),
                cy = y + 30,
            ));
        }
    }

    let footer_text = match prefix_kv {
        Some(pk) => format!(
            "Phase {} Prefix-KV + DeltaNet Cache: -{:.1}% p50 latency ({} ms -> {} ms, {:.2}x), {}/{} bit-exact greedy parity, {} prefix tokens reused",
            pk.phase,
            pk.p50_reduction_pct,
            pk.cold_p50_ms,
            pk.warm_p50_ms,
            pk.speedup_x,
            pk.exact_matches,
            pk.total_items,
            pk.prefix_tokens_reused
        ),
        None => "Generated from contracts/reports/mens-v97-*.json by vox mens hub sync".to_string(),
    };
    out.push_str(&format!(
        r##"  <rect x="28" y="{fy}" width="{fw}" height="32" rx="8" fill="#EFE8DA" stroke="#C5A566" stroke-width="1"/>
  <text x="42" y="{fty}" fill="#3E372E" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11.5" font-weight="500">{ft}</text>
</svg>
"##,
        fy = footer_y,
        fw = width - 56,
        fty = footer_y + 20,
        ft = xml_escape(&footer_text),
    ));
    out
}

/// Select the index overview JPEG hero banner (`assets/overview.jpg`), the multi-spoke schematic
/// (`assets/spokes-architecture.jpg`), and the live SVG spoke/challenger chart
/// (`assets/spokes-overview.svg`).
pub fn render_index_assets(
    _namespace: &str,
    _entries: &[(SizeSyncRow, RunRecords)],
) -> Vec<RenderedAsset> {
    let reports = SpokeReports::load_workspace();
    let challengers = reports.challenger_rows();
    let prefix_kv = reports.prefix_kv_summary();
    let spokes_svg = render_spokes_overview_svg(&challengers, prefix_kv.as_ref());
    vec![
        RenderedAsset {
            rel_path: "assets/overview.jpg".to_string(),
            bytes: OVERVIEW_JPG.to_vec(),
        },
        RenderedAsset {
            rel_path: "assets/spokes-architecture.jpg".to_string(),
            bytes: SPOKES_ARCHITECTURE_JPG.to_vec(),
        },
        RenderedAsset {
            rel_path: "assets/spokes-overview.svg".to_string(),
            bytes: spokes_svg.into_bytes(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn assert_valid_jpeg(bytes: &[u8], label: &str) {
        assert!(
            bytes.len() > 1024,
            "{label} JPEG unexpectedly small: {} bytes",
            bytes.len()
        );
        assert_eq!(
            &bytes[..3],
            &[0xFF, 0xD8, 0xFF],
            "{label} missing JPEG SOI header"
        );
        assert!(
            !bytes.windows(4).any(|w| w.eq_ignore_ascii_case(b"<svg")),
            "{label} must not contain inline SVG markup"
        );
    }

    #[test]
    fn nov_2026_rungs_emit_distinct_valid_jpeg_banners() {
        let cases = [
            (
                "0.8B",
                "Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17", // gitleaks:allow
            ),
            (
                "2B",
                "Qwen/Qwen3.5-2B@15852e8c16360a2fea060d615a32b45270f8a8fc", // gitleaks:allow
            ),
            (
                "4B",
                "Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a", // gitleaks:allow
            ),
            (
                "9B",
                "Qwen/Qwen3.5-9B@c202236235762e1c871ad0ccb60c8ee5ba337b9a", // gitleaks:allow
            ),
            (
                "27B",
                "Qwen/Qwen3.8-27B@37561816e66b5b9153b1b64c10968c18c1e6f4a0", // gitleaks:allow
            ),
        ];
        let rec = RunRecords::default();
        let mut seen = BTreeSet::new();
        for (size, pin) in cases {
            let cx = CardContext {
                size,
                base_pin: pin,
                namespace: "brbrainerd",
            };
            let assets = render_model_assets(&cx, &rec);
            assert_eq!(assets.len(), 1);
            assert_eq!(assets[0].rel_path, "assets/banner.jpg");
            assert_valid_jpeg(&assets[0].bytes, size);
            assert!(
                seen.insert(assets[0].bytes.clone()),
                "banner for {size} should be distinct"
            );
        }
        assert_eq!(seen.len(), 5);
    }

    #[test]
    fn legacy_and_unknown_rungs_fall_back_to_generic_banner() {
        let rec = RunRecords::default();
        let legacy_4b = render_model_assets(
            &CardContext {
                size: "4B",
                base_pin: "Qwen/Qwen3-4B@1cfa9a7208912126459214e8b04321603b3df60c", // gitleaks:allow
                namespace: "brbrainerd",
            },
            &rec,
        );
        let legacy_32b = render_model_assets(
            &CardContext {
                size: "32B",
                base_pin: "test-pin",
                namespace: "brbrainerd",
            },
            &rec,
        );
        assert_eq!(legacy_4b.len(), 1);
        assert_eq!(legacy_32b.len(), 1);
        assert_eq!(legacy_4b[0].rel_path, "assets/banner.jpg");
        assert_eq!(legacy_32b[0].rel_path, "assets/banner.jpg");
        assert_valid_jpeg(&legacy_4b[0].bytes, "legacy Qwen3-4B");
        assert_eq!(legacy_4b[0].bytes, BANNER_GENERIC_JPG);
        assert_eq!(legacy_32b[0].bytes, BANNER_GENERIC_JPG);
    }

    #[test]
    fn index_assets_emit_overview_jpeg_spokes_architecture_and_svg() {
        let assets = render_index_assets("brbrainerd", &[]);
        assert_eq!(assets.len(), 3);
        assert_eq!(assets[0].rel_path, "assets/overview.jpg");
        assert_valid_jpeg(&assets[0].bytes, "overview");
        assert_eq!(assets[0].bytes, OVERVIEW_JPG);

        assert_eq!(assets[1].rel_path, "assets/spokes-architecture.jpg");
        assert_valid_jpeg(&assets[1].bytes, "spokes-architecture");
        assert_eq!(assets[1].bytes, SPOKES_ARCHITECTURE_JPG);

        assert_eq!(assets[2].rel_path, "assets/spokes-overview.svg");
        let svg = std::str::from_utf8(&assets[2].bytes).expect("valid utf-8 svg");
        assert!(svg.starts_with("<svg "), "missing <svg root");
        assert!(svg.contains("</svg>"), "missing </svg> close");
        assert!(svg.contains("Qwen3.5-9B"), "missing Qwen3.5-9B in svg");
        assert!(svg.contains("FrogNano-4B-2609"), "missing FrogNano in svg");
        assert!(svg.contains("MiMo-9B"), "missing MiMo-9B in svg");
        assert!(svg.contains("84.7%"), "missing Qwen3.5-9B agent score");
        assert!(svg.contains("75.0%"), "missing Qwen3.5-9B rust score");
    }
}
