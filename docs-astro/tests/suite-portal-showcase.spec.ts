import { test, expect, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

const THEMES = ['dark', 'light'] as const;

async function auditRowAlignments(page: Page, routeLabel: string): Promise<string[]> {
  return page.evaluate((label) => {
    const failures: string[] = [];

    const checkHorizontalButtonGroup = (groupName: string, selector: string) => {
      for (const container of Array.from(document.querySelectorAll(selector))) {
        const items = Array.from(container.querySelectorAll('a, button')).filter((el) => {
          const rect = el.getBoundingClientRect();
          return rect.width > 0 && rect.height > 0;
        });
        for (let i = 0; i < items.length; i++) {
          for (let j = i + 1; j < items.length; j++) {
            const a = items[i].getBoundingClientRect();
            const b = items[j].getBoundingClientRect();
            // Same visual row when tops are within 20px of each other
            if (Math.abs(a.top - b.top) < 20) {
              const topDelta = Math.abs(a.top - b.top);
              const heightDelta = Math.abs(a.height - b.height);
              if (topDelta > 2) {
                failures.push(
                  `${label} [${groupName}] button top mismatch (${topDelta.toFixed(1)}px): "${items[i].textContent?.trim()}" vs "${items[j].textContent?.trim()}"`,
                );
              }
              if (heightDelta > 2) {
                failures.push(
                  `${label} [${groupName}] button height mismatch (${heightDelta.toFixed(1)}px): "${items[i].textContent?.trim()}" vs "${items[j].textContent?.trim()}"`,
                );
              }
            }
          }
        }
      }
    };

    const checkCardGridRows = (gridName: string, selector: string) => {
      for (const grid of Array.from(document.querySelectorAll(selector))) {
        const cards = Array.from(grid.children).filter((el) => {
          const rect = el.getBoundingClientRect();
          return rect.width > 0 && rect.height > 0;
        });
        for (let i = 0; i < cards.length; i++) {
          for (let j = i + 1; j < cards.length; j++) {
            const a = cards[i].getBoundingClientRect();
            const b = cards[j].getBoundingClientRect();
            // Same visual grid row when tops are within 40px
            if (Math.abs(a.top - b.top) < 40) {
              const topDelta = Math.abs(a.top - b.top);
              const heightDelta = Math.abs(a.height - b.height);
              if (topDelta > 2) {
                failures.push(`${label} [${gridName}] row card top mismatch (${topDelta.toFixed(1)}px)`);
              }
              if (heightDelta > 2) {
                failures.push(
                  `${label} [${gridName}] row card height mismatch (${heightDelta.toFixed(1)}px): ${a.height.toFixed(1)}px vs ${b.height.toFixed(1)}px`,
                );
              }
            }
          }
        }
      }
    };

    checkHorizontalButtonGroup('hero-actions', '.vox-home-actions');
    checkHorizontalButtonGroup('playground-controls', '.playground-header-controls');
    checkHorizontalButtonGroup('playground-target-tabs', '.target-tabs-bar');
    checkHorizontalButtonGroup('playground-secondary-tabs', '.secondary-tabs-bar');
    checkHorizontalButtonGroup('carousel-tabs', '.carousel-tabs');
    checkHorizontalButtonGroup('carousel-controls', '.carousel-controls');
    checkHorizontalButtonGroup('loupe-controls', '.loupe-controls');

    checkCardGridRows('progressive-tiers', '.vox-progressive-tiers');
    checkCardGridRows('inside-codex-grid', '.vox-codex-grid');
    checkCardGridRows('showcase-grid', '.vox-showcase-grid');
    checkCardGridRows('starlight-card-grid', '.sl-markdown-content .card-grid');

    return failures;
  }, routeLabel);
}

test.describe('Phase 533.1 — voxlang.org Carousel, Row Alignments & Dual-Theme Contrast Gate', () => {
  for (const theme of THEMES) {
    test(`frontpage (/), interactive GUI carousel, and key tutorials pass CV, WCAG >= 4.5:1 contrast & <= 2px alignment in ${theme} theme`, async ({
      page,
    }) => {
      await page.setViewportSize({ width: 1440, height: 900 });
      await page.goto('/', { waitUntil: 'networkidle' });

      await page.evaluate((t) => {
        document.documentElement.dataset.theme = t;
      }, theme);

      // 1. Verify Hero, Onboarding Tiers, Playground, Central Vox Axis Tour, CV Loupe & Inside Codex (Why Vox retired)
      const hero = page.getByTestId('vox-suite-portal-hero');
      const tiers = page.getByTestId('progressive-onboarding-tiers');
      const playground = page.getByTestId('vox-compiler-playground');
      const carousel = page.getByTestId('axis-tour-carousel');
      const loupe = page.getByTestId('cv-flywheel-before-after-loupe');
      const codex = page.getByTestId('vox-inside-codex');

      await expect(hero).toBeVisible();
      await expect(tiers).toBeVisible();
      await expect(playground).toBeVisible();
      await expect(carousel).toBeVisible();
      await expect(loupe).toBeVisible();
      await expect(codex).toBeVisible();
      await expect(page.locator('#why-vox')).toHaveCount(0);
      await expect(page.getByTestId('vox-core-subsystems-carousel')).toHaveCount(0);

      // Verify strict Roman narrative vertical flow: Hero -> Tiers -> Playground -> Central Axis Tour -> CV Loupe -> Inside Codex
      const heroBox = await hero.boundingBox();
      const tiersBox = await tiers.boundingBox();
      const playgroundBox = await playground.boundingBox();
      const carouselBox = await carousel.boundingBox();
      const loupeBox = await loupe.boundingBox();
      const codexBox = await codex.boundingBox();
      expect(heroBox).not.toBeNull();
      expect(tiersBox).not.toBeNull();
      expect(playgroundBox).not.toBeNull();
      expect(carouselBox).not.toBeNull();
      expect(loupeBox).not.toBeNull();
      expect(codexBox).not.toBeNull();
      expect(heroBox!.y).toBeLessThan(tiersBox!.y);
      expect(tiersBox!.y).toBeLessThan(playgroundBox!.y);
      expect(playgroundBox!.y).toBeLessThan(carouselBox!.y);
      expect(carouselBox!.y).toBeLessThan(loupeBox!.y);
      expect(loupeBox!.y).toBeLessThan(codexBox!.y);

      // 2. Test Interactive Carousel Navigation (Next, Tab Jump, Theme Toggle, Prev).
      // The carousel follows the site theme, so the expected capture variant is `theme`.
      const other = theme === 'dark' ? 'light' : 'dark';
      const counter = carousel.locator('[data-carousel-counter]');
      const carouselImg = carousel.locator('[data-carousel-img]');
      await expect(counter).toHaveText('1 / 10');
      await expect(carouselImg).toHaveAttribute('src', new RegExp(`urbs-civilization-${theme}-1280\\.webp$`));

      await carousel.locator('[data-carousel-next]').click();
      await expect(counter).toHaveText('2 / 10');
      await expect(carouselImg).toHaveAttribute('src', new RegExp(`urbs-imperium-inspector-${theme}-1280\\.webp$`));

      await carousel.locator('[data-slide-idx="4"]').click();
      await expect(counter).toHaveText('5 / 10');
      await expect(carouselImg).toHaveAttribute('src', new RegExp(`research-${theme}-1280\\.webp$`));

      await carousel.locator('[data-carousel-theme-toggle]').click();
      await expect(carouselImg).toHaveAttribute('src', new RegExp(`research-${other}-1280\\.webp$`));
      await carouselImg.scrollIntoViewIfNeeded();
      await expect.poll(() => carouselImg.evaluate((el: HTMLImageElement) => el.naturalWidth)).toBeGreaterThan(0);

      await carousel.locator('[data-carousel-theme-toggle]').click();
      await expect(carouselImg).toHaveAttribute('src', new RegExp(`research-${theme}-1280\\.webp$`));

      await carousel.locator('[data-carousel-prev]').click();
      await expect(counter).toHaveText('4 / 10');
      await expect(carouselImg).toHaveAttribute('src', new RegExp(`harness-${theme}-1280\\.webp$`));

      await carousel.locator('[data-slide-idx="9"]').click();
      await expect(counter).toHaveText('10 / 10');
      await expect(carouselImg).toHaveAttribute('src', new RegExp(`gsd-${theme}-1280\\.webp$`));

      await carousel.locator('[data-slide-idx="0"]').click();
      await expect(counter).toHaveText('1 / 10');

      // 2b. Collapsed Central Tour (TOUR-03, TOUR-04): zero 4-row <dl>, ONE <= 190-char caption + 1-row pill bar, zero raw backticks.
      await expect(carousel.locator('dl')).toHaveCount(0);
      for (let i = 0; i < 10; i++) {
        await carousel.locator(`[data-slide-idx="${i}"]`).click();
        const caption = (await carousel.locator('[data-carousel-caption]').innerText()).trim();
        expect(caption.length, `slide ${i + 1} caption too short`).toBeGreaterThanOrEqual(30);
        expect(caption.length, `slide ${i + 1} caption exceeds 190 chars (${caption.length})`).toBeLessThanOrEqual(190);
        expect(caption.includes('`'), `slide ${i + 1} caption leaked raw backtick: ${caption}`).toBe(false);

        const surfacePill = (await carousel.locator('[data-carousel-surface]').innerText()).trim();
        const cliPill = (await carousel.locator('[data-carousel-cli]').innerText()).trim();
        const provPill = (await carousel.locator('[data-carousel-provenance]').innerText()).trim();
        expect(surfacePill.length, `slide ${i + 1} missing surface pill`).toBeGreaterThan(4);
        expect(cliPill.startsWith('$ '), `slide ${i + 1} CLI pill missing "$ " prefix: ${cliPill}`).toBe(true);
        expect(provPill, `slide ${i + 1} missing BLAKE3 provenance`).toContain('BLAKE3');
        if (i === 9) {
          expect(surfacePill, 'slide 10 (gsd) must highlight VUV v2 self-hosting').toContain('VUV v2');
        }
      }
      await carousel.locator('[data-slide-idx="0"]').click();

      // 2c. Separately styled <VoxInsideCodex /> (CODEX-01..05): 6 Roman Domain Tablets + interactive Scriptorium Proof Well.
      await codex.scrollIntoViewIfNeeded();
      await expect(codex.locator('.vox-codex-tablet')).toHaveCount(6);
      for (let i = 0; i < 6; i++) {
        const trigger = codex.locator(`[data-codex-select="${i}"]`);
        await trigger.click();
        await expect(trigger).toHaveAttribute('aria-pressed', 'true');
        const proofTitle = (await codex.locator('[data-codex-proof-title]').innerText()).trim();
        const proofCli = (await codex.locator('[data-codex-proof-cli]').innerText()).trim();
        const proofNote = (await codex.locator('[data-codex-proof-note]').innerText()).trim();
        const proofCrates = (await codex.locator('[data-codex-proof-crates]').innerText()).trim();
        expect(proofTitle.length, `codex tablet ${i + 1} missing proof title`).toBeGreaterThan(5);
        expect(proofCli.length, `codex tablet ${i + 1} missing proof CLI`).toBeGreaterThan(3);
        expect(proofNote.includes('`'), `codex tablet ${i + 1} proof note leaked raw backtick`).toBe(false);
        expect(proofCrates.length, `codex tablet ${i + 1} missing crate citations`).toBeGreaterThan(5);
      }
      await codex.locator('[data-codex-select="0"]').click();

      // 2d. Playground: single output tablist with 6 targets and 4 presets (SINGLE-DEMO-01).
      await expect(playground.locator('.target-tabs-bar')).toHaveCount(1);
      await expect(playground.locator('.target-tab')).toHaveCount(6);
      await expect(playground.locator('.playground-tab')).toHaveCount(4);
      await expect(playground.locator('.secondary-tabs-bar')).toHaveCount(0);

      // 2e. Authentic Live-GUI Pass-1 vs Pass-2 CV Flywheel Before/After wipe loupe (non-squished clip-path wipe).
      await loupe.scrollIntoViewIfNeeded();
      await expect(loupe).toBeVisible();
      const beforeImg = loupe.locator('[data-loupe-before]');
      const afterImg = loupe.locator('[data-loupe-after]');
      await expect(beforeImg).toHaveAttribute(
        'src',
        new RegExp(`cv-flywheel-before-${theme}-1280\\.webp$`),
      );
      await expect(afterImg).toHaveAttribute(
        'src',
        new RegExp(`cv-flywheel-after-${theme}-1280\\.webp$`),
      );
      for (const pct of ['100', '0', '52'] as const) {
        await loupe.locator(`[data-loupe-set="${pct}"]`).click();
        await expect(loupe.locator('[data-loupe-slider]')).toHaveValue(pct);
        const widths = await loupe.evaluate((root) => {
          const b = root.querySelector('[data-loupe-before]')?.getBoundingClientRect();
          const a = root.querySelector('[data-loupe-after]')?.getBoundingClientRect();
          return { bw: b?.width ?? 0, aw: a?.width ?? 0, bh: b?.height ?? 0, ah: a?.height ?? 0 };
        });
        expect(widths.bw, `loupe before width at ${pct}%`).toBeGreaterThan(300);
        expect(Math.abs(widths.bw - widths.aw), `loupe image squished at ${pct}%`).toBeLessThanOrEqual(0.5);
        expect(Math.abs(widths.bh - widths.ah), `loupe height drift at ${pct}%`).toBeLessThanOrEqual(0.5);
      }

      // 3. Scroll through all images to trigger lazy loading and verify 100% decode
      const brokenImages = await page.evaluate(async () => {
        const imgs = Array.from(document.querySelectorAll('main img')) as HTMLImageElement[];
        for (const img of imgs) {
          img.scrollIntoView({ behavior: 'instant', block: 'center' });
          if (!img.complete) {
            await new Promise<void>((res) => {
              img.addEventListener('load', () => res(), { once: true });
              img.addEventListener('error', () => res(), { once: true });
              setTimeout(() => res(), 3000);
            });
          }
        }
        window.scrollTo(0, 0);
        return imgs
          .filter((img) => !img.complete || img.naturalWidth === 0)
          .map((img) => img.getAttribute('src') || img.alt);
      });
      expect(brokenImages, `Broken images on / (${theme}): ${brokenImages.join(', ')}`).toEqual([]);

      // 4. Programmatic WCAG 2.1 AA contrast verification (>= 4.5:1)
      const contrastFailures = await page.evaluate(() => {
        function parseRgb(str: string): [number, number, number, number] {
          const m = str.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/);
          if (!m) return [0, 0, 0, 1];
          return [Number(m[1]), Number(m[2]), Number(m[3]), m[4] !== undefined ? Number(m[4]) : 1];
        }
        function effectiveBg(el: Element | null): [number, number, number] {
          let cur: Element | null = el;
          while (cur) {
            const bg = window.getComputedStyle(cur).backgroundColor;
            const [r, g, b, a] = parseRgb(bg);
            if (a >= 0.85) return [r, g, b];
            cur = cur.parentElement;
          }
          const rootTheme = document.documentElement.dataset.theme;
          return rootTheme === 'light' ? [250, 246, 238] : [12, 14, 16];
        }
        function relLum([r, g, b]: [number, number, number]): number {
          const chan = (c: number) => {
            const s = c / 255;
            return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
          };
          return 0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b);
        }
        function ratio(fg: [number, number, number], bg: [number, number, number]): number {
          const l1 = relLum(fg);
          const l2 = relLum(bg);
          return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
        }

        const selectors = [
          '.vox-home-kicker',
          '.vox-home-title',
          '.vox-home-lead',
          '.vox-home-sublead',
          '.vox-hero-btn-primary',
          '.vox-hero-btn-secondary',
          '.vox-hero-btn-gold',
          '.vox-hero-btn-ghost',
          '.vox-tier-title',
          '.vox-tier-body',
          '.vox-tier-btn-cyan-bottom',
          '.vox-tier-btn-amber',
          '.vox-tier-btn-emerald',
          '.carousel-tab',
          '.carousel-theme-btn',
          '.carousel-nav-btn',
          '.carousel-counter',
          '.carousel-brand-label',
          '.carousel-badge',
          '.carousel-title',
          '.carousel-desc',
          '[data-carousel-surface]',
          '[data-carousel-cli]',
          '[data-carousel-provenance]',
          '.carousel-link',
          '.vox-codex-tablet h3',
          '.vox-codex-tablet p',
          '[data-codex-select]',
          '[data-codex-proof-title]',
          '[data-codex-proof-note]',
          '.vox-media-caption',
          '.vox-details-summary',
        ];
        const failures: string[] = [];
        for (const sel of selectors) {
          for (const el of Array.from(document.querySelectorAll(sel))) {
            const cs = window.getComputedStyle(el);
            const [fr, fg, fb] = parseRgb(cs.color);
            const bg = effectiveBg(el);
            const cr = ratio([fr, fg, fb], bg);
            if (cr < 4.5) {
              failures.push(`${sel} ("${(el.textContent || '').trim().slice(0, 32)}") ratio=${cr.toFixed(2)}`);
            }
          }
        }
        return failures;
      });
      expect(contrastFailures, `WCAG contrast failures in ${theme} theme`).toEqual([]);

      // 5. Button alignment, zero label clipping & equal row card height check on / (1440x900)
      const homeAlignFailures = await auditRowAlignments(page, `/ (${theme}, 1440x900)`);
      expect(homeAlignFailures, `Alignment failures on / (${theme}):\n${homeAlignFailures.join('\n')}`).toEqual([]);

      const assertNoClippedControls = async (vpLabel: string) => {
        const clipped = await page.evaluate((ctx) => {
          const selectors = [
            '.vox-home-actions a',
            '.playground-tab',
            '.target-tab',
            '.secondary-tab',
            '.carousel-tab',
            '.carousel-theme-btn',
            '.carousel-nav-btn',
            '.vox-codex-tablet button',
            '.vox-codex-tablet a',
          ];
          const hits: string[] = [];
          for (const sel of selectors) {
            for (const el of Array.from(document.querySelectorAll(sel))) {
              const rect = el.getBoundingClientRect();
              if (rect.width === 0 || rect.height === 0) continue;
              if (el.scrollWidth > el.clientWidth + 2) {
                hits.push(
                  `${ctx} [${sel}] "${(el.textContent || '').trim()}" scrollWidth=${el.scrollWidth} > clientWidth=${el.clientWidth}`,
                );
              }
            }
          }
          for (const tablet of Array.from(document.querySelectorAll('.vox-codex-tablet'))) {
            const tRect = tablet.getBoundingClientRect();
            for (const child of Array.from(tablet.querySelectorAll('button, a, .vox-codex-crate'))) {
              const cRect = child.getBoundingClientRect();
              if (cRect.width === 0 || cRect.height === 0) continue;
              if (cRect.right > tRect.right - 3 || cRect.left < tRect.left + 3) {
                hits.push(
                  `${ctx} [codex-tablet-bounds] "${(child.textContent || '').trim()}" overflows tablet (${cRect.right.toFixed(1)} vs ${tRect.right.toFixed(1)})`,
                );
              }
            }
          }
          return hits;
        }, vpLabel);
        expect(clipped, `Clipped button/tab labels at ${vpLabel}`).toEqual([]);
      };

      const assertHeroAndTiersSingleRow = async (vpLabel: string) => {
        const rowFailures = await page.evaluate((ctx) => {
          const errs: string[] = [];
          const heroBtns = Array.from(document.querySelectorAll('.vox-home-actions a')).map((el) =>
            el.getBoundingClientRect(),
          );
          if (heroBtns.length >= 2) {
            const firstTop = heroBtns[0].top;
            for (const r of heroBtns) {
              if (Math.abs(r.top - firstTop) > 2) {
                errs.push(`${ctx} hero CTAs wrapped across rows (top ${firstTop.toFixed(1)} vs ${r.top.toFixed(1)})`);
                break;
              }
            }
          }
          const tiers = Array.from(document.querySelectorAll('.vox-progressive-tiers .vox-tier-card')).map((el) =>
            el.getBoundingClientRect(),
          );
          if (tiers.length === 3) {
            const top0 = tiers[0].top;
            const h0 = tiers[0].height;
            for (const r of tiers) {
              if (Math.abs(r.top - top0) > 2) {
                errs.push(`${ctx} tier cards wrapped into multiple rows (${top0.toFixed(1)} vs ${r.top.toFixed(1)})`);
              }
              if (Math.abs(r.height - h0) > 2) {
                errs.push(`${ctx} tier card height mismatch (${h0.toFixed(1)} vs ${r.height.toFixed(1)})`);
              }
            }
          }
          return errs;
        }, vpLabel);
        expect(rowFailures, `Hero/tier single-row check failed at ${vpLabel}`).toEqual([]);
      };

      await assertNoClippedControls(`${theme} 1440x900`);
      await assertHeroAndTiersSingleRow(`${theme} 1440x900`);

      // Anti-redundancy & SINGLE-DEMO-01 gate: zero raw backticks outside <code>/<pre>, zero repeated 4-file drift trope
      const domAudit = await page.evaluate(() => {
        const main = document.querySelector('main');
        if (!main) return { rawBackticks: [] as string[], driftTropeOutsidePlayground: 0, sloganCount: 0 };
        const rawBackticks: string[] = [];
        const walker = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
        let node: Node | null;
        while ((node = walker.nextNode())) {
          const parent = node.parentElement;
          if (!parent) continue;
          if (parent.closest('code, pre, script, style, svg')) continue;
          const val = node.nodeValue ?? '';
          if (val.includes('`')) {
            rawBackticks.push(val.trim().slice(0, 80));
          }
        }

        const fullText = main.innerText ?? '';
        const sloganMatches = fullText.match(/one\s+\.vox\s+(?:file|module)|single-file\s+full-stack|in\s+one\s+\.vox/gi);

        const clone = main.cloneNode(true) as HTMLElement;
        clone.querySelector('[data-testid="vox-compiler-playground"]')?.remove();
        const nonPlaygroundText = clone.innerText ?? '';
        const driftMatches = nonPlaygroundText.match(
          /four\s+things\s+at\s+once|(?:4|four)\s+drifting\s+(?:files|copies|schemas)|schema\s+fragmentation/gi,
        );
        return {
          rawBackticks,
          driftTropeOutsidePlayground: driftMatches ? driftMatches.length : 0,
          sloganCount: sloganMatches ? sloganMatches.length : 0,
        };
      });
      expect(domAudit.rawBackticks, `Unrendered backticks in <main> DOM (${theme})`).toEqual([]);
      expect(
        domAudit.driftTropeOutsidePlayground,
        'SINGLE-DEMO-01 violation: 4-file drift / "four things at once" repeated outside <VoxPlayground />',
      ).toBe(0);
      expect(
        domAudit.sloganCount,
        `Too many repetitions of single-file slogan on / (${domAudit.sloganCount})`,
      ).toBeLessThanOrEqual(1);

      // Editorial gate (COPY-GATE-v114): zero AI-slop or promotional wording.
      const bannedHits = await page.evaluate(() => {
        const text = document.querySelector('main')?.innerText ?? '';
        const banned =
          /\b(delve[sd]?|tapestry|leverage[sd]?|synerg(?:y|ies)|holistic(?:ally)?|paradigm\s+shift|empower(?:s|ed|ing)?|revolutionary|seamless(?:ly)?|blazing(?:ly)?|cutting-edge|game-changing|supercharge[sd]?|unlock(?:s|ed)?|effortless(?:ly)?|next-generation|world-class|best-in-class|magical|turnkey|zero drift)\b|\b10x\b/gi;
        return Array.from(new Set(text.match(banned) ?? []));
      });
      expect(bannedHits, `Promotional / AI-slop wording on / : ${bannedHits.join(', ')}`).toEqual([]);

      const outDir = join(process.cwd(), 'test-results/review-bundle');
      mkdirSync(outDir, { recursive: true });

      await page.screenshot({
        path: join(outDir, `suite-portal-hero-${theme}.png`),
        fullPage: false,
      });
      await page.screenshot({
        path: join(outDir, `suite-portal-fullpage-${theme}.png`),
        fullPage: true,
      });

      await playground.scrollIntoViewIfNeeded();
      await page.screenshot({
        path: join(outDir, `suite-portal-playground-${theme}.png`),
        fullPage: false,
      });

      await carousel.scrollIntoViewIfNeeded();
      await page.screenshot({
        path: join(outDir, `suite-portal-carousel-${theme}.png`),
        fullPage: false,
      });

      await codex.scrollIntoViewIfNeeded();
      await page.screenshot({
        path: join(outDir, `suite-portal-codex-${theme}.png`),
        fullPage: false,
      });

      // 5b. Check 1280x800 laptop viewport (single-row CTAs, 3-column tiers, zero clipping) & capture AFTER shots
      await page.setViewportSize({ width: 1280, height: 800 });
      await page.evaluate(() => window.scrollTo(0, 0));
      const laptopAlignFailures = await auditRowAlignments(page, `/ (${theme}, 1280x800)`);
      expect(laptopAlignFailures, `Alignment failures on / 1280x800 (${theme}):\n${laptopAlignFailures.join('\n')}`).toEqual([]);
      await assertNoClippedControls(`${theme} 1280x800`);
      await assertHeroAndTiersSingleRow(`${theme} 1280x800`);
      await page.screenshot({
        path: join(outDir, `after-hero-1280-${theme}.png`),
        fullPage: false,
      });
      await tiers.scrollIntoViewIfNeeded();
      await page.screenshot({
        path: join(outDir, `after-tiers-1280-${theme}.png`),
        fullPage: false,
      });
      await page.setViewportSize({ width: 1440, height: 900 });

      // 6. CV & Alignment Flywheel on key workbench & tutorial pages
      for (const route of [
        '/how-to/how-to-axis-workbench/',
        '/tutorials/tut-deep-research-and-scientia/',
        '/tutorials/tut-knowledgebase-and-openwiki/',
      ]) {
        await page.goto(route, { waitUntil: 'networkidle' });
        await page.evaluate((t) => {
          document.documentElement.dataset.theme = t;
        }, theme);
        const routeBroken = await page.evaluate(async () => {
          const imgs = Array.from(document.querySelectorAll('main img')) as HTMLImageElement[];
          for (const img of imgs) {
            img.scrollIntoView({ behavior: 'instant', block: 'center' });
            if (!img.complete) {
              await new Promise<void>((res) => {
                img.addEventListener('load', () => res(), { once: true });
                img.addEventListener('error', () => res(), { once: true });
                setTimeout(() => res(), 3000);
              });
            }
          }
          window.scrollTo(0, 0);
          return imgs
            .filter((img) => !img.complete || img.naturalWidth === 0)
            .map((img) => img.getAttribute('src') || img.alt);
        });
        expect(routeBroken, `Broken images on ${route} (${theme})`).toEqual([]);

        const routeAlignFailures = await auditRowAlignments(page, `${route} (${theme})`);
        expect(
          routeAlignFailures,
          `Alignment failures on ${route} (${theme}):\n${routeAlignFailures.join('\n')}`,
        ).toEqual([]);

        if (route === '/tutorials/tut-knowledgebase-and-openwiki/') {
          const kbShowcase = page.getByTestId('tut-kb-visual-showcase');
          await kbShowcase.scrollIntoViewIfNeeded();
          await page.screenshot({
            path: join(outDir, `tut-kb-${theme}.png`),
            fullPage: false,
          });
        }
      }
    });
  }
});
