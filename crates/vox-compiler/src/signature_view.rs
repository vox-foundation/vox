//! Deterministic signature-only view of source files (bodies elided, byte-stable).
//!
//! Replaces neural compression of code context: `.vox` goes through the real
//! lexer (comments dropped, bodies of `fn`/`workflow`/`activity`/`component`
//! replaced by `{ ... }`); `.rs` goes through `syn` + `prettyplease`.
//! Pure function of the input: same bytes in, same bytes out.

use crate::lexer::{lex, token::Token};

/// Files at or above this size default to the signature view in context reads.
pub const SIGNATURE_VIEW_THRESHOLD_BYTES: usize = 8 * 1024;

/// Signature view for `path` by extension (`.vox`, `.rs`); `None` for other
/// languages or an unparsable Rust file (caller falls back to the full text).
pub fn signature_view_for_path(path: &str, source: &str) -> Option<String> {
    if path.ends_with(".vox") {
        Some(vox_signature_view(source))
    } else if path.ends_with(".rs") {
        rust_signature_view(source)
    } else {
        None
    }
}

/// Default-on policy: opt-in below the threshold, automatic above it.
pub fn should_default_to_signature_view(len_bytes: usize) -> bool {
    len_bytes >= SIGNATURE_VIEW_THRESHOLD_BYTES
}

fn is_fn_like(t: &Token) -> bool {
    matches!(
        t,
        Token::Fn | Token::Workflow | Token::Activity | Token::Component
    )
}

/// `.vox` signature view: one output line per source line that holds tokens,
/// indented by block depth; fn-like bodies collapse to `{ ... }`.
pub fn vox_signature_view(source: &str) -> String {
    let src = vox_bounded_fs::normalize_text(source.to_owned());
    let toks = lex(&src);
    let line_of = |byte: usize| src[..byte].matches('\n').count();
    let mut out = String::new();
    let mut depth: usize = 0;
    let mut parens: usize = 0;
    let mut pending_fn = false;
    let mut elide_until: Option<usize> = None; // depth to return to
    let mut i = 0;
    while i < toks.len() && toks[i].token != Token::Eof {
        // One group = tokens whose span starts on the same source line.
        let line_no = line_of(toks[i].span.start);
        let mut j = i;
        while j < toks.len()
            && toks[j].token != Token::Eof
            && line_of(toks[j].span.start) == line_no
        {
            j += 1;
        }
        let indent = depth;
        let mut emit_to: Option<(usize, bool)> = None; // (end byte, elided?)
        for t in &toks[i..j] {
            if let Some(target) = elide_until {
                match t.token {
                    Token::LBrace => depth += 1,
                    Token::RBrace => {
                        depth = depth.saturating_sub(1);
                        if depth == target {
                            elide_until = None;
                        }
                    }
                    _ => {}
                }
                continue;
            }
            match t.token {
                Token::LParen => parens += 1,
                Token::RParen => parens = parens.saturating_sub(1),
                Token::LBrace if pending_fn && parens == 0 => {
                    pending_fn = false;
                    emit_to = Some((t.span.end, true));
                    elide_until = Some(depth);
                    depth += 1;
                    continue;
                }
                Token::LBrace => depth += 1,
                Token::RBrace => depth = depth.saturating_sub(1),
                ref tk if is_fn_like(tk) => pending_fn = true,
                _ => {}
            }
            emit_to = Some((t.span.end, false));
        }
        // A header wrapped onto the next line keeps `pending_fn`; anything else
        // (expression-bodied `fn`, `fn(..)` type) must not elide a later block.
        if parens == 0 && !matches!(toks[j - 1].token, Token::Arrow | Token::Comma) {
            pending_fn = false;
        }
        if let Some((end, elided)) = emit_to {
            for _ in 0..indent {
                out.push_str("  ");
            }
            out.push_str(&src[toks[i].span.start..end]);
            if elided {
                out.push_str(" ... }");
            }
            out.push('\n');
        }
        i = j;
    }
    out
}

/// `.rs` signature view via `syn`: fn/method bodies and const/static values
/// become `...`. `None` if the file does not parse.
pub fn rust_signature_view(source: &str) -> Option<String> {
    let mut file = syn::parse_file(source).ok()?;
    elide_items(&mut file.items);
    Some(prettyplease::unparse(&file).replace("__ELIDED__", "..."))
}

fn marker_block() -> syn::Block {
    syn::parse_str("{ __ELIDED__ }").expect("static block parses")
}

fn marker_expr() -> syn::Expr {
    syn::parse_str("__ELIDED__").expect("static expr parses")
}

fn elide_items(items: &mut [syn::Item]) {
    for item in items {
        match item {
            syn::Item::Fn(f) => *f.block = marker_block(),
            syn::Item::Const(c) => *c.expr = marker_expr(),
            syn::Item::Static(s) => *s.expr = marker_expr(),
            syn::Item::Mod(m) => {
                if let Some((_, inner)) = &mut m.content {
                    elide_items(inner);
                }
            }
            syn::Item::Impl(im) => {
                for ii in &mut im.items {
                    match ii {
                        syn::ImplItem::Fn(f) => f.block = marker_block(),
                        syn::ImplItem::Const(c) => c.expr = marker_expr(),
                        _ => {}
                    }
                }
            }
            syn::Item::Trait(tr) => {
                for ti in &mut tr.items {
                    if let syn::TraitItem::Fn(f) = ti
                        && f.default.is_some()
                    {
                        f.default = Some(marker_block());
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VOX: &str = "import std.http\n\n@table\ntype Task {\n  id: int\n  title: str\n}\n\n// secret comment SECRET_COMMENT\n@mcp.tool\nfn add(a: int, b: int) -> int {\n  let hidden = a + b\n  if hidden > 0 {\n    return hidden\n  }\n  return 0\n}\n\nfn two(\n  x: int,\n) -> int {\n  let LEAK_TWO = 1\n  return x\n}\n";

    #[test]
    fn vox_view_elides_bodies_keeps_signatures_and_is_stable() {
        let v = vox_signature_view(VOX);
        assert!(v.contains("@table"), "{v}");
        assert!(v.contains("title: str"), "table fields kept: {v}");
        assert!(v.contains("fn add(a: int, b: int) -> int { ... }"), "{v}");
        assert!(v.contains("-> int { ... }"), "{v}");
        for leak in ["hidden", "LEAK_TWO", "return", "SECRET_COMMENT"] {
            assert!(!v.contains(leak), "leaked {leak}: {v}");
        }
        assert_eq!(v, vox_signature_view(VOX));
        assert_eq!(v, vox_signature_view(&VOX.replace('\n', "\r\n")));
        assert!(v.len() < VOX.len());
    }

    #[test]
    fn rust_view_elides_bodies_and_is_stable() {
        let src = "use std::fmt;\npub struct A { pub x: u32 }\nimpl A {\n    pub fn get(&self) -> u32 { let LEAK = 1; self.x + LEAK }\n}\npub const K: u32 = 41 + 1;\npub fn free(a: u32) -> u32 { let SECRET = a; SECRET }\n";
        let v = rust_signature_view(src).unwrap();
        assert!(v.contains("pub fn get(&self) -> u32"), "{v}");
        assert!(v.contains("pub fn free(a: u32) -> u32"), "{v}");
        assert!(v.contains("pub x: u32"), "{v}");
        for leak in ["LEAK", "SECRET", "41"] {
            assert!(!v.contains(leak), "leaked {leak}: {v}");
        }
        assert_eq!(Some(v), rust_signature_view(src));
        assert!(rust_signature_view("fn (").is_none());
    }

    #[test]
    fn path_dispatch_and_threshold() {
        assert!(signature_view_for_path("a.vox", VOX).is_some());
        assert!(signature_view_for_path("a.txt", "x").is_none());
        assert!(!should_default_to_signature_view(100));
        assert!(should_default_to_signature_view(
            SIGNATURE_VIEW_THRESHOLD_BYTES
        ));
    }
}
