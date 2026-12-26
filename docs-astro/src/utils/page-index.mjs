import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import matter from 'gray-matter';
import { docSlug } from './doc-slug.mjs';
import { statusPolicy } from './page-status.mjs';
import { DEFAULT_REPO_ROOT } from './repo-mounts.mjs';

const MANAGED_REDIRECTS_START = '# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS';
const MANAGED_REDIRECTS_END = '# END OPENWIKI-CONSOLIDATED-REDIRECTS';

function loadManagedRedirectFroms(repoRoot) {
  const froms = new Set();
  const redirectsPath = join(repoRoot, 'docs-astro', 'public', '_redirects');
  let content;
  try {
    content = readFileSync(redirectsPath, 'utf8');
  } catch {
    return froms;
  }
  let inManaged = false;
  for (const line of content.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (trimmed === MANAGED_REDIRECTS_START) {
      inManaged = true;
      continue;
    }
    if (trimmed === MANAGED_REDIRECTS_END) {
      inManaged = false;
      continue;
    }
    if (!inManaged || !trimmed || trimmed.startsWith('#')) continue;
    const parts = trimmed.split(/\s+/);
    if (parts.length >= 2) {
      const raw = parts[0].trim().toLowerCase();
      if (!raw || raw.endsWith('*')) continue;
      froms.add(raw === '/' ? '/' : `/${raw.replace(/^\/+|\/+$/g, '')}/`);
    }
  }
  return froms;
}

/**
 * Recursively walks docsSrc to collect all .md/.mdx pages excluding archive/, .well-known/, SUMMARY.md, and managed _redirects sources.
 *
 * @param {string} docsSrc - Absolute or relative path to docs/src
 * @param {{ repoRoot?: string }} [options] - Optional overrides (defaults repoRoot to DEFAULT_REPO_ROOT)
 * @returns {Array<{ relPath: string, id: string, title: string, description: string, category: string, sort_order: number | null, status: string }>}
 */
export function listDocPages(docsSrc, options = {}) {
  const repoRoot = options.repoRoot ?? DEFAULT_REPO_ROOT;
  const pages = [];
  const excludedRoutes = loadManagedRedirectFroms(repoRoot);

  function walk(currentDir) {
    const entries = readdirSync(currentDir, { withFileTypes: true });
    for (const entry of entries) {
      const fullPath = join(currentDir, entry.name);
      if (entry.isDirectory()) {
        if (entry.name === 'archive' || entry.name === '.well-known') {
          continue;
        }
        walk(fullPath);
      } else if (/\.mdx?$/i.test(entry.name) && entry.name.toUpperCase() !== 'SUMMARY.MD') {
        const relPath = relative(docsSrc, fullPath).replace(/\\/g, '/');
        const id = docSlug(relPath);
        const route = id ? `/${id}/` : '/';
        if (excludedRoutes.has(route)) {
          continue;
        }
        const raw = readFileSync(fullPath, 'utf8');
        const { data } = matter(raw);

        const title = typeof data.title === 'string' ? data.title.trim() : '';
        const description = typeof data.description === 'string' ? data.description.trim() : '';
        const category = typeof data.category === 'string' ? data.category.trim() : '';
        const sort_order = typeof data.sort_order === 'number' ? data.sort_order : null;
        const status = typeof data.status === 'string' ? data.status.trim() : '';

        pages.push({
          relPath,
          id,
          title,
          description,
          category,
          sort_order,
          status,
        });
      }
    }
  }

  walk(docsSrc);
  return pages;
}

/**
 * Returns a Set of URL pathnames (e.g. `/<id>/`, or `/` for root) for pages whose statusPolicy says noindex.
 *
 * @param {Array<{ id: string, status: string }>} pages
 * @returns {Set<string>}
 */
export function noindexRoutes(pages) {
  const routes = new Set();
  for (const page of pages) {
    const policy = statusPolicy(page.status);
    if (policy.noindex) {
      const path = page.id ? `/${page.id}/` : '/';
      routes.add(path);
    }
  }
  return routes;
}

/**
 * Returns a sorted array of document IDs whose status belongs in the Internals section.
 *
 * @param {Array<{ id: string, status: string }>} pages
 * @returns {string[]}
 */
export function internalsDocIds(pages) {
  const ids = [];
  for (const page of pages) {
    const policy = statusPolicy(page.status);
    if (policy.internals) {
      ids.push(page.id);
    }
  }
  return ids.sort();
}
