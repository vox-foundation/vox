/**
 * Per-capture in-page audits. Each function is passed to page.evaluate(fn)
 * — Playwright serializes the SOURCE, so keep them fully self-contained.
 */

export interface IconIssue {
  kind: 'zero-size-svg' | 'empty-svg' | 'broken-img';
  id: string;
  testid: string;
  selectorHint: string;
}

export function auditIconsInPage(): IconIssue[] {
  const issues: IconIssue[] = [];
  // getAttribute('class'): el.className is an SVGAnimatedString on SVG.
  const hint = (el: Element) =>
    `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ''}.${(el.getAttribute('class') || '').split(/\s+/)[0]}`;
  for (const svg of Array.from(document.querySelectorAll('svg'))) {
    if (
      svg.closest('details:not([open]), .sr-only, [hidden]') ||
      svg.classList.contains('react-flow__edges')
    ) {
      continue;
    }
    let hiddenByCss = false;
    let cur: Element | null = svg;
    while (cur) {
      if (window.getComputedStyle(cur).display === 'none') {
        hiddenByCss = true;
        break;
      }
      cur = cur.parentElement;
    }
    const r = svg.getBoundingClientRect();
    const drawable = svg.querySelector('path, circle, ellipse, rect, line, polyline, polygon, use, text');
    if (!drawable) {
      issues.push({ kind: 'empty-svg', id: svg.id, testid: svg.getAttribute('data-testid') ?? '', selectorHint: hint(svg) });
    } else if (!hiddenByCss && (r.width === 0 || r.height === 0)) {
      issues.push({ kind: 'zero-size-svg', id: svg.id, testid: svg.getAttribute('data-testid') ?? '', selectorHint: hint(svg) });
    }
  }
  for (const img of Array.from(document.querySelectorAll('img'))) {
    if (img.complete && img.naturalWidth === 0) {
      issues.push({ kind: 'broken-img', id: img.id, testid: img.getAttribute('data-testid') ?? '', selectorHint: hint(img) });
    }
  }
  return issues;
}

export interface OverflowReport {
  bodyHorizontalOverflowPx: number;
  scrollHostHorizontalOverflowPx: number;
  contentHeightPx: number;
}

export function auditOverflowInPage(): OverflowReport {
  const body = document.body;
  const host = document.querySelector('[data-testid="surface-scroll-host"]') as HTMLElement | null;
  return {
    bodyHorizontalOverflowPx: Math.max(0, body.scrollWidth - body.clientWidth),
    scrollHostHorizontalOverflowPx: host ? Math.max(0, host.scrollWidth - host.clientWidth) : 0,
    contentHeightPx: Math.max(body.scrollHeight, document.documentElement.scrollHeight),
  };
}

export interface DomQualityReport {
  outerOverflowPx: number;
  scrollHostOverflowPx: number;
  clippedInteractiveCount: number;
  overlappingControlPairs: number;
  unstyledNativeSelectCount: number;
  lightThemeContrastLeakCount: number;
  controlHeightSpreadPx: number;
  rawEmojiCount: number;
  unlitLandmarkCount: number;
  missingDockPanelIds: string[];
  viewportCoverageRatio: number;
  composerToolbarRowCount: number;
  composerToolbarHeightPx: number;
  duplicateControlGroupCount: number;
  skeletonCount: number;
  rawBacktickCount: number;
  digitalColorLeakCount: number;
  chartPanelFillRatio: number;
  bracketedLabelCount: number;
  statusBarClippedSegmentCount: number;
  sidebarTruncatedLabelCount: number;
  surfaceToolbarHeightSpreadPx: number;
  unreadableSmallFontCount: number;
  discoveredSubTabLabels: string[];
  discoveredPopoverTriggers: string[];
  distinctFontFamilyCount: number;
  distinctFontSizeCount: number;
  hardUnbeveledEdgeCount: number;
  skyBlueBrassClashCount: number;
  missingSurfaceBackdrop: number;
  friezeBannerAsset: string;
  hasRecessedTerminalWell: boolean;
  jargonLeakCount: number;
  surfaceBackdropAsset: string;
  surfaceDomain: string;
  hoveringTextBoxCount: number;
  genericFrescoOrDialCount: number;
  headerChromeHeightPx: number;
  aboveFoldContentRatio: number;
  whitespaceWasteRatio: number;
  crampedTextSpreadCount: number;
  hasOneClickChatDock: boolean;
}

/**
 * Self-contained in-page DOM quality audit for dynamic all-surface CV Flywheel
 * and 6-pillar UI review (`page.evaluate(auditDomQualityInPage, surfaceId)`).
 */
export function auditDomQualityInPage(surfId: string): DomQualityReport {
  const docEl = document.documentElement;
  const isXtermHelper = (el: Element): boolean => el.classList.contains('xterm-helper-textarea');
  const isTerminalWellEl = (el: Element): boolean =>
    isXtermHelper(el) || Boolean(el.closest('.xterm, [data-terminal-well="true"]'));
  const outerOverflowPx = Math.max(0, Math.round(docEl.scrollWidth - window.innerWidth));
  const scrollHost =
    (document.querySelector('[data-testid="surface-scroll-host"]') as HTMLElement | null) ??
    (document.querySelector('main') as HTMLElement | null);
  const scrollHostOverflowPx = scrollHost ? Math.max(0, Math.round(scrollHost.scrollWidth - scrollHost.clientWidth)) : 0;

  const visibleButtons = Array.from(
    document.querySelectorAll<HTMLElement>('button, select, [role="button"], [role="radio"]'),
  ).filter((el) => {
    if (isXtermHelper(el)) return false;
    const style = window.getComputedStyle(el);
    const r = el.getBoundingClientRect();
    const opacity = style.opacity === '' ? 1 : Number(style.opacity);
    return style.display !== 'none' && style.visibility !== 'hidden' && opacity > 0 && r.width > 2 && r.height > 2;
  });

  let clippedInteractiveCount = 0;
  for (const el of visibleButtons) {
    const style = window.getComputedStyle(el);
    const r = el.getBoundingClientRect();
    const inDialog = Boolean(el.closest('[role="dialog"]'));
    const railAncestor = el.closest('[data-testid="chat-execution-rail"], [data-testid="context-window-meter"]');
    const railRect = railAncestor ? railAncestor.getBoundingClientRect() : null;
    const overflowsRailRight = railRect != null && r.right > railRect.right + 2;
    const isTruncatedCompactButton =
      el.tagName === 'BUTTON' && r.width < 120 && el.scrollWidth > el.clientWidth + 4 && !el.hasAttribute('data-allow-ellipsis') && !el.closest('nav');
    let overflowsHiddenAncestor = false;
    if (!el.closest('nav')) {
      let anc: HTMLElement | null = el.parentElement;
      while (anc && anc !== document.body && anc !== document.documentElement) {
        const ancStyle = window.getComputedStyle(anc);
        const ovX = ancStyle.overflowX || ancStyle.overflow;
        if (ovX === 'hidden' || ovX === 'clip' || ancStyle.overflow === 'hidden' || ancStyle.overflow === 'clip') {
          const ancRect = anc.getBoundingClientRect();
          if (ancRect.width > 4 && (r.left < ancRect.left - 2 || r.right > ancRect.right + 2)) {
            overflowsHiddenAncestor = true;
            break;
          }
        }
        anc = anc.parentElement;
      }
    }
    if (
      ((style.overflowX === 'hidden' || style.overflowX === 'clip') && el.scrollWidth > el.clientWidth + 4 && style.textOverflow !== 'ellipsis') ||
      (inDialog && el.scrollWidth > el.clientWidth + 4) ||
      overflowsRailRight ||
      overflowsHiddenAncestor ||
      isTruncatedCompactButton
    ) {
      clippedInteractiveCount++;
    }
  }

  const allSelects = Array.from(document.querySelectorAll('select')).filter((s) => {
    if (isXtermHelper(s)) return false;
    const st = window.getComputedStyle(s);
    const r = s.getBoundingClientRect();
    return st.display !== 'none' && st.visibility !== 'hidden' && r.width > 4 && r.height > 4;
  });
  let unstyledNativeSelectCount = 0;
  for (const s of allSelects) {
    if (window.getComputedStyle(s).appearance !== 'none' && !s.dataset.unifiedKnob) unstyledNativeSelectCount++;
  }

  const activeTheme = (docEl.dataset.theme || 'arcane').toLowerCase();
  const isLightModeTheme =
    activeTheme === 'arcane' || activeTheme === 'glacier' || activeTheme === 'travertine';
  let lightThemeContrastLeakCount = 0;
  if (docEl.dataset.theme !== 'travertine') {
    for (const el of Array.from(document.querySelectorAll<HTMLElement>('main span, main div, main button, main p'))) {
      if (isTerminalWellEl(el)) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 12 || r.height < 12 || (el.textContent || '').trim().length === 0) continue;
      if (el.closest('.react-flow__controls, [data-theme-preview], [data-roman-frieze="true"], [data-roman-gauge="true"], [data-roman-wax-seal="true"], [data-roman-medallion="true"], .vox-marble-tablet')) continue;
      const style = window.getComputedStyle(el);
      const m = style.backgroundColor.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/);
      const fgMatch = style.color.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
      const fgRed = fgMatch ? Number(fgMatch[1]) : 255;
      const fgGreen = fgMatch ? Number(fgMatch[2]) : 255;
      const fgBlue = fgMatch ? Number(fgMatch[3]) : 255;
      const fgLuma = fgMatch ? 0.2126 * fgRed + 0.7152 * fgGreen + 0.0722 * fgBlue : 255;
      if (m) {
        const red = Number(m[1]), green = Number(m[2]), blue = Number(m[3]);
        const alpha = m[4] !== undefined ? Number(m[4]) : 1;
        const isWarmMarble = red >= green && green >= blue && red - blue >= 10;
        if (!isLightModeTheme && alpha > 0.65 && red > 215 && green > 215 && blue > 215 && !isWarmMarble && fgLuma > 110) {
          lightThemeContrastLeakCount++;
        } else if (isLightModeTheme && (alpha <= 0.1 || (0.2126 * red + 0.7152 * green + 0.0722 * blue) > 180)) {
          const isCreamHex =
            (fgRed === 243 && fgGreen === 229 && fgBlue === 171) ||
            (fgRed === 214 && fgGreen === 206 && fgBlue === 191) ||
            (fgRed === 200 && fgGreen === 185 && fgBlue === 158);
          if (isCreamHex) {
            lightThemeContrastLeakCount++;
          }
        }
      }
    }
  }

  const composerRoot = document.querySelector('[data-testid="loquela-composer"]');
  let controlHeightSpreadPx = 0, overlappingControlPairs = 0, composerToolbarRowCount = 0, composerToolbarHeightPx = 0;
  if (composerRoot) {
    const barControls = Array.from(composerRoot.querySelectorAll<HTMLElement>('[data-loquela-toolbar-item="true"]')).filter((el) => {
      const r = el.getBoundingClientRect();
      return r.width > 8 && r.height > 8 && !el.closest('[role="dialog"]');
    });
    if (barControls.length > 0) {
      const rects = barControls.map((c) => c.getBoundingClientRect());
      composerToolbarHeightPx = Math.round(Math.max(...rects.map((r) => r.bottom)) - Math.min(...rects.map((r) => r.top)));
      const rowTops: number[] = [];
      for (const r of rects) if (!rowTops.some((t) => Math.abs(t - r.top) <= 12)) rowTops.push(r.top);
      composerToolbarRowCount = rowTops.length;
    }
    if (barControls.length >= 2) {
      const heights = barControls.map((c) => Math.round(c.getBoundingClientRect().height));
      controlHeightSpreadPx = Math.max(...heights) - Math.min(...heights);
      for (let i = 0; i < barControls.length; i++) {
        for (let j = i + 1; j < barControls.length; j++) {
          if (barControls[i]!.contains(barControls[j]!) || barControls[j]!.contains(barControls[i]!)) continue;
          const a = barControls[i]!.getBoundingClientRect(), b = barControls[j]!.getBoundingClientRect();
          if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 2 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2) {
            overlappingControlPairs++;
          }
        }
      }
    }
  }

  const visibleClippedRect = (el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    let left = r.left;
    let top = r.top;
    let right = r.right;
    let bottom = r.bottom;
    if (window.innerWidth > 0 && window.innerHeight > 0) {
      left = Math.max(left, 0);
      top = Math.max(top, 0);
      right = Math.min(right, window.innerWidth);
      bottom = Math.min(bottom, window.innerHeight);
    }
    for (let anc = el.parentElement; anc && anc !== document.body; anc = anc.parentElement) {
      const st = window.getComputedStyle(anc);
      const clipX = st.overflowX === 'auto' || st.overflowX === 'scroll' || st.overflowX === 'hidden' || st.overflowX === 'clip';
      const clipY = st.overflowY === 'auto' || st.overflowY === 'scroll' || st.overflowY === 'hidden' || st.overflowY === 'clip';
      if (!clipX && !clipY) continue;
      const ar = anc.getBoundingClientRect();
      if (ar.width <= 0 || ar.height <= 0) continue;
      if (clipX) {
        left = Math.max(left, ar.left);
        right = Math.min(right, ar.right);
      }
      if (clipY) {
        top = Math.max(top, ar.top);
        bottom = Math.min(bottom, ar.bottom);
      }
    }
    return { left, top, right, bottom, width: right - left, height: bottom - top };
  };

  const mainCtas = Array.from(document.querySelectorAll<HTMLElement>('main [data-testid="open-chat-cta"], main button[aria-expanded]'))
    .filter((el) => !isXtermHelper(el))
    .map((el) => ({ el, rect: visibleClippedRect(el) }))
    .filter(({ rect }) => rect.width > 8 && rect.height > 8);
  for (let i = 0; i < mainCtas.length; i++) {
    for (let j = i + 1; j < mainCtas.length; j++) {
      const { el: elA, rect: a } = mainCtas[i]!;
      const { el: elB, rect: b } = mainCtas[j]!;
      if (elA.contains(elB) || elB.contains(elA)) continue;
      if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 2 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2) {
        overlappingControlPairs++;
      }
    }
  }

  const bannedGlyphRe =
    /[\p{Extended_Pictographic}\u{2600}-\u{27BF}\u{23F0}-\u{23FE}\u{25A0}-\u{25FF}\u{2197}\u{21BA}-\u{21C4}\u{21E2}\u{2B06}\u{2302}\u{2442}\u{2295}\u{21B5}\u{23CE}\u{21E5}]/gu;
  const glyphScanRoots = Array.from(
    document.querySelectorAll<HTMLElement>('main, header, footer, [data-radix-popper-content-wrapper], [role="dialog"], [role="listbox"], [role="menu"]'),
  );
  const isVisibleForGlyphScan = (el: HTMLElement): boolean => {
    if (el.classList.contains('sr-only') || isXtermHelper(el)) return false;
    const st = window.getComputedStyle(el);
    if (st.display === 'none' || st.visibility === 'hidden' || Number(st.opacity) === 0) return false;
    if (st.display === 'contents') return el.parentElement ? isVisibleForGlyphScan(el.parentElement) : false;
    const r = el.getBoundingClientRect();
    return r.width >= 4 && r.height >= 4;
  };
  let rawEmojiCount = 0;
  const scannedTextNodes = new Set<Node>();
  for (const root of glyphScanRoots) {
    for (const el of [root, ...Array.from(root.querySelectorAll<HTMLElement>('*'))]) {
      if (!isVisibleForGlyphScan(el)) continue;
      for (const child of Array.from(el.childNodes)) {
        if (child.nodeType !== Node.TEXT_NODE || scannedTextNodes.has(child)) continue;
        scannedTextNodes.add(child);
        const matches = (child.nodeValue || '').match(bannedGlyphRe);
        if (matches) rawEmojiCount += matches.length;
      }
    }
  }

  let bracketedLabelCount = 0;
  for (const btn of visibleButtons) {
    if (btn.tagName === 'BUTTON' && /^\[\s*[^\]]{2,}\s*\]$/.test((btn.textContent || '').trim())) bracketedLabelCount++;
  }

  let statusBarClippedSegmentCount = 0;
  const statusBarRoot = document.querySelector<HTMLElement>('[data-testid="bottom-status-bar"]') ?? document.querySelector<HTMLElement>('footer');
  if (statusBarRoot) {
    const scrollStrips = Array.from(statusBarRoot.querySelectorAll<HTMLElement>('div')).filter((d) => {
      const st = window.getComputedStyle(d);
      return st.overflowX === 'auto' || st.overflowX === 'scroll' || st.overflowX === 'hidden';
    });
    for (const strip of scrollStrips) {
      if (strip.clientWidth > 40 && strip.scrollWidth > strip.clientWidth + 4) statusBarClippedSegmentCount++;
      const sr = strip.getBoundingClientRect();
      if (sr.width <= 40) continue;
      for (const child of Array.from(strip.querySelectorAll<HTMLElement>('button'))) {
        const cr = child.getBoundingClientRect();
        if (cr.width > 2 && (cr.right > sr.right + 2 || cr.left < sr.left - 2)) statusBarClippedSegmentCount++;
      }
    }
  }

  let sidebarTruncatedLabelCount = 0;
  const navEl = document.querySelector<HTMLElement>('nav');
  if (navEl && navEl.getBoundingClientRect().width >= 120) {
    for (const lbl of Array.from(navEl.querySelectorAll<HTMLElement>('span, div, p'))) {
      if (lbl.children.length > 0 || (lbl.textContent || '').trim().length === 0) continue;
      if (lbl.hasAttribute('data-allow-ellipsis') || lbl.closest('[data-allow-ellipsis="true"]')) continue;
      if (lbl.getBoundingClientRect().width > 4 && lbl.scrollWidth > lbl.clientWidth + 3) sidebarTruncatedLabelCount++;
    }
  }

  const chartRatios: number[] = [];
  const braidSvg = document.querySelector<HTMLElement>('[data-testid="harness-agent-braid"]')?.querySelector('svg');
  if (braidSvg && braidSvg.getBoundingClientRect().width > 60) {
    const sr = braidSvg.getBoundingClientRect();
    const prs = Array.from(braidSvg.querySelectorAll('path')).map((p) => p.getBoundingClientRect()).filter((r) => r.width > 2);
    if (prs.length > 0) {
      chartRatios.push(Math.min(1, Math.max(0, (Math.max(...prs.map((r) => r.right)) - Math.min(...prs.map((r) => r.left))) / sr.width)));
    }
  }
  for (const card of Array.from(document.querySelectorAll<HTMLElement>('main .vox-marble-tablet, main [data-cv-kpi-card="true"]'))) {
    const cr = card.getBoundingClientRect();
    if (cr.width < 120 || cr.height < 36) continue;
    const sparkSvg = card.querySelector<SVGSVGElement>('svg[data-cv-sparkline="true"], svg[viewBox="0 0 60 18"]');
    if (sparkSvg && sparkSvg.getBoundingClientRect().width > 4) {
      chartRatios.push(Math.min(1, Math.max(0, sparkSvg.getBoundingClientRect().width / Math.max(1, cr.width - 16))));
    }
  }
  for (const ch of Array.from(document.querySelectorAll<HTMLElement>('main [data-cv-chart="true"]'))) {
    const cr = ch.getBoundingClientRect(), pr = ch.parentElement?.getBoundingClientRect();
    if (cr.width > 20 && pr && pr.width > 60) chartRatios.push(Math.min(1, Math.max(0, cr.width / Math.max(1, pr.width - 24))));
  }
  const chartPanelFillRatio = chartRatios.length > 0 ? Number((chartRatios.reduce((a, v) => a + v, 0) / chartRatios.length).toFixed(3)) : 1;

  const landmarkBadges = Array.from(document.querySelectorAll('[data-urbs-landmark-state]'));
  let unlitLandmarkCount = landmarkBadges.filter((el) => el.getAttribute('data-urbs-landmark-state') === 'unlit').length;
  if ((surfId === 'urbs-civilization' || surfId === 'gamify') && landmarkBadges.length === 0) {
    if (document.querySelectorAll('[data-testid="urbs-citizen-sprite"]').length === 0) unlitLandmarkCount = 2;
  }

  const missingDockPanelIds: string[] = [];
  const panelsMenu = document.querySelector('[aria-label="Workspace panels"]');
  if (panelsMenu) {
    const menuText = (panelsMenu.textContent || '').toLowerCase();
    if (!menuText.includes('terminal')) missingDockPanelIds.push('terminal');
    if (!menuText.includes('civilization') && !menuText.includes('urbs')) missingDockPanelIds.push('urbs');
  }

  const mainRect = document.querySelector('main')?.getBoundingClientRect();
  const viewportArea = Math.max(1, window.innerWidth * window.innerHeight);
  const viewportCoverageRatio = Number(Math.min(1, (mainRect ? mainRect.width * mainRect.height : viewportArea * 0.75) / viewportArea).toFixed(3));

  let duplicateControlGroupCount = 0;
  const checkDupPair = (selA: string, selB: string) => {
    const a = document.querySelector<HTMLElement>(selA), b = document.querySelector<HTMLElement>(selB);
    if (!a || !b) return;
    const r1 = a.getBoundingClientRect(), r2 = b.getBoundingClientRect();
    if (r1.width > 4 && r1.height > 4 && r2.width > 4 && r2.height > 4) duplicateControlGroupCount++;
  };
  checkDupPair('[data-testid="kb-context-inspector-toggle"]', '[data-testid="execution-rail-context-pins"]');
  checkDupPair('nav [data-testid="sidebar-child-list"]', '[data-testid="breadcrumb-child-tabs"]');

  const discoveredSubTabLabels = Array.from(document.querySelectorAll<HTMLElement>('main [role="tab"], main [data-cv-subsurface]'))
    .filter((el) => el.getBoundingClientRect().width > 4 && el.getBoundingClientRect().height > 4)
    .map((el) => (el.textContent || el.getAttribute('aria-label') || '').trim())
    .filter((l) => l.length > 0);

  const discoveredPopoverTriggers = Array.from(
    document.querySelectorAll<HTMLElement>('main [data-cv-popover-trigger], main button[aria-haspopup], [data-testid="loquela-composer"] button[aria-expanded]'),
  )
    .filter((el) => el.getBoundingClientRect().width > 4 && el.getBoundingClientRect().height > 4)
    .map((el) => (el.getAttribute('data-testid') || el.getAttribute('aria-label') || el.textContent || '').trim())
    .filter((l) => l.length > 0);

  let skeletonCount = 0;
  for (const el of Array.from(document.querySelectorAll<HTMLElement>('main [aria-busy="true"], main .animate-pulse'))) {
    const r = el.getBoundingClientRect();
    if (r.width > 24 && r.height >= 10 && (el.textContent || '').trim().length === 0) skeletonCount++;
  }
  if ((document.querySelector('main')?.innerText || '').includes('Loading the capability index')) skeletonCount += 1;

  let rawBacktickCount = 0;
  for (const el of Array.from(document.querySelectorAll<HTMLElement>('main button, main h1, main h2, main h3, main label, main td, aside button'))) {
    if (isXtermHelper(el) || el.closest('code, pre, [data-code-literal="true"], .xterm')) continue;
    const r = el.getBoundingClientRect();
    if (r.width > 4 && r.height > 4 && (el.textContent || '').includes('`')) rawBacktickCount++;
  }

  const isSlateTheme = docEl.dataset.theme === 'slate' || docEl.dataset.theme === 'void';
  const isNeonDigitalOklch = (val: string): boolean => {
    if (!val || !val.includes('oklch(')) return false;
    const m = val.match(/oklch\(\s*([\d.]+%?)\s+([\d.]+%?)\s+([\d.]+)(?:deg)?(?:\s*\/\s*([\d.]+%?))?\s*\)/i);
    if (!m) return false;
    const chroma = m[2]!.endsWith('%') ? (parseFloat(m[2]!) / 100) * 0.4 : parseFloat(m[2]!);
    const hue = ((parseFloat(m[3]!) % 360) + 360) % 360;
    const alpha = m[4] === undefined ? 1 : m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4]);
    if (!Number.isFinite(chroma) || !Number.isFinite(hue) || alpha <= 0.2) return false;
    return chroma >= 0.14 && ((hue >= 192 && hue <= 212) || (hue >= 158 && hue <= 168));
  };

  const wavePaletteLeaks = new Set([
    'rgb(46, 16, 101)', 'rgb(30, 27, 75)', 'rgb(8, 51, 68)',
    'rgb(4, 47, 46)', 'rgb(6, 78, 59)', 'rgb(107, 33, 168)',
    'rgb(55, 48, 163)', 'rgb(14, 116, 144)', 'rgb(15, 118, 110)',
    'rgb(103, 232, 249)', 'rgb(196, 181, 253)', 'rgb(167, 139, 250)',
  ]);

  let digitalColorLeakCount = 0;
  for (const el of Array.from(document.querySelectorAll<Element>('main section, main article, main div, main button, main span, main svg rect'))) {
    if (isTerminalWellEl(el)) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 16 || r.height < 12) continue;
    const st = window.getComputedStyle(el);
    const bg = st.backgroundColor, fg = st.color;
    const fillAttr = el.tagName.toLowerCase() === 'rect' ? (el.getAttribute('fill') || '').toLowerCase() : '';
    const hasWaveHex =
      wavePaletteLeaks.has(bg) || wavePaletteLeaks.has(fg) ||
      ['#2e1065', '#1e1b4b', '#083344', '#042f2e', '#064e3b', '#6b21a8', '#3730a3', '#0e7490'].includes(fillAttr);
    const isTranslucentBlackCard =
      /^rgba\(\s*0,\s*0,\s*0,\s*0\.[1-6]/.test(bg) && !el.classList.contains('fixed') && el.getAttribute('role') !== 'presentation';
    if (
      bg === 'rgb(12, 18, 27)' || bg === 'rgb(14, 19, 26)' ||
      fg === 'rgb(34, 211, 238)' || fg === 'rgb(6, 182, 212)' ||
      (!isSlateTheme && fg === 'rgb(16, 185, 129)') ||
      fg === 'rgb(52, 211, 153)' || fg === 'rgb(110, 231, 183)' ||
      hasWaveHex ||
      isTranslucentBlackCard ||
      isNeonDigitalOklch(fg) || isNeonDigitalOklch(bg)
    ) {
      digitalColorLeakCount++;
    }
  }

  let surfaceToolbarHeightSpreadPx = 0;
  const barSelectors = 'main [role="tablist"], main [role="group"], main [data-testid="kb-library-tabs"]';
  for (const bar of Array.from(document.querySelectorAll<HTMLElement>(barSelectors))) {
    const items = Array.from(bar.querySelectorAll<HTMLElement>('button, [role="tab"], input')).filter((el) => {
      if (isXtermHelper(el)) return false;
      const st = window.getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return st.display !== 'none' && st.visibility !== 'hidden' && r.width > 12 && r.height > 8;
    });
    if (items.length >= 2) {
      const heights = items.map((c) => Math.round(c.getBoundingClientRect().height));
      const spread = Math.max(...heights) - Math.min(...heights);
      if (spread > surfaceToolbarHeightSpreadPx) surfaceToolbarHeightSpreadPx = spread;
    }
  }

  let unreadableSmallFontCount = 0;
  for (const el of Array.from(document.querySelectorAll<HTMLElement>('main button, main p, main td, main th, main [role="tab"]'))) {
    if (isTerminalWellEl(el) || el.closest('.sr-only, [data-allow-small-font="true"]')) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 12 || r.height < 10 || (el.textContent || '').trim().length === 0) continue;
    const st = window.getComputedStyle(el);
    if (st.display === 'none' || st.visibility === 'hidden') continue;
    const fs = parseFloat(st.fontSize || '');
    if (Number.isFinite(fs) && fs > 0 && fs < 10.5) {
      unreadableSmallFontCount++;
    }
  }

  const normalizeFontFamily = (ff: string): string => {
    const first = (ff.split(',')[0] || '').replace(/['"]/g, '').trim().toLowerCase();
    if (!first) return 'unknown';
    if (first.includes('cinzel')) return 'cinzel';
    if (first.includes('palatino') || first.includes('garamond') || first.includes('book antiqua') || first.includes('georgia')) return 'palatino';
    if (first.includes('inter') || first.includes('system-ui') || first.includes('sf pro')) return 'inter';
    if (first.includes('jetbrains') || first.includes('monospace') || first.includes('sf mono')) return 'mono';
    return first;
  };
  const visibleFontFamilies = new Set<string>();
  for (const el of Array.from(document.querySelectorAll<HTMLElement>('main h1, main h2, main h3, main h4, main p, main button, main [role="tab"], main th, main td, main label'))) {
    if (isTerminalWellEl(el) || el.closest('[data-terminal-mono="true"], .sr-only')) continue;
    const r = el.getBoundingClientRect();
    const st = window.getComputedStyle(el);
    if (st.display === 'none' || st.visibility === 'hidden' || r.width < 8 || r.height < 8 || (el.textContent || '').trim().length === 0) continue;
    visibleFontFamilies.add(normalizeFontFamily(st.fontFamily || ''));
  }
  const distinctFontFamilyCount = visibleFontFamilies.size;

  const visibleFontSizes = new Set<number>();
  for (const el of Array.from(document.querySelectorAll<HTMLElement>('main h1, main h2, main h3, main p, main button, main [role="tab"], main th, main td'))) {
    if (isTerminalWellEl(el) || el.closest('.sr-only')) continue;
    const r = el.getBoundingClientRect();
    const st = window.getComputedStyle(el);
    if (st.display === 'none' || st.visibility === 'hidden' || r.width < 8 || r.height < 8 || (el.textContent || '').trim().length === 0) continue;
    const fs = parseFloat(st.fontSize || '');
    if (Number.isFinite(fs) && fs > 0) visibleFontSizes.add(Math.round(fs));
  }
  const distinctFontSizeCount = visibleFontSizes.size;

  let hardUnbeveledEdgeCount = 0;
  for (const el of Array.from(document.querySelectorAll<HTMLElement>('main button, main input:not([type="checkbox"]):not([type="radio"]), main [data-slot="bento-card"]'))) {
    if (isTerminalWellEl(el) || el.closest('.vox-segmented-brass-bar, [role="dialog"], .sr-only')) continue;
    const r = el.getBoundingClientRect();
    const st = window.getComputedStyle(el);
    if (st.display === 'none' || st.visibility === 'hidden' || r.width < 18 || r.height < 16) continue;
    const rad = parseFloat(st.borderTopLeftRadius || '0');
    if (Number.isFinite(rad) && rad < 5) {
      hardUnbeveledEdgeCount++;
    }
  }

  let skyBlueBrassClashCount = 0;
  const hasFriezeBanner = Boolean(document.querySelector('main [data-roman-frieze="true"]'));
  if (hasFriezeBanner) {
    for (const el of Array.from(document.querySelectorAll<HTMLElement>('main button, main [role="tab"], main span, main div, main h2, main h3'))) {
      if (isTerminalWellEl(el) || el.closest('.sr-only, [data-roman-frieze="true"]')) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 8 || r.height < 8) continue;
      const st = window.getComputedStyle(el);
      if (st.display === 'none' || st.visibility === 'hidden') continue;
      if (st.color === 'rgb(56, 189, 248)' || st.borderTopColor === 'rgb(56, 189, 248)') {
        skyBlueBrassClashCount++;
      }
    }
  }

  const mainEl = document.querySelector<HTMLElement>('main');
  const mainBgImg = mainEl ? window.getComputedStyle(mainEl).backgroundImage : 'none';
  const missingSurfaceBackdrop = activeTheme !== 'high-contrast' && (!mainBgImg || mainBgImg === 'none') ? 1 : 0;
  const mainBgUrls = Array.from((mainBgImg || '').matchAll(/url\(["']?([^"')]+)["']?\)/g)).map((m) => m[1] || '');
  const mainBgAssetUrl = mainBgUrls.find((u) => u.includes('/assets/')) || '';
  const surfaceBackdropAsset = mainBgAssetUrl ? mainBgAssetUrl.split('/').pop() || '' : '';
  const surfaceDomain = mainEl?.dataset.surfaceDomain || '';

  const jargonRe =
    /\b(?:Clap Dispatcher|CLAP PARAMS|WR-08|Polyrepo|Fabrica Gatehouse|5-Spoke|CategoryFlip|SSOT INDEXED|Epistemic|Verificata|Lex & Statuta|Clavis|AGENTLANES|Warp-style|FileAffinityMap|QUIC overlay attestation|Silero VAD|IMRaD|Two-Tier Hybrid|OpenWiki)\b/gi;
  let jargonLeakCount = 0;
  if (mainEl) {
    const seenJargonNodes = new Set<Node>();
    for (const el of Array.from(mainEl.querySelectorAll<HTMLElement>('*'))) {
      if (isTerminalWellEl(el) || el.closest('.sr-only, [data-terminal-mono="true"]')) continue;
      const st = window.getComputedStyle(el);
      if (st.display === 'none' || st.visibility === 'hidden') continue;
      const r = el.getBoundingClientRect();
      if (r.width < 4 || r.height < 4) continue;
      for (const child of Array.from(el.childNodes)) {
        if (child.nodeType !== Node.TEXT_NODE || seenJargonNodes.has(child)) continue;
        seenJargonNodes.add(child);
        const matches = (child.nodeValue || '').match(jargonRe);
        if (matches) jargonLeakCount += matches.length;
      }
    }
  }

  const friezeEl = document.querySelector<HTMLElement>('main [data-roman-frieze="true"]');
  const friezeBg = friezeEl ? window.getComputedStyle(friezeEl).backgroundImage || '' : '';
  const urlMatches = Array.from(friezeBg.matchAll(/url\(["']?([^"')]+)["']?\)/g)).map((m) => m[1] || '');
  const assetUrl = urlMatches.find((u) => u.includes('/assets/')) || '';
  const friezeBannerAsset = assetUrl ? assetUrl.split('/').pop() || '' : '';
  const hasRecessedTerminalWell = Boolean(document.querySelector('main [data-terminal-well="true"]'));

  // Aurora Hills / Polychrome Rome Critical Audits (v10.4):
  // 1. Hovering HTML text boxes overlapping scene canvases or diegetic stages
  let hoveringTextBoxCount = 0;
  const sceneRects = Array.from(
    document.querySelectorAll<HTMLElement>(
      'main [data-diegetic-scene="true"], main canvas',
    ),
  )
    .filter((el) => {
      const st = window.getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return st.display !== 'none' && st.visibility !== 'hidden' && r.width > 180 && r.height > 120;
    })
    .map((el) => el.getBoundingClientRect());
  if (sceneRects.length > 0) {
    const candidateCallouts = Array.from(
      document.querySelectorAll<HTMLElement>(
        'main [data-monument-callout], main [data-hovering-callout="true"], main [data-testid^="monument-callout"], main [data-testid^="urbs-callout"], main [data-testid^="legio-callout"], main [data-urbs-landmark-state], main [data-diegetic-scene="true"] button, main [data-diegetic-scene="true"] [role="button"], main [data-diegetic-scene="true"] div, main canvas ~ div, main canvas ~ button',
      ),
    );
    const seenBoxes = new Set<HTMLElement>();
    for (const el of candidateCallouts) {
      if (seenBoxes.has(el)) continue;
      if (
        el.closest(
          '[data-diegetic-plinth-ledger="true"], [data-diegetic-corner-control="true"], .dv-tabs-and-actions-container, [role="dialog"], .sr-only',
        )
      ) {
        continue;
      }
      // Avoid double-counting container wrappers if a child button/div is already positioned
      if (el.querySelector('button, [role="button"]') && el.tagName === 'DIV' && !el.hasAttribute('data-monument-callout')) {
        const directText = Array.from(el.childNodes)
          .filter((n) => n.nodeType === Node.TEXT_NODE)
          .map((n) => (n.nodeValue || '').trim())
          .join('');
        if (!directText) continue;
      }
      const st = window.getComputedStyle(el);
      if (st.display === 'none' || st.visibility === 'hidden' || Number(st.opacity) === 0) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 24 || r.height < 14 || r.width > 520 || r.height > 120) continue;
      const txt = (el.textContent || '').trim();
      if (txt.length === 0) continue;
      // Only count floating HTML boxes positioned inside the interior of a scene frame
      if (st.position !== 'absolute' && st.position !== 'fixed') continue;
      const overlapsInterior = sceneRects.some((sr) => {
        const insetTop = sr.top + 38;
        const insetBottom = sr.bottom - 42;
        return (
          r.right > sr.left + 8 &&
          r.left < sr.right - 8 &&
          r.bottom > insetTop &&
          r.top < insetBottom
        );
      });
      if (overlapsInterior) {
        seenBoxes.add(el);
        hoveringTextBoxCount++;
      }
    }
  }

  // 2. Generic frescos, fluted SVG columns, medallions, wax seals, and speedometer/rotary dials
  const genericFrescoOrDialCount = Array.from(
    document.querySelectorAll<HTMLElement>(
      'main [data-roman-frieze="true"], main [data-roman-pillar="true"], main [data-roman-gauge="true"], main [data-slot="roman-rotary-knob"], main [data-roman-medallion="true"], main [data-roman-wax-seal="true"]',
    ),
  ).filter((el) => {
    const st = window.getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return st.display !== 'none' && st.visibility !== 'hidden' && r.width > 4 && r.height > 4;
  }).length;

  // 3. Header chrome height & above-fold content ratio
  const mainTop = mainRect ? mainRect.top : 0;
  const breadcrumbEl = document.querySelector<HTMLElement>('main nav[aria-label="Breadcrumb"]');
  const breadcrumbBottom = breadcrumbEl ? breadcrumbEl.getBoundingClientRect().bottom : mainTop;
  const friezeBottom =
    friezeEl && window.getComputedStyle(friezeEl).display !== 'none'
      ? friezeEl.getBoundingClientRect().bottom
      : breadcrumbBottom;
  const chatHeaderEl = document.querySelector<HTMLElement>('[data-testid="chat-top-header-bar"]');
  const chatHeaderBottom = chatHeaderEl ? chatHeaderEl.getBoundingClientRect().bottom : mainTop;
  const chromeBottom = Math.max(breadcrumbBottom, friezeBottom, chatHeaderBottom);
  const headerChromeHeightPx = Math.max(0, Math.round(chromeBottom - mainTop));
  const footerHeight = statusBarRoot ? statusBarRoot.getBoundingClientRect().height : 28;
  const aboveFoldContentRatio = Number(
    Math.max(0, Math.min(1, (window.innerHeight - chromeBottom - footerHeight) / Math.max(1, window.innerHeight))).toFixed(3),
  );

  // 4. Whitespace waste ratio across the visible scroll host grid (12x8)
  let whitespaceWasteRatio = 0;
  const hostEl = scrollHost ?? mainEl;
  if (hostEl) {
    const hr = hostEl.getBoundingClientRect();
    const visibleTop = Math.max(hr.top, chromeBottom);
    const visibleBottom = Math.min(hr.bottom, window.innerHeight - footerHeight);
    const visH = visibleBottom - visibleTop;
    if (hr.width > 120 && visH > 80) {
      const contentBoxes: DOMRect[] = [];
      for (const el of Array.from(
        hostEl.querySelectorAll<HTMLElement>(
          'button, input, textarea, select, table, tr, pre, code, canvas, svg, img, [data-slot="card"], [data-slot="bento-card"], [data-slot="master-detail-workbench"], [data-terminal-well="true"], [data-slot="concilium-now-playing"], [data-slot="concilium-swimlanes"], [data-slot="concilium-seq-board"], [data-slot="concilium-agent-lens"], [data-slot="populi-compute-node"], [data-slot="populi-lock-matrix"], [data-slot="populi-dispatch-workbench"], [data-diegetic-scene="true"], [data-testid="chat-dock-transcript"], [data-testid="chat-dock-execution-rail"], [data-testid="chat-composer-dock"]',
        ),
      )) {
        const st = window.getComputedStyle(el);
        if (st.display === 'none' || st.visibility === 'hidden' || Number(st.opacity) === 0) continue;
        const r = el.getBoundingClientRect();
        if (r.width >= 12 && r.height >= 12 && r.bottom > visibleTop && r.top < visibleBottom) {
          contentBoxes.push(r);
        }
      }
      const cols = 12;
      const rows = 8;
      let emptyCells = 0;
      for (let gx = 0; gx < cols; gx++) {
        const px = hr.left + ((gx + 0.5) / cols) * hr.width;
        for (let gy = 0; gy < rows; gy++) {
          const py = visibleTop + ((gy + 0.5) / rows) * visH;
          const hit = contentBoxes.some(
            (b) => px >= b.left && px <= b.right && py >= b.top && py <= b.bottom,
          );
          if (!hit) emptyCells++;
        }
      }
      whitespaceWasteRatio = Number((emptyCells / (cols * rows)).toFixed(3));
    }
  }

  // 5. Cramped text spread in Chat transcript or article columns
  let crampedTextSpreadCount = 0;
  const transcriptHost = document.querySelector<HTMLElement>('[data-testid="chat-dock-transcript"]');
  if (transcriptHost) {
    const tr = transcriptHost.getBoundingClientRect();
    if (tr.width >= 680) {
      for (const msg of Array.from(transcriptHost.querySelectorAll<HTMLElement>('[id^="msg-"]'))) {
        const mr = msg.getBoundingClientRect();
        if (mr.height > 80 && mr.width > 40 && mr.width < tr.width * 0.52) {
          crampedTextSpreadCount++;
        }
      }
    }
  }

  const hasOneClickChatDock =
    surfId === 'chat' || Boolean(document.querySelector('[data-testid="topbar-dock-in-chat"]'));

  return {
    outerOverflowPx, scrollHostOverflowPx, clippedInteractiveCount, overlappingControlPairs,
    unstyledNativeSelectCount, lightThemeContrastLeakCount, controlHeightSpreadPx, rawEmojiCount,
    unlitLandmarkCount, missingDockPanelIds, viewportCoverageRatio, composerToolbarRowCount,
    composerToolbarHeightPx, duplicateControlGroupCount, skeletonCount, rawBacktickCount,
    digitalColorLeakCount, chartPanelFillRatio, bracketedLabelCount, statusBarClippedSegmentCount,
    sidebarTruncatedLabelCount, surfaceToolbarHeightSpreadPx, unreadableSmallFontCount,
    discoveredSubTabLabels, discoveredPopoverTriggers,
    distinctFontFamilyCount, distinctFontSizeCount, hardUnbeveledEdgeCount,
    skyBlueBrassClashCount, missingSurfaceBackdrop, friezeBannerAsset, hasRecessedTerminalWell,
    jargonLeakCount, surfaceBackdropAsset, surfaceDomain,
    hoveringTextBoxCount, genericFrescoOrDialCount, headerChromeHeightPx,
    aboveFoldContentRatio, whitespaceWasteRatio, crampedTextSpreadCount, hasOneClickChatDock,
  };
}
