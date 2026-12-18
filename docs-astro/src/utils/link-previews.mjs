import { statusPolicy } from './page-status.mjs';

/** Plain text of a markdown snippet (emphasis, code ticks, links, tags removed), cut to `max` chars. */
export function summaryText(md, max = 220) {
  const text = md
    .replace(/<[^>]+>/g, '')
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/`([^`]*)`/g, '$1')
    // Paired emphasis only, so snake_case identifiers keep their underscores.
    .replace(/(\*\*|\*|__)(?=\S)([\s\S]*?\S)\1/g, '$2')
    .replace(/(^|\W)_(?=\S)([\s\S]*?\S)_(?=\W|$)/g, '$1$2')
    .replace(/\s+/g, ' ')
    .trim();
  if (text.length <= max) return text;
  const cut = text.slice(0, max);
  return `${cut.slice(0, cut.lastIndexOf(' ')).replace(/[\s,;:.]+$/, '')}…`;
}

/**
 * The link-preview index served at /previews.json: page URL path → { t: title, d: one-line text,
 * s?: status label }. `d` is the frontmatter description (unless generated filler), else the kb:summary block. Pages with
 * neither are left out, so the client shows no card for them.
 *
 * @param {readonly { id: string; body?: string; data: { title: string; description?: string; status?: unknown } }[]} docs
 */
export function previewIndex(docs) {
  /** @type {Record<string, { t: string; d: string; s?: string }>} */
  const out = {};
  for (const doc of docs) {
    const summary = doc.body?.match(/<!--\s*kb:summary\s*-->([\s\S]*?)<!--\s*\/kb:summary\s*-->/)?.[1];
    // Generated filler ("Official documentation for <title> for the Vox language…") only restates the title.
    const description = /^Official documentation for /.test(doc.data.description ?? '') ? '' : doc.data.description;
    const d = summaryText(description || summary || '');
    if (!d) continue;
    const slug = doc.id.replace(/(^|\/)index$/, '');
    const entry = { t: doc.data.title, d };
    if (statusPolicy(doc.data.status).banner) entry.s = String(doc.data.status).trim().toLowerCase();
    out[slug ? `/${slug}/` : '/'] = entry;
  }
  return out;
}
