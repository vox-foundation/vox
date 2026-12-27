import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveDocLink, rewriteImageUrl, remarkDocLinks } from '../../src/plugins/remark-doc-links.mjs';

const thisDir = fileURLToPath(new URL('.', import.meta.url));
const repoRoot = resolve(thisDir, '../../..');
const docsSrc = join(repoRoot, 'docs/src');
const repoUrl = 'https://github.com/vox-foundation/vox';

const ctx = {
  repoRoot,
  docsSrc,
  repoUrl,
  strict: true,
};

test('untouched URLs: external, protocol-relative, anchors, site-absolute, mailto', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  assert.equal(resolveDocLink('https://example.com/foo', fromFile, ctx), null);
  assert.equal(resolveDocLink('http://example.com/foo', fromFile, ctx), null);
  assert.equal(resolveDocLink('//cdn.example.com/lib.js', fromFile, ctx), null);
  assert.equal(resolveDocLink('#section-anchor', fromFile, ctx), null);
  assert.equal(resolveDocLink('/site/absolute/path', fromFile, ctx), null);
  assert.equal(resolveDocLink('mailto:hello@voxlang.org', fromFile, ctx), null);
});

test('in-docs relative links: cli.md with anchor', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const res = resolveDocLink('../reference/cli.md#vox-init', fromFile, ctx);
  assert.deepEqual(res, { href: '/reference/cli/#vox-init' });
});

test('in-docs relative links: installation.md', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const res = resolveDocLink('../reference/installation.md', fromFile, ctx);
  assert.deepEqual(res, { href: '/reference/installation/' });
});

test('in-docs relative links: index.mdx at docs root', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const res = resolveDocLink('../index.mdx', fromFile, ctx);
  assert.deepEqual(res, { href: '/' });
});

test('in-docs relative links: README.md in adr directory', () => {
  const fromFile = join(docsSrc, 'adr/001-architecture-records.md');
  const res = resolveDocLink('./README.md', fromFile, ctx);
  assert.deepEqual(res, { href: '/adr/readme/' });
});

test('in-docs relative links: missing target throws in strict mode', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  assert.throws(
    () => resolveDocLink('../reference/nonexistent-file-404.md', fromFile, ctx),
    /remark-doc-links: Target not found/
  );
});

test('out-of-tree file with line number and line range', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const resSingle = resolveDocLink('../../../crates/vox-cli/src/main.rs:42', fromFile, ctx);
  assert.deepEqual(resSingle, {
    href: 'https://github.com/vox-foundation/vox/blob/main/crates/vox-cli/src/main.rs#L42',
  });

  const resRange = resolveDocLink('../../../crates/vox-cli/src/main.rs:10-20', fromFile, ctx);
  assert.deepEqual(resRange, {
    href: 'https://github.com/vox-foundation/vox/blob/main/crates/vox-cli/src/main.rs#L10-L20',
  });
});

test('out-of-tree directory links to /tree/main/', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const res = resolveDocLink('../../../crates/vox-cli', fromFile, ctx);
  assert.deepEqual(res, {
    href: 'https://github.com/vox-foundation/vox/tree/main/crates/vox-cli',
  });
});

test('out-of-tree AGENTS.md links to /repo/agents-md/ when mountsMap is provided', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const ctxWithMounts = {
    ...ctx,
    mountsMap: new Map([['AGENTS.md', 'agents-md']]),
  };
  const res = resolveDocLink('../../../AGENTS.md', fromFile, ctxWithMounts);
  assert.deepEqual(res, {
    href: '/repo/agents-md/',
  });
});

test('out-of-tree unmounted .md links to GitHub blob', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  // With empty mountsMap, AGENTS.md is unmounted
  const ctxNoMounts = {
    ...ctx,
    mountsMap: new Map(),
  };
  const res = resolveDocLink('../../../AGENTS.md', fromFile, ctxNoMounts);
  assert.deepEqual(res, {
    href: 'https://github.com/vox-foundation/vox/blob/main/AGENTS.md',
  });
});

test('docs/src/archive/ links to GitHub blob', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const res = resolveDocLink('../archive/how-to-islands-and-pages.md', fromFile, ctx);
  assert.deepEqual(res, {
    href: 'https://github.com/vox-foundation/vox/blob/main/docs/src/archive/how-to-islands-and-pages.md',
  });
});

test('docs/superpowers/ links to GitHub blob', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  const ctxWithMounts = {
    ...ctx,
    mountsMap: new Map([['AGENTS.md', 'agents-md']]),
  };
  const res = resolveDocLink('../../../docs/superpowers/antigravity-handoff-ledger.md', fromFile, ctxWithMounts);
  assert.deepEqual(res, {
    href: 'https://github.com/vox-foundation/vox/blob/main/docs/superpowers/antigravity-handoff-ledger.md',
  });
});

test('wrapper base path: mounted_from frontmatter resolves links relative to repo source', () => {
  const plugin = remarkDocLinks({
    repoRoot,
    docsSrc,
    repoUrl,
    strict: true,
    mountsMap: new Map([
      ['AGENTS.md', 'agents-md'],
      ['crates/vox-cli/README.md', 'crates-vox-cli-readme-md'],
    ]),
  });

  const fakeTree = {
    type: 'root',
    children: [
      {
        type: 'paragraph',
        children: [
          {
            type: 'link',
            url: 'Cargo.toml',
            children: [{ type: 'text', value: 'Cargo.toml' }],
          },
        ],
      },
    ],
  };

  const fakeFile = {
    path: join(repoRoot, 'docs-astro/src/content/docs/repo/crates-vox-cli-readme-md.md'),
    data: {
      astro: {
        frontmatter: {
          mounted_from: 'crates/vox-cli/README.md',
        },
      },
    },
  };

  plugin(fakeTree, fakeFile);

  const linkNode = fakeTree.children[0].children[0];
  assert.equal(
    linkNode.url,
    'https://github.com/vox-foundation/vox/blob/main/crates/vox-cli/Cargo.toml'
  );
});

test('repo escape path throws in strict mode', () => {
  const fromFile = join(docsSrc, 'tutorials/tut-getting-started.md');
  assert.throws(
    () => resolveDocLink('../../../../../../../etc/passwd', fromFile, ctx),
    /resolves outside repository root/
  );
});

test('mounted_from outside repoRoot or unlisted in mountsMap is ignored and cannot bypass strict mode', () => {
  const plugin = remarkDocLinks({
    repoRoot,
    docsSrc,
    repoUrl,
    mountsMap: new Map([['AGENTS.md', 'agents-md']]),
  });

  for (const badMountedFrom of ['../../outside', '/etc/passwd', 'crates/vox-cli/README.md']) {
    const fakeTree = {
      type: 'root',
      children: [
        {
          type: 'paragraph',
          children: [
            {
              type: 'link',
              url: '../reference/nonexistent-file-404.md',
              children: [{ type: 'text', value: 'broken' }],
            },
          ],
        },
      ],
    };

    const fakeFile = {
      path: join(docsSrc, 'tutorials/tut-getting-started.md'),
      data: {
        astro: {
          frontmatter: {
            mounted_from: badMountedFrom,
          },
        },
      },
    };

    assert.throws(
      () => plugin(fakeTree, fakeFile),
      /remark-doc-links: Target not found/,
      `mounted_from='${badMountedFrom}' must be ignored so strict mode stays enforced`
    );
  }
});

test('symlink escape target throws in strict mode for links and images', { skip: process.platform === 'win32' }, () => {
  const tmpRepo = mkdtempSync(join(tmpdir(), 'remark-doc-links-repo-'));
  const tmpOutside = mkdtempSync(join(tmpdir(), 'remark-doc-links-out-'));
  try {
    const tmpDocsDir = join(tmpRepo, 'docs/src/tutorials');
    mkdirSync(tmpDocsDir, { recursive: true });
    const fromFile = join(tmpDocsDir, 'page.md');
    writeFileSync(fromFile, '# Page\n');

    const outsideSecret = join(tmpOutside, 'secret.txt');
    const outsideImg = join(tmpOutside, 'secret.png');
    writeFileSync(outsideSecret, 'secret');
    writeFileSync(outsideImg, 'png');

    symlinkSync(outsideSecret, join(tmpDocsDir, 'escape-link.md'));
    symlinkSync(outsideImg, join(tmpDocsDir, 'escape-img.png'));

    const tmpCtx = {
      repoRoot: tmpRepo,
      docsSrc: join(tmpRepo, 'docs/src'),
      repoUrl,
      strict: true,
    };

    assert.throws(
      () => resolveDocLink('./escape-link.md', fromFile, tmpCtx),
      /resolves outside repository root via symlink/
    );
    assert.throws(
      () => rewriteImageUrl('./escape-img.png', fromFile, tmpCtx),
      /resolves outside repository root via symlink/
    );
  } finally {
    rmSync(tmpRepo, { recursive: true, force: true });
    rmSync(tmpOutside, { recursive: true, force: true });
  }
});
