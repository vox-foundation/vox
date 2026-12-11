---
title: "voxlang.org Reader Experience & Theme Rules (Wikiwand Lessons)"
description: "Which Wikiwand reading features voxlang.org should adopt, in priority order, and the theming rules plus ratchet test that keep agent-written CSS from drifting."
category: "Architecture SSOTs"
status: "current"
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-5-5"
---

# voxlang.org Reader Experience & Theme Rules (Wikiwand Lessons)

<!-- kb:summary -->
Wikiwand re-skins Wikipedia into a calmer reader: a sticky section index, a vertical tool rail,
related-article chips under the title, link hover previews, a summary card, and per-reader
appearance settings. This page ranks which of those features voxlang.org (the Starlight site in
`docs-astro/`) should adopt, says how each maps onto Starlight, and sets the theming rules that
stop AI-written styling from drifting. The rules are enforced by a ratchet test,
`docs-astro/tests/unit/theme-drift.test.mjs`, whose counts of literal colours, font sizes, font
families and `!important` may only go down.
<!-- /kb:summary -->

## 1. What Wikiwand actually does (observed 2026-12-10)

Observed in a live browser on the Python (programming language) article, desktop width:

| Feature | What it looks like |
|---|---|
| Sticky left section index | The article's own headings, current section highlighted; replaces the site nav entirely. |
| Vertical tool rail (right) | Icon-only column: search, language, save, appearance, "view on Wikipedia", AI assistant. |
| Related chips under the title | Two or three thumbnail pills (e.g. *Cython*, *History of Python*) before the first paragraph. |
| Link hover previews | Hovering an internal link shows a card with title, lead sentence and image. |
| Summary card (infobox) | Wikipedia's infobox restyled as a card, with collapsible tables ("Expand table"). |
| Typography | Serif display face for headings (IBM Plex Serif), neutral sans for body. |
| Appearance settings | Reader-chosen text size, theme and layout width, remembered per browser. |
| Image lightbox | Figures open full-screen. |
| Ads | Banner and video ads in the margins. **The anti-pattern: never copy this.** |

The page text could not be fetched by a non-browser agent (HTTP 403), so re-check with a real
browser rather than from memory when this table is revisited.

## 2. What voxlang.org should adopt, in order

voxlang.org already has the expensive half: a two-theme token palette, collapsible left nav and
TOC (`reader-layout.css`, `Sidebar.astro`, `PageSidebar.astro`), Pagefind search, and per-page
frontmatter (`description`, `status`, `topic`, `domain`, the `kb:summary` block). Most Wikiwand
features are thin views over data we already have.

| # | Feature | Why it matters for Vox docs | Starlight mapping | Data source |
|---|---|---|---|---|
| 1 | **Internal link hover previews** | Docs are dense with cross-links (crates, ADRs, SSOTs); a preview saves a page load per glance. | One small client script on same-origin links inside `.sl-markdown-content`; build emits a `previews.json` keyed by URL path. | `title`, `description`, `kb:summary`. |
| 2 | **"At a glance" card** under the H1 | Readers need status before trust: shipped vs. aspirational, stability, last change, source. | Override `PageTitle` or extend `Banner.astro`. | `status`, stability page, git date, `editLink`. |
| 3 | **Reader settings popover** | Long architecture pages; text size and width are personal. | Extend the existing inline `head` script that already stores sidebar/TOC state. | `localStorage` → `data-*` on `<html>`. |
| 4 | **Related chips** under the title | Guides readers sideways within a topic instead of back to the sidebar. | Same component as #2. | Same `topic`/`domain` taxonomy prefLabel. |
| 5 | **Reading progress on the TOC** | Shows where you are in a 3,000-word SSOT. | CSS-only bar inside `TableOfContents.astro`. | Scroll position. |
| 6 | **Diagram/image lightbox** | VoxDiagram SVGs are often too wide for the column. | Native `<dialog>` wrapping `svg.vd-diagram` and `img`. | None. |
| 7 | **Expandable wide tables** | Reference tables (CLI, env vars) overflow. | `<details>` or a max-height + "Expand" button. | None. |
| 8 | **Right tool rail** (icon column) | Gathers search, theme, "copy page for LLM", edit-on-GitHub into one place. | `PageSidebar.astro`. | `llms.txt` per page, `editLink`. |

**Shipped:** #1, as `docs-astro/src/components/LinkPreviews.astro` (mounted from `Banner.astro`)
over `/previews.json` (`src/pages/previews.json.ts`, built by `src/utils/link-previews.mjs`).
Descriptions that are generated filler ("Official documentation for …") are ignored, so a page
without a real description or `kb:summary` shows no card: writing those two fields is how a page
gets a useful preview.

**Skip:** accounts, bookmarks and history (need a backend; Pagefind and the browser cover it),
translation (no i18n content), an AI chat panel (needs an inference backend and a cost owner;
revisit after the `eval.voxlang.org` sandbox is stable), and ads.

Behaviour rules for #1, #3 and #6, so they are accessible from the start:

- Previews open on hover after 300 ms **and** on keyboard focus; close on `Escape`, on blur
  (keyboard-opened) or mouse-out (hover-opened, after a short grace so the pointer can move onto
  the card, per WCAG 1.4.13). Unrelated mouse movement never closes a keyboard-opened card.
  No preview on touch devices (`@media (hover: none)`), where a tap must just follow the link.
- Settings change **only** `data-*` attributes on `<html>` (`data-text-size="s|m|l"`,
  `data-measure="narrow|wide"`, existing `data-theme`); CSS reacts through token overrides.
- The lightbox is a native `<dialog>` so focus trapping and `Escape` come free.

## 3. Theming rules (anti-drift)

Measured on 2026-12-10, `docs-astro/src/` styles, components and pages outside the token
blocks held over 800 literal colours, about 100 literal font sizes and over 50 `!important`
(current numbers: `BASELINE` in the test below). Every one is a place where an agent picked a
value instead of a token, and where the two themes can disagree.

**R1. One token file.** Colours live only in the two blocks at the top of
`docs-astro/src/styles/reader-layout.css`: `:root` (dark, Basalt) and
`:root[data-theme='light']` (light, Carrara). Everything else uses `var(--sl-color-*)` or
`var(--vox-*)`. A new token is allowed only when no existing one fits, and it is added to
**both** blocks in the same change.

**R2. Fixed type system.** Four families: `--font-display` (Cinzel: site title and H1 only),
`--font-serif`, `--font-sans` (body), `--font-mono` (code). Sizes come from Starlight's
`--sl-text-*` scale. Body measure stays between 60 and 75 characters.

**R3. Fixed palette vocabulary.** Brass accent, ivory text, basalt and Carrara surfaces, with
emerald (success), oxblood (danger) and terracotta (`--vox-accent-secondary`) as the only
signal colours. Do not rename the theme or introduce a new named palette ("aurora", "neon",
"glass") in a change that is not explicitly about branding.

**R4. Reader state lives on `<html>`.** Theme, text size, width, sidebar and TOC state are
`data-*` attributes set by the inline head script. Components never read `localStorage` for
styling and never set inline colours from JavaScript.

**R5. No new `!important`.** Win specificity with Starlight's component overrides or a more
specific selector.

**R6. Where code goes.** Site-wide layout: `reader-layout.css`. Anything belonging to one
component: that component's scoped `<style>`. The `customCss` list in `astro.config.mjs` does not
grow without a reason in the PR description.

**R7. Motion.** Transitions of 200 ms or less, and none under `prefers-reduced-motion: reduce`.

**R8. Both themes, every time.** A visual change is checked in light and dark, with text
contrast at WCAG AA (4.5:1 body, 3:1 large text and UI). `reader-layout.spec.ts` (Playwright)
covers layout regressions.

## 4. Enforcement

`docs-astro/tests/unit/theme-drift.test.mjs` (run with
`node --test docs-astro/tests/unit/theme-drift.test.mjs`) does two things:

1. **Ratchet.** Counts literal colours (hex, colour functions, common named colours), font
   sizes (including `clamp()` and the `font:` shorthand), font families and `!important` in every
   `.css` and `.astro` file under `src/styles`, `src/components` and `src/pages`, subfolders
   included. Only the first dark and first light `:root` blocks and `@font-face` are exempt. Each
   count must equal its `BASELINE`: a new literal fails with a message naming the token to use,
   and a cleanup fails until the baseline is lowered in the same commit, so freed headroom can't
   be spent silently. Raising a baseline is not allowed; it defeats the test.
2. **Theme parity.** Every colour token in the dark block must also be defined in the light
   block.

The ratchet was checked by mutation: a planted `color: #ff0000`, `color: white`,
`font: 600 1rem/1.2 "Inter"`, `font-size: clamp(…)`, `oklab(…)` or `! important` (in a
subfolder) each raises its count, and removing one `!important` trips the lower-the-baseline check.

## 5. Checklist for an agent styling voxlang.org

1. Read §3 of this page.
2. Need a colour, size or font? Find the existing token in the two `:root` blocks first.
3. No token fits? Add one to **both** blocks, with a value for each theme.
4. Run the drift test; if a count dropped, lower its baseline.
5. Check the page in light and dark before calling it done.
