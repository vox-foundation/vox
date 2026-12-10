// Slide data for the Vox Axis live GUI tour carousel.
// Each slide pairs a 2880x1800 Playwright capture (1280w/2560w Light & Dark) with one concise
// architectural caption (<= 190 chars), its SURFACE_REGISTRY key, and a real CLI counterpart.

export interface CarouselSlide {
  id: string;
  tab: string;
  badge: string;
  title: string;
  /** Single architectural sentence (<= 190 chars) stating mechanism and concrete guarantee. */
  caption: string;
  /** Real SURFACE_REGISTRY viewKey in crates/vox-gui. */
  surfaceKey: string;
  /** True when the surface compiles directly from crates/vox-gui/vox_src/*.vox via VUV v2. */
  vuvSelfHosted?: boolean;
  cli: string;
  linkHref: string;
  linkLabel: string;
  /** Axis capture base name under /assets/axis/hd/ (light and dark, 1280 and 2560 wide). */
  image?: { base: string; alt: string };
  /** Optional captured terminal output when no raster frame is supplied. */
  code?: { text: string; note: string };
}

export const guiTour: CarouselSlide[] = [
  {
    id: 'topology',
    tab: '1. Topology',
    badge: 'VRBS ROMA',
    title: 'Walk workspace crates as a six-tier dependency city',
    caption:
      'Arranges all workspace crates across Kahn dependency tiers `L0` to `L5` (`vox graph`) with live git-churn heat so humans and agents inspect coupling before editing.',
    surfaceKey: 'gamify',
    cli: 'vox graph crate-map',
    linkHref: '/how-to/how-to-axis-workbench/#2-exploring-vrbs-roma--the-aqvaeductus-verification-cascade',
    linkLabel: 'Workbench guide',
    image: {
      base: 'urbs-civilization',
      alt: 'Vox Axis VRBS ROMA topology view rendering workspace crates as six architectural dependency layers with layer-health telemetry',
    },
  },
  {
    id: 'blast-radius',
    tab: '2. Blast radius',
    badge: 'Imperium',
    title: 'Inspect upstream providers and run affected-crate tests',
    caption:
      'Selecting any crate opens its upstream providers, downstream dependents, line diffs, and targeted `cargo nextest -p` slices so leaf edits skip full-workspace rebuilds.',
    surfaceKey: 'gamify',
    cli: 'vox graph crate-map',
    linkHref: '/how-to/how-to-axis-workbench/#2-exploring-vrbs-roma--the-aqvaeductus-verification-cascade',
    linkLabel: 'Blast-radius guide',
    image: {
      base: 'urbs-imperium-inspector',
      alt: 'Imperium blast-radius inspector displaying upstream providers, downstream dependents, and impacted test targets for a selected crate',
    },
  },
  {
    id: 'chat',
    tab: '3. Chat & CV',
    badge: 'Loquela + Visus',
    title: 'Tile parallel agents and verify every tool execution claim',
    caption:
      'Pairs single-row posture detents (`Free | Efficient | Balanced | Genius`) with `BLAKE3` tool receipts (`ADR-029`) and inline Stage-1 `$0` DOM/Axe visual repair receipts.',
    surfaceKey: 'chat',
    cli: 'vox chat',
    linkHref: '/how-to/how-to-axis-workbench/#3-real-time-loquela-posture-controls--keybinds',
    linkLabel: 'Chat controls',
    image: {
      base: 'chat-multidock',
      alt: 'Vox Axis multi-dock chat console showing posture controls, verified tool receipts, and a session inspector',
    },
  },
  {
    id: 'harness',
    tab: '4. Harness',
    badge: 'Aqvaeductus',
    title: 'Route local models first through four verification sluices',
    caption:
      'Dispatches turns across local `MENS`/`oMLX`, hybrid, and cloud tiers, requiring every candidate patch to clear AST parse, typecheck/VUV, stub audit, and targeted tests.',
    surfaceKey: 'harness',
    cli: 'vox mcp --profile developer',
    linkHref: '/how-to/how-to-ai-agents/',
    linkLabel: 'Agent harness',
    image: {
      base: 'harness',
      alt: 'Aqvaeductus verification cascade routing parallel agent turns through four deterministic sluice gates',
    },
  },
  {
    id: 'research',
    tab: '5. Research',
    badge: 'Socrates NLI',
    title: 'Preflight local canon before querying scholarly and web sources',
    caption:
      'Checks mounted KB shards prior to querying `OpenAlex`, `arXiv`, and `SearXNG`, scoring atomic claims with 3-tier Socrates NLI verdicts and mid-flight `+1 Wave` steering.',
    surfaceKey: 'research',
    cli: 'vox research run "..." --lane deep',
    linkHref: '/tutorials/tut-deep-research-and-scientia/',
    linkLabel: 'Research tutorial',
    image: {
      base: 'research',
      alt: 'Research studio displaying synthesis claims, Socrates NLI support badges, and retrieval wave controls',
    },
  },
  {
    id: 'memory',
    tab: '6. Memory',
    badge: 'HippoRAG KB',
    title: 'Query three isolated shards through four-leg hybrid recall',
    caption:
      'Fuses Tantivy BM25, dense vectors, AST cross-edges, and HippoRAG Personalized PageRank across `Vox Canon`, `~/.vox/library/`, and repo wikis with 4-tier prompt quarantine.',
    surfaceKey: 'memory',
    cli: 'vox kb status',
    linkHref: '/tutorials/tut-knowledgebase-and-openwiki/',
    linkLabel: 'Knowledge base',
    image: {
      base: 'memory',
      alt: 'Memory surface querying three isolated knowledge shards with trust-tier and provenance badges on each recall hit',
    },
  },
  {
    id: 'doc-studio',
    tab: '7. Doc Studio',
    badge: 'Non-modal dock',
    title: 'Revise docs beside the live workbench surface they describe',
    caption:
      'Opens a non-modal `Read | Split | Edit` right dock for `.md`, `.mdx`, `.yaml`, `.toml`, and `.vox` files checked by `vox-doc-pipeline` and healed inside `openwiki:auto` fences.',
    surfaceKey: 'memory',
    cli: 'vox ci wiki-sync --polyglot --heal',
    linkHref: '/tutorials/tut-knowledgebase-and-openwiki/#step-by-step-guide',
    linkLabel: 'OpenWiki guide',
    image: {
      base: 'doc-reader',
      alt: 'Non-modal Doc Studio drawer docked beside the Memory surface with Read, Split, and Edit controls',
    },
  },
  {
    id: 'publications',
    tab: '8. Publish',
    badge: '7-stage arXiv',
    title: 'Advance verified findings into hash-bound preprint archives',
    caption:
      'Tracks manuscripts across 7 readiness stages with ORCID/DOI validation and `SHA3-256`-bound human `ApprovalToken`s before emitting `arXiv.org` LaTeX + BibTeX `.tar.gz` bundles.',
    surfaceKey: 'publications',
    cli: 'vox scientia publication-preflight --publication-id <id>',
    linkHref: '/how-to/how-to-scientia-publication/',
    linkLabel: 'Scientia guide',
    image: {
      base: 'publications',
      alt: 'Scientia 7-stage publication pipeline displaying DOI, ORCID, approval digest status, and arXiv bundle readiness',
    },
  },
  {
    id: 'mens',
    tab: '9. MENS & oMLX',
    badge: 'Pure-Rust QLoRA',
    title: 'Fine-tune local Qwen adapters in Candle and serve via oMLX',
    caption:
      'Supervises pure-Rust Candle `--use-rslora` training (`0.8B` to `27B`), blocking 8 deterministic spokes, with a 16-suite held-out firewall and Apple Silicon `oMLX` export.',
    surfaceKey: 'mens',
    cli: 'vox mens train --preset qwen35_4b --backend qlora',
    linkHref: '/how-to/how-to-train-mens-macos-metal/',
    linkLabel: 'Metal & oMLX',
    image: {
      base: 'mens',
      alt: 'MENS foundry training and local oMLX model serving surface in Vox Axis',
    },
  },
  {
    id: 'self-hosted-vuv',
    tab: '10. GSD (.vox)',
    badge: 'VUV v2 self-hosted',
    title: 'Seven Vox Axis workbench decks compiled from .vox source',
    caption:
      'Compiles `GsdStudioView.vox` and six sibling decks from `crates/vox-gui/vox_src/*.vox` under 35 static VUV v2 layout, contrast, and typed-IPC rules (`vox ci gui-vuv-sync`).',
    surfaceKey: 'gsd',
    vuvSelfHosted: true,
    cli: 'vox ci gui-vuv-sync --check',
    linkHref: '/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026/',
    linkLabel: 'VUV v2 rules',
    image: {
      base: 'gsd',
      alt: 'GSD Phase and Roadmap Studio surface compiled directly from GsdStudioView.vox via VUV v2',
    },
  },
];

/** Retained empty stub so unused VoxSubsystemsCarousel.astro type-checks cleanly on disk. */
export const subsystems: CarouselSlide[] = [];
