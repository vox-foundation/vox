import { test } from 'node:test';
import assert from 'node:assert/strict';
import { previewIndex, summaryText } from '../../src/utils/link-previews.mjs';

const doc = (id, data, body = '') => ({ id, data: { title: id, ...data }, body });

test('keys are the page URL path with a trailing slash; the index page is "/"', () => {
  const idx = previewIndex([doc('architecture/foo', { description: 'Foo.' }), doc('index', { description: 'Home.' })]);
  assert.deepEqual(Object.keys(idx).sort(), ['/', '/architecture/foo/']);
});

test('description is preferred over the kb:summary block', () => {
  const body = '# T\n\n<!-- kb:summary -->\nLong summary.\n<!-- /kb:summary -->\n';
  assert.equal(previewIndex([doc('a', { description: 'Short.' }, body)])['/a/'].d, 'Short.');
});

test('without a description, the kb:summary block is used, stripped of markdown and links', () => {
  const body = '<!-- kb:summary -->\nUses **bold**, `code` and [a link](../x.md).\n<!-- /kb:summary -->';
  assert.equal(previewIndex([doc('a', {}, body)])['/a/'].d, 'Uses bold, code and a link.');
});

test('snake_case identifiers keep their underscores; emphasis markers still go', () => {
  assert.equal(
    summaryText('uses `vox_skill_list`, state_machine, swc_ecma_* and __strong__ _em_ text'),
    'uses vox_skill_list, state_machine, swc_ecma_* and strong em text',
  );
});

test('long text is cut at a word boundary with an ellipsis', () => {
  const out = summaryText('word '.repeat(100), 40);
  assert.ok(out.length <= 41, out);
  assert.ok(out.endsWith('…'));
  assert.ok(!out.includes('wor…'));
});

test('generated filler descriptions are ignored in favour of the summary, or no card', () => {
  const filler = { description: 'Official documentation for X for the Vox language. Detailed technical reference.' };
  const body = '<!-- kb:summary -->\nReal summary.\n<!-- /kb:summary -->';
  assert.equal(previewIndex([doc('a', filler, body)])['/a/'].d, 'Real summary.');
  assert.deepEqual(previewIndex([doc('b', filler)]), {});
});

test('pages with neither description nor summary are left out', () => {
  assert.deepEqual(previewIndex([doc('bare', {}, '# Just a heading')]), {});
});

test('a non-current status rides along so the card can label it', () => {
  const idx = previewIndex([doc('r', { description: 'R.', status: 'research' }), doc('c', { description: 'C.', status: 'current' })]);
  assert.equal(idx['/r/'].s, 'research');
  assert.equal(idx['/c/'].s, undefined);
});
