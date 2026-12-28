//! CommonMark fenced code block tracker for in-place OpenWiki synchronization.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveFence {
    fence_char: char,
    len: usize,
    indent: usize,
    blockquote_depth: usize,
}

/// CommonMark fenced code block tracker.
///
/// Tracks 3+ `` ` `` or `~` fences (including fences inside list/blockquote/MDX containers),
/// enforces that backtick fence info strings contain no backticks, tracks opening blockquote
/// depth so `> ``` ` inside a non-quoted fence never closes it while fences inside blockquotes
/// close cleanly if a subsequent line leaves the blockquote, and closes only on a matching fence
/// character of length `>=` opener length with empty trailing text and indentation within `<= 3`
/// spaces of the opening container indent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeFenceTracker {
    active: Option<ActiveFence>,
}

impl CodeFenceTracker {
    /// Advance the tracker by one line. Returns `true` if `line` is a fence delimiter or
    /// lies inside a fenced code block.
    pub fn step(&mut self, line: &str) -> bool {
        let (bq_depth, stripped_bq) = strip_blockquote_prefix(line);

        if let Some(open) = self.active {
            if bq_depth < open.blockquote_depth {
                // Leaving the enclosing blockquote terminates any fence opened inside it;
                // fall through so this line is processed normally (and may open a new fence).
                self.active = None;
            } else if bq_depth > open.blockquote_depth {
                // Deeper blockquote prefix (e.g. `> ``` ` inside a non-quoted fence) is literal
                // content and must not close the outer fence.
                return true;
            } else {
                let indent = stripped_bq.bytes().take_while(|&b| b == b' ').count();
                let after_spaces = &stripped_bq[indent..];
                if indent <= open.indent + 3 {
                    let close_len = after_spaces
                        .bytes()
                        .take_while(|&b| b == open.fence_char as u8)
                        .count();
                    if close_len >= open.len && after_spaces[close_len..].trim().is_empty() {
                        self.active = None;
                    }
                }
                return true;
            }
        }

        let indent = stripped_bq.bytes().take_while(|&b| b == b' ').count();
        let after_spaces = &stripped_bq[indent..];
        let first = after_spaces.as_bytes().first().copied();
        if matches!(first, Some(b'`' | b'~')) {
            let fence_byte = first.unwrap();
            let fence_char = fence_byte as char;
            let len = after_spaces
                .bytes()
                .take_while(|&b| b == fence_byte)
                .count();
            if len >= 3 {
                let info = &after_spaces[len..];
                if fence_char == '`' && info.contains('`') {
                    return false;
                }
                self.active = Some(ActiveFence {
                    fence_char,
                    len,
                    indent,
                    blockquote_depth: bq_depth,
                });
                return true;
            }
        }
        false
    }

    /// Returns `true` if the tracker is currently inside an open fenced code block.
    #[must_use]
    pub fn is_in_fence(&self) -> bool {
        self.active.is_some()
    }
}

fn strip_blockquote_prefix(mut s: &str) -> (usize, &str) {
    let mut depth = 0usize;
    loop {
        let spaces = s.bytes().take_while(|&b| b == b' ').count();
        if spaces <= 3 && s.as_bytes().get(spaces) == Some(&b'>') {
            depth += 1;
            let after_gt = &s[spaces + 1..];
            s = after_gt.strip_prefix(' ').unwrap_or(after_gt);
        } else {
            return (depth, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_fence_tracker_respects_blockquote_depth() {
        // Non-quoted fence must NOT be closed by `> ``` `.
        let mut t1 = CodeFenceTracker::default();
        assert!(t1.step("```markdown"));
        assert!(t1.is_in_fence());
        assert!(t1.step("> ```"));
        assert!(
            t1.is_in_fence(),
            "`> ``` ` inside non-quoted fence must not close it"
        );
        assert!(t1.step("<!-- openwiki:auto:start id=\"fake\" -->"));
        assert!(t1.is_in_fence());
        assert!(t1.step("```"));
        assert!(!t1.is_in_fence());

        // Fence opened inside a blockquote must close when a line leaves the blockquote.
        let mut t2 = CodeFenceTracker::default();
        assert!(t2.step("> ```markdown"));
        assert!(t2.is_in_fence());
        assert!(t2.step("> <!-- openwiki:auto:start id=\"quoted-example\" -->"));
        assert!(t2.is_in_fence());
        // Dropping below blockquote depth terminates the quoted fence so this line is live prose.
        assert!(!t2.step("<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->"));
        assert!(!t2.is_in_fence());

        // Dropping below blockquote depth onto a new outer fence opens that new fence.
        let mut t3 = CodeFenceTracker::default();
        assert!(t3.step("> ```rust"));
        assert!(t3.is_in_fence());
        assert!(t3.step("~~~text"));
        assert!(t3.is_in_fence());
        assert!(t3.step("~~~"));
        assert!(!t3.is_in_fence());
    }
}
