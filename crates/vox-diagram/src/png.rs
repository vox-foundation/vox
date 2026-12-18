//! PNG export: rasterise the deterministic SVG from [`crate::svg::render`] with `resvg`.
//!
//! The SVG paints with `var(--vd-*,FALLBACK)`, which resvg does not resolve, so each `var()` is
//! replaced by its literal fallback first (the light theme). Text uses system fonts.

/// Rasterise `svg` at `scale` (1.0 = SVG user units as pixels) to PNG bytes.
pub fn render_png(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    if !(scale.is_finite() && scale > 0.0 && scale <= 16.0) {
        return Err("scale must be in (0, 16]".to_owned());
    }
    let fonts = resvg::usvg::FontdbResolver::system();
    let resolvers = resvg::usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(
        &resolve_vars(svg),
        &resvg::usvg::Options::default(),
        &resolvers,
    )
    .map_err(|e| e.to_string())?;
    let size = tree.size();
    let w = (size.width() * scale).ceil() as u32;
    let h = (size.height() * scale).ceil() as u32;
    let mut pix =
        resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("image dimensions out of range")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    pix.encode_png().map_err(|e| e.to_string())
}

/// Replace every `var(NAME,FALLBACK)` with `FALLBACK` (fallbacks contain commas but no parens).
fn resolve_vars(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(i) = rest.find("var(--vd-") {
        out.push_str(&rest[..i]);
        let body = &rest[i + 4..];
        let Some(end) = body.find(')') else { break };
        out.push_str(body[..end].split_once(',').map_or("", |(_, f)| f));
        rest = &body[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Emit, ValidateOpts, validate};

    fn svg_of(src: &str) -> String {
        let v = validate(
            src,
            ValidateOpts {
                from_mermaid: false,
                emit: Some(Emit::Svg),
            },
        );
        v.emitted.expect("renders")
    }

    fn decode(png_bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut r = png::Decoder::new(std::io::Cursor::new(png_bytes))
            .read_info()
            .unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        (info.width, info.height, buf)
    }

    #[test]
    fn resolve_vars_uses_fallbacks() {
        assert_eq!(
            resolve_vars("a var(--vd-x,#fff) b var(--vd-f,A,B) c"),
            "a #fff b A,B c"
        );
    }

    #[test]
    fn renders_valid_png_scaled_with_dark_label_pixels() {
        let svg = svg_of("graph {\n    node a: \"Hello\"\n    node b: \"World\"\n    a -> b\n}\n");
        let dark_px = |px: &[u8]| {
            px.chunks(4)
                .filter(|p| p[3] > 200 && p[0] < 90 && p[1] < 90 && p[2] < 90)
                .count()
        };
        let (w1, h1, px1) = decode(&render_png(&svg, 1.0).unwrap());
        let bytes = render_png(&svg, 2.0).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let (w2, h2, px) = decode(&bytes);
        assert!(w1 > 0 && h1 > 0);
        assert!(w2.abs_diff(w1 * 2) <= 1 && h2.abs_diff(h1 * 2) <= 1);
        // Text-coloured (#1f2328) pixels exist; fills, strokes and edges are lighter.
        let (d1, d2) = (dark_px(&px1), dark_px(&px));
        assert!(d1 > 15, "labels did not render: {d1} dark pixels");
        // Themed fills resolved to their light fallbacks, not black.
        assert!(d1 * 20 < px1.len() / 4, "fills not resolved: {d1} dark");
        // Content (not just the canvas) scales: ~4x the area at 2x.
        assert!(d2 > d1 * 3, "content not scaled: {d1} -> {d2}");
    }

    #[test]
    fn resolve_vars_leaves_label_text_alone() {
        // User text such as "var(x)" or an unterminated "var(" is not a theme paint.
        assert_eq!(
            resolve_vars(">var(x) var(--vd-a,#fff) var(<"),
            ">var(x) #fff var(<"
        );
    }

    #[test]
    fn rejects_bad_scale() {
        assert!(render_png("<svg xmlns='http://www.w3.org/2000/svg'/>", 0.0).is_err());
    }
}
