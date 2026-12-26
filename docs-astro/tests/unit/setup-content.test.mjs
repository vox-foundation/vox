import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, existsSync, readFileSync, writeFileSync, mkdirSync, symlinkSync, lstatSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { prepareMirrorDir, MIRROR_MARKER } from '../../scripts/setup-content.mjs';

test('prepareMirrorDir: (a) unmarked real directory holding a file throws and preserves content', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'vox-mirror-test-a-'));
  try {
    const mirrorPath = join(tmp, 'content-docs');
    mkdirSync(mirrorPath);
    const secretFile = join(mirrorPath, 'preserve.txt');
    writeFileSync(secretFile, 'important content');

    assert.throws(
      () => prepareMirrorDir(mirrorPath),
      /missing \.vox-docs-mirror/
    );

    assert.equal(existsSync(secretFile), true);
    assert.equal(readFileSync(secretFile, 'utf8'), 'important content');
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test('prepareMirrorDir: (b) symlink at mirror path pointing to temp dir with file is unlinked, target survives, fresh marked dir created', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'vox-mirror-test-b-'));
  try {
    const targetDir = join(tmp, 'real-target');
    mkdirSync(targetDir);
    const targetFile = join(targetDir, 'survive.txt');
    writeFileSync(targetFile, 'target content');

    const mirrorPath = join(tmp, 'mirror-link');
    symlinkSync(targetDir, mirrorPath, 'dir');

    prepareMirrorDir(mirrorPath);

    // Target directory and file should still be untouched
    assert.equal(existsSync(targetFile), true);
    assert.equal(readFileSync(targetFile, 'utf8'), 'target content');

    // Mirror path should now be a real marked directory, not a symlink
    const stat = lstatSync(mirrorPath);
    assert.equal(stat.isDirectory(), true);
    assert.equal(stat.isSymbolicLink(), false);
    assert.equal(existsSync(join(mirrorPath, MIRROR_MARKER)), true);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test('prepareMirrorDir: (c) marked mirror dir replaced by fresh dir containing only marker', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'vox-mirror-test-c-'));
  try {
    const mirrorPath = join(tmp, 'content-docs');
    mkdirSync(mirrorPath);
    writeFileSync(join(mirrorPath, MIRROR_MARKER), '');
    writeFileSync(join(mirrorPath, 'stale.txt'), 'old state');

    prepareMirrorDir(mirrorPath);

    assert.equal(existsSync(join(mirrorPath, MIRROR_MARKER)), true);
    assert.equal(existsSync(join(mirrorPath, 'stale.txt')), false);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test('prepareMirrorDir: (d) non-existent path created with marker', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'vox-mirror-test-d-'));
  try {
    const mirrorPath = join(tmp, 'content-docs');
    assert.equal(existsSync(mirrorPath), false);

    prepareMirrorDir(mirrorPath);

    assert.equal(existsSync(mirrorPath), true);
    assert.equal(existsSync(join(mirrorPath, MIRROR_MARKER)), true);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test('prepareMirrorDir: (e) omits consolidated _redirects sources from mirrorPath, keeps siblings symlinked, leaves sourceDir untouched', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'vox-mirror-test-e-'));
  try {
    const repoRoot = tmp;
    const sourceDir = join(repoRoot, 'docs', 'src');
    const mirrorPath = join(repoRoot, 'docs-astro', 'src', 'content', 'docs');
    const redirectsDir = join(repoRoot, 'docs-astro', 'public');

    mkdirSync(join(sourceDir, 'adr'), { recursive: true });
    mkdirSync(join(sourceDir, 'ref', 'nested'), { recursive: true });
    mkdirSync(join(sourceDir, 'guides'), { recursive: true });
    mkdirSync(redirectsDir, { recursive: true });

    // Top-level redirect stub and non-stub sibling
    writeFileSync(join(sourceDir, 'ref-cli.md'), '---\ntitle: "CLI (redirect)"\n---\n');
    writeFileSync(join(sourceDir, 'index.md'), '---\ntitle: "Home"\n---\n');

    // Directory with redirect stub + real sibling
    writeFileSync(join(sourceDir, 'adr', 'README.md'), '---\ntitle: "ADR Mirror"\n---\n');
    writeFileSync(join(sourceDir, 'adr', 'index.md'), '---\ntitle: "ADR Index"\n---\n');

    // Nested redirect stub + sibling
    writeFileSync(join(sourceDir, 'ref', 'env-vars.md'), '---\ntitle: "Env (redirect)"\n---\n');
    writeFileSync(join(sourceDir, 'ref', 'nested', 'old-stub.md'), '---\ntitle: "Old (redirect)"\n---\n');
    writeFileSync(join(sourceDir, 'ref', 'nested', 'keep.md'), '---\ntitle: "Keep"\n---\n');

    // Untouched sibling directory with no redirect stubs
    writeFileSync(join(sourceDir, 'guides', 'intro.md'), '---\ntitle: "Intro"\n---\n');

    writeFileSync(
      join(redirectsDir, '_redirects'),
      [
        '/archive/* /retired/ 301',
        '',
        '# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS',
        '/adr/readme/ /adr/ 301',
        '/ref-cli/ /reference/cli/ 301',
        '/ref/env-vars/ /reference/env-vars/ 301',
        '/ref/nested/old-stub/ /reference/new/ 301',
        '# END OPENWIKI-CONSOLIDATED-REDIRECTS',
        '',
      ].join('\n')
    );

    prepareMirrorDir(mirrorPath, sourceDir, repoRoot);

    // Consolidated redirect sources are omitted from mirrorPath
    assert.equal(existsSync(join(mirrorPath, 'ref-cli.md')), false);
    assert.equal(existsSync(join(mirrorPath, 'adr', 'README.md')), false);
    assert.equal(existsSync(join(mirrorPath, 'ref', 'env-vars.md')), false);
    assert.equal(existsSync(join(mirrorPath, 'ref', 'nested', 'old-stub.md')), false);

    // Real directories created where filtering occurred; siblings stay symlinked
    assert.equal(lstatSync(join(mirrorPath, 'adr')).isSymbolicLink(), false);
    assert.equal(lstatSync(join(mirrorPath, 'adr', 'index.md')).isSymbolicLink(), true);
    assert.equal(lstatSync(join(mirrorPath, 'ref')).isSymbolicLink(), false);
    assert.equal(lstatSync(join(mirrorPath, 'ref', 'nested')).isSymbolicLink(), false);
    assert.equal(lstatSync(join(mirrorPath, 'ref', 'nested', 'keep.md')).isSymbolicLink(), true);
    assert.equal(lstatSync(join(mirrorPath, 'index.md')).isSymbolicLink(), true);

    // Directory without any managed redirect source stays a single directory symlink
    assert.equal(lstatSync(join(mirrorPath, 'guides')).isSymbolicLink(), true);

    // Source files in docs/src remain completely untouched
    assert.equal(existsSync(join(sourceDir, 'ref-cli.md')), true);
    assert.equal(existsSync(join(sourceDir, 'adr', 'README.md')), true);
    assert.equal(existsSync(join(sourceDir, 'ref', 'env-vars.md')), true);
    assert.equal(existsSync(join(sourceDir, 'ref', 'nested', 'old-stub.md')), true);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});
