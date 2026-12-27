import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  getFreshnessForPath,
  loadFreshnessLedger,
  resetFreshnessLedgerCache,
} from '../../src/utils/docs-freshness.mjs';
import { getSidebar } from '../../src/utils/sidebar.mjs';
import { listDocPages } from '../../src/utils/page-index.mjs';

test("missing ledger entry always returns state 'unanchored' even for .generated.md and frontmatter code_anchors", () => {
  const sha = '8cd57a0d2f00112233445566778899aabbccdde0';
  const ledger = { head_commit: sha, pages: {} };
  const expected = {
    state: 'unanchored',
    shortCommit: '8cd57a0d2',
    commitUrl: `https://github.com/vox-foundation/vox/commit/${sha}`,
    title: null,
    anchorsCount: 0,
    brokenMentions: [],
  };

  assert.deepEqual(
    getFreshnessForPath('docs/src/reference/cli-command-surface.generated.md', undefined, { ledger }),
    expected,
  );
  assert.deepEqual(
    getFreshnessForPath('docs/src/tutorials/tut-getting-started.md', undefined, { ledger }),
    expected,
  );
  assert.deepEqual(
    getFreshnessForPath('docs/src/explanation/brand-new-page.md', undefined, { ledger }),
    expected,
  );
});

test("missing ledger entry falls back to shortCommit 'HEAD' and null commitUrl when head_commit is empty or non-hex", () => {
  for (const head_commit of ['', 'not-a-sha']) {
    const res = getFreshnessForPath(
      'docs/src/explanation/brand-new-page.md',
      undefined,
      { ledger: { head_commit, pages: {} } },
    );
    assert.equal(res.state, 'unanchored');
    assert.equal(res.shortCommit, 'HEAD');
    assert.equal(res.commitUrl, null);
    assert.equal(res.anchorsCount, 0);
    assert.deepEqual(res.brokenMentions, []);
  }
});

test('present ledger entries resolve across direct docs/src keys, bare relative keys, and src/content/docs filePaths', () => {
  const shaA = '1111111111222222222233333333334444444444';
  const shaB = 'abcdef1234567890abcdef1234567890abcdef12';
  const shaC = 'deadbeef0123456789deadbeef0123456789dead';
  const shaD = '9876543210fedcba9876543210fedcba98765432';
  const ledger = {
    head_commit: shaA,
    pages: {
      'docs/src/reference/a.md': {
        state: 'verified',
        last_verified_commit: shaA,
        title: 'Page A',
        anchors: [{ symbol: 'foo' }, { symbol: 'bar' }],
        broken_mentions: [],
      },
      'docs/src/explanation/b.md': {
        state: 'drifting',
        last_verified_commit: shaB,
        title: 'Page B',
        anchors: [{ symbol: 'baz' }],
        broken_mentions: ['crates/missing.rs'],
      },
      'docs/src/how-to/c.md': {
        state: 'broken',
        last_verified_commit: shaC,
        title: 'Page C',
        anchors: [],
        broken_mentions: ['old_fn', 'gone_type'],
      },
      'docs/src/architecture/d.md': {
        state: 'historical',
        last_verified_commit: shaD,
        title: 'Page D',
        anchors: [{ symbol: 'hist' }],
        broken_mentions: [],
      },
    },
  };

  assert.deepEqual(
    getFreshnessForPath('docs/src/reference/a.md', undefined, { ledger }),
    {
      state: 'verified',
      shortCommit: '111111111',
      commitUrl: `https://github.com/vox-foundation/vox/commit/${shaA}`,
      title: 'Page A',
      anchorsCount: 2,
      brokenMentions: [],
    },
  );
  assert.deepEqual(
    getFreshnessForPath('explanation/b.md', undefined, { ledger }),
    {
      state: 'drifting',
      shortCommit: 'abcdef123',
      commitUrl: `https://github.com/vox-foundation/vox/commit/${shaB}`,
      title: 'Page B',
      anchorsCount: 1,
      brokenMentions: ['crates/missing.rs'],
    },
  );
  assert.deepEqual(
    getFreshnessForPath(undefined, 'src/content/docs/how-to/c.md', { ledger }),
    {
      state: 'broken',
      shortCommit: 'deadbeef0',
      commitUrl: `https://github.com/vox-foundation/vox/commit/${shaC}`,
      title: 'Page C',
      anchorsCount: 0,
      brokenMentions: ['old_fn', 'gone_type'],
    },
  );
  assert.deepEqual(
    getFreshnessForPath(undefined, 'src/content/docs/architecture/d.md', { ledger }),
    {
      state: 'historical',
      shortCommit: '987654321',
      commitUrl: `https://github.com/vox-foundation/vox/commit/${shaD}`,
      title: 'Page D',
      anchorsCount: 1,
      brokenMentions: [],
    },
  );
});

test('loadFreshnessLedger stays in lockstep with contracts/reports/docs-freshness/ledger.v1.json schema expected by llms.spec.ts', () => {
  resetFreshnessLedgerCache();
  const ledger = loadFreshnessLedger();
  assert.equal(typeof ledger.pages, 'object');
  assert.ok(ledger.pages !== null);
  assert.ok(Object.keys(ledger.pages).length > 500, 'expected > 500 pages in freshness ledger');
});

test('getFreshnessForPath strips optional docs-astro/ prefix from src/content/docs filePaths', () => {
  const sha = 'abcdef1234567890abcdef1234567890abcdef12';
  const ledger = {
    head_commit: sha,
    pages: {
      'docs/src/how-to/guide.md': {
        state: 'verified',
        last_verified_commit: sha,
        title: 'Guide',
        anchors: [{ symbol: 'foo' }],
        broken_mentions: [],
      },
      'docs/src/tutorials/walkthrough.mdx': {
        state: 'drifting',
        last_verified_commit: sha,
        title: 'Walkthrough',
        anchors: [],
        broken_mentions: ['stale_fn'],
      },
    },
  };

  assert.deepEqual(
    getFreshnessForPath(undefined, 'docs-astro/src/content/docs/how-to/guide.md', { ledger }),
    {
      state: 'verified',
      shortCommit: 'abcdef123',
      commitUrl: `https://github.com/vox-foundation/vox/commit/${sha}`,
      title: 'Guide',
      anchorsCount: 1,
      brokenMentions: [],
    },
  );
  assert.deepEqual(
    getFreshnessForPath(undefined, 'docs-astro\\src\\content\\docs\\tutorials\\walkthrough.mdx', { ledger }),
    {
      state: 'drifting',
      shortCommit: 'abcdef123',
      commitUrl: `https://github.com/vox-foundation/vox/commit/${sha}`,
      title: 'Walkthrough',
      anchorsCount: 0,
      brokenMentions: ['stale_fn'],
    },
  );
});

function flattenSidebarItems(nodes, out = []) {
  for (const node of nodes) {
    if (Array.isArray(node.items)) {
      flattenSidebarItems(node.items, out);
    } else if (node.link) {
      out.push(node);
    }
  }
  return out;
}

test('getSidebar omits managed _redirects routes, excludes SUMMARY.md, matches .MD/.MDX case-insensitively, and never falls back .mdx to .md', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'vox-sidebar-test-'));
  try {
    const docsSrc = join(tmp, 'docs', 'src');
    const guidesDir = join(docsSrc, 'guides');
    const redirectsDir = join(tmp, 'docs-astro', 'public');
    mkdirSync(guidesDir, { recursive: true });
    mkdirSync(redirectsDir, { recursive: true });

    writeFileSync(join(docsSrc, 'SUMMARY.md'), '---\ntitle: "Summary"\n---\n');
    writeFileSync(
      join(guidesDir, 'redirected-stub.md'),
      '---\ntitle: "Redirected Stub"\ncategory: "How-To Guides"\n---\n',
    );
    writeFileSync(
      join(guidesDir, 'keep-upper.MD'),
      '---\ntitle: "Uppercase Markdown"\ncategory: "How-To Guides"\n---\n',
    );
    writeFileSync(
      join(guidesDir, 'mdx-only.mdx'),
      '---\ntitle: "MDX No Fallback"\ncategory: "How-To Guides"\n---\n',
    );
    writeFileSync(
      join(guidesDir, 'mdx-exact.mdx'),
      '---\ntitle: "MDX Exact Key"\ncategory: "How-To Guides"\n---\n',
    );

    writeFileSync(
      join(redirectsDir, '_redirects'),
      [
        '# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS',
        '/guides/redirected-stub/ /guides/keep-upper/ 301',
        '/guides/* /guides/ 301',
        '# END OPENWIKI-CONSOLIDATED-REDIRECTS',
        '',
      ].join('\n'),
    );

    const ledger = {
      head_commit: '1111111111222222222233333333334444444444',
      pages: {
        // Deliberately key the .md path while disk holds mdx-only.mdx: must NOT fall back .mdx -> .md.
        'docs/src/guides/mdx-only.md': { state: 'drifting' },
        // Exact .mdx key MUST match and emit the Drifting badge.
        'docs/src/guides/mdx-exact.mdx': { state: 'drifting' },
      },
    };

    const items = flattenSidebarItems(getSidebar({ repoRoot: tmp, ledger }));
    const byLink = new Map(items.map((item) => [item.link, item]));

    assert.equal(byLink.has('summary'), false, 'SUMMARY.md must be excluded from sidebar');
    assert.equal(
      byLink.has('guides/redirected-stub'),
      false,
      'managed _redirects source route must be omitted from sidebar',
    );
    assert.equal(
      byLink.has('guides/keep-upper'),
      true,
      'uppercase .MD file must be included in sidebar',
    );

    const mdxOnly = byLink.get('guides/mdx-only');
    assert.ok(mdxOnly, 'mdx-only.mdx must appear in sidebar');
    assert.equal(
      mdxOnly.badge,
      undefined,
      'sidebar must NOT fall back .mdx -> .md ledger key',
    );

    const mdxExact = byLink.get('guides/mdx-exact');
    assert.ok(mdxExact, 'mdx-exact.mdx must appear in sidebar');
    assert.deepEqual(mdxExact.badge, { text: 'Drifting', variant: 'caution' });
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test('listDocPages(docsSrc, { repoRoot }) omits managed _redirects routes and SUMMARY.md', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'vox-page-index-test-'));
  try {
    const docsSrc = join(tmp, 'docs', 'src');
    const guidesDir = join(docsSrc, 'guides');
    const redirectsDir = join(tmp, 'docs-astro', 'public');
    mkdirSync(guidesDir, { recursive: true });
    mkdirSync(redirectsDir, { recursive: true });

    writeFileSync(join(docsSrc, 'SUMMARY.md'), '---\ntitle: "Summary"\n---\n');
    writeFileSync(
      join(guidesDir, 'redirected-stub.md'),
      '---\ntitle: "Redirected Stub"\ncategory: "How-To Guides"\n---\n',
    );
    writeFileSync(
      join(guidesDir, 'active-guide.md'),
      '---\ntitle: "Active Guide"\ncategory: "How-To Guides"\n---\n',
    );
    writeFileSync(
      join(redirectsDir, '_redirects'),
      [
        '# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS',
        '/guides/redirected-stub/ /guides/active-guide/ 301',
        '/guides/* /guides/ 301',
        '# END OPENWIKI-CONSOLIDATED-REDIRECTS',
        '',
      ].join('\n'),
    );

    const pages = listDocPages(docsSrc, { repoRoot: tmp });
    const ids = new Set(pages.map((p) => p.id));

    assert.equal(ids.has('summary'), false, 'SUMMARY.md must be excluded from listDocPages');
    assert.equal(
      ids.has('guides/redirected-stub'),
      false,
      'managed _redirects source route must be omitted from listDocPages',
    );
    assert.equal(
      ids.has('guides/active-guide'),
      true,
      'active guide must remain present in listDocPages',
    );
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});
