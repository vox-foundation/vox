import { existsSync, readFileSync, realpathSync, statSync } from 'node:fs';
import { dirname, extname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { docSlug } from '../utils/doc-slug.mjs';
import { discoverMounts, loadMountContract, DEFAULT_REPO_ROOT, DEFAULT_DOCS_SRC } from '../utils/repo-mounts.mjs';

const MANAGED_REDIRECTS_START = '# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS';
const MANAGED_REDIRECTS_END = '# END OPENWIKI-CONSOLIDATED-REDIRECTS';
const MAX_REDIRECT_HOPS = 5;

function normalizeRedirectRoute(raw) {
  const trimmed = String(raw || '').trim().toLowerCase();
  if (!trimmed) return '';
  if (trimmed === '/') return '/';
  return `/${trimmed.replace(/^\/+|\/+$/g, '')}/`;
}

/**
 * Loads the managed `# BEGIN OPENWIKI-CONSOLIDATED-REDIRECTS ... # END OPENWIKI-CONSOLIDATED-REDIRECTS`
 * `from -> to` redirect map from `docs-astro/public/_redirects`, normalizing routes to `/foo/` lowercase.
 *
 * @param {string} repoRoot
 * @returns {Map<string, string>}
 */
export function loadManagedRedirects(repoRoot) {
  const map = new Map();
  if (!repoRoot) return map;
  const redirectsPath = join(repoRoot, 'docs-astro', 'public', '_redirects');
  let content;
  try {
    content = readFileSync(redirectsPath, 'utf8');
  } catch {
    return map;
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
      const rawFrom = parts[0].trim();
      const rawTo = parts[1].trim();
      if (!rawFrom || rawFrom.endsWith('*') || !rawTo) continue;
      const fromNorm = normalizeRedirectRoute(rawFrom);
      const toNorm = normalizeRedirectRoute(rawTo);
      if (fromNorm && toNorm && fromNorm !== toNorm) {
        map.set(fromNorm, toNorm);
      }
    }
  }
  return map;
}

function resolveManagedRedirect(route, managedRedirects) {
  let current = normalizeRedirectRoute(route);
  if (!current || !managedRedirects.has(current)) {
    return route;
  }
  const visited = new Set([current]);
  for (let hops = 0; hops < MAX_REDIRECT_HOPS; hops++) {
    const rawNext = managedRedirects.get(current);
    if (!rawNext) break;
    const next = normalizeRedirectRoute(rawNext);
    if (!next || next === current || visited.has(next)) {
      break;
    }
    visited.add(next);
    current = next;
    if (!managedRedirects.has(current)) {
      break;
    }
  }
  return current;
}

/**
 * Verifies that an existing target path's resolved realpath stays inside the realpath of `ctx.repoRoot`.
 * Throws in strict mode on symlink escape; warns and returns false in non-strict mode.
 */
function checkRealpathInsideRepo(absTarget, url, fromFile, ctx, kind) {
  let realRepoRoot;
  let realTarget;
  try {
    realRepoRoot = realpathSync(ctx.repoRoot);
    realTarget = realpathSync(absTarget);
  } catch (err) {
    const msg = `remark-doc-links: Failed to resolve realpath for ${kind} '${url}' in '${fromFile}': ${err.message}`;
    if (ctx.strict) {
      throw new Error(msg);
    }
    console.warn(`[${msg}]`);
    return false;
  }
  const realRel = relative(realRepoRoot, realTarget).replace(/\\/g, '/');
  if (realRel.startsWith('..') || isAbsolute(realRel)) {
    const msg = `remark-doc-links: ${kind} '${url}' in '${fromFile}' resolves outside repository root via symlink: '${realTarget}'`;
    if (ctx.strict) {
      throw new Error(msg);
    }
    console.warn(`[${msg}]`);
    return false;
  }
  return true;
}

/**
 * Rewrites a relative image URL in an out-of-tree mounted page to GitHub raw URL.
 */
export function rewriteImageUrl(url, fromFile, ctx) {
  if (typeof url !== 'string' || !url.trim()) return url;
  const trimmed = url.trim();

  if (
    trimmed.startsWith('http://') ||
    trimmed.startsWith('https://') ||
    trimmed.startsWith('//') ||
    trimmed.startsWith('/') ||
    trimmed.startsWith('data:') ||
    trimmed.startsWith('#')
  ) {
    return url;
  }

  const hashIndex = trimmed.indexOf('#');
  let beforeHash = hashIndex !== -1 ? trimmed.slice(0, hashIndex) : trimmed;
  const fragment = hashIndex !== -1 ? trimmed.slice(hashIndex) : '';

  const queryIndex = beforeHash.indexOf('?');
  let pathPart = queryIndex !== -1 ? beforeHash.slice(0, queryIndex) : beforeHash;
  const query = queryIndex !== -1 ? beforeHash.slice(queryIndex) : '';

  let decodedPath = pathPart;
  try {
    decodedPath = decodeURI(pathPart);
  } catch {
    // Keep raw
  }

  const fromDir = dirname(fromFile);
  let absTarget = resolve(fromDir, decodedPath);
  if (!existsSync(absTarget)) {
    const ext = extname(absTarget).toLowerCase();
    if (ext === '.md') {
      const altMdx = `${absTarget.slice(0, -3)}.mdx`;
      if (existsSync(altMdx)) absTarget = altMdx;
    } else if (ext === '.mdx') {
      const altMd = `${absTarget.slice(0, -4)}.md`;
      if (existsSync(altMd)) absTarget = altMd;
    }
  }

  const relToRepo = relative(ctx.repoRoot, absTarget).replace(/\\/g, '/');
  if (relToRepo.startsWith('..') || isAbsolute(relToRepo)) {
    throw new Error(
      `remark-doc-links: Image '${url}' in '${fromFile}' resolves outside repository root: '${absTarget}'`
    );
  }

  if (!existsSync(absTarget)) {
    console.warn(`[remark-doc-links] Mounted page image target not found: '${url}' in '${fromFile}'`);
  } else if (!checkRealpathInsideRepo(absTarget, url, fromFile, ctx, 'Image')) {
    return url;
  }

  const cleanRepoRel = relToRepo.replace(/^\/+/, '');
  return `${ctx.repoUrl}/raw/main/${cleanRepoRel}${query}${fragment}`;
}

/**
 * Resolves a Markdown link URL relative to the source file.
 *
 * @param {string} url - Link URL from Markdown AST
 * @param {string} fromFile - Absolute path to the source file
 * @param {{ repoRoot: string, docsSrc: string, repoUrl: string, strict: boolean, mountsMap?: Map<string, string>, managedRedirects?: Map<string, string> }} ctx
 * @returns {{ href: string } | null}
 */
export function resolveDocLink(url, fromFile, ctx) {
  if (typeof url !== 'string' || !url.trim()) return null;

  const trimmed = url.trim();

  // Leave untouched: protocol-relative, anchors, site-absolute, or URLs with scheme (http, https, mailto, etc.)
  if (
    trimmed.startsWith('#') ||
    trimmed.startsWith('/') ||
    trimmed.startsWith('//') ||
    /^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(trimmed)
  ) {
    return null;
  }

  // Split off #fragment
  const hashIndex = trimmed.indexOf('#');
  let beforeHash = hashIndex !== -1 ? trimmed.slice(0, hashIndex) : trimmed;
  const fragment = hashIndex !== -1 ? trimmed.slice(hashIndex + 1) : null;

  // Split off query string if present
  const queryIndex = beforeHash.indexOf('?');
  let beforeQuery = queryIndex !== -1 ? beforeHash.slice(0, queryIndex) : beforeHash;
  const queryString = queryIndex !== -1 ? beforeHash.slice(queryIndex) : '';

  // Extract trailing line numbers (:N or :N-M)
  let pathPart = beforeQuery;
  let lineFragment = null;
  const lineMatch = pathPart.match(/:(\d+)(?:-(\d+))?$/);
  if (lineMatch) {
    const [, start, end] = lineMatch;
    lineFragment = end ? `L${start}-L${end}` : `L${start}`;
    pathPart = pathPart.slice(0, lineMatch.index);
  }

  // Decode URI components in path
  let decodedPath = pathPart;
  try {
    decodedPath = decodeURI(pathPart);
  } catch {
    // Keep raw pathPart if malformed URI
  }

  const fromDir = dirname(fromFile);
  let absTarget = resolve(fromDir, decodedPath);

  // Check if target escapes repository root before any filesystem probing
  let relToRepo = relative(ctx.repoRoot, absTarget).replace(/\\/g, '/');
  if (relToRepo.startsWith('..') || isAbsolute(relToRepo)) {
    throw new Error(
      `remark-doc-links: Link '${url}' in '${fromFile}' resolves outside repository root: '${absTarget}'`
    );
  }

  if (!existsSync(absTarget)) {
    const ext = extname(absTarget).toLowerCase();
    if (ext === '.md') {
      const altMdx = `${absTarget.slice(0, -3)}.mdx`;
      if (existsSync(altMdx)) absTarget = altMdx;
    } else if (ext === '.mdx') {
      const altMd = `${absTarget.slice(0, -4)}.md`;
      if (existsSync(altMd)) absTarget = altMd;
    }
    relToRepo = relative(ctx.repoRoot, absTarget).replace(/\\/g, '/');
  }

  const relToDocs = relative(ctx.docsSrc, absTarget).replace(/\\/g, '/');
  const isInsideDocs = !relToDocs.startsWith('..') && !isAbsolute(relToDocs);
  const isArchive = relToDocs === 'archive' || relToDocs.startsWith('archive/');
  const isSuperpowers = relToRepo === 'docs/superpowers' || relToRepo.startsWith('docs/superpowers/');

  // Check existence
  const exists = existsSync(absTarget);
  if (!exists) {
    if (ctx.strict) {
      throw new Error(
        `remark-doc-links: Target not found: '${url}' in '${fromFile}' (resolved: '${absTarget}')`
      );
    }
    console.warn(`[remark-doc-links] Target not found: '${url}' in '${fromFile}'`);
    if (!isInsideDocs) {
      const cleanRepoRel = relToRepo.replace(/^\/+/, '');
      const finalFragment = lineFragment ? `#${lineFragment}` : fragment ? `#${fragment}` : '';
      if (extname(absTarget)) {
        return { href: `${ctx.repoUrl}/blob/main/${cleanRepoRel}${queryString}${finalFragment}` };
      }
      return { href: `${ctx.repoUrl}/tree/main/${cleanRepoRel}${queryString}${finalFragment}` };
    }
    return null;
  }

  if (!checkRealpathInsideRepo(absTarget, url, fromFile, ctx, 'Link')) {
    return null;
  }

  const stat = statSync(absTarget);
  const isDir = stat.isDirectory();

  // In-docs Markdown pages (excluding archive/)
  if (isInsideDocs && !isArchive && !isSuperpowers) {
    const ext = extname(absTarget).toLowerCase();
    if (ext === '.md' || ext === '.mdx') {
      const slug = docSlug(relToDocs);
      let route = slug ? `/${slug}/` : '/';
      if (ctx.managedRedirects && ctx.managedRedirects.size > 0) {
        route = resolveManagedRedirect(route, ctx.managedRedirects);
      }
      let href = route;
      if (queryString) href += queryString;
      if (fragment) href += `#${fragment}`;
      return { href };
    }
  }

  const cleanRepoRel = relToRepo.replace(/^\/+/, '');

  // Out-of-tree Markdown pages that are mounted -> /repo/<route>/
  if (!isInsideDocs && !isSuperpowers && ctx.mountsMap && ctx.mountsMap.has(cleanRepoRel)) {
    const route = ctx.mountsMap.get(cleanRepoRel);
    let href = `/repo/${route}/`;
    if (queryString) href += queryString;
    if (fragment) href += `#${fragment}`;
    return { href };
  }

  // Non-docs, directories, archive, or non-Markdown files -> GitHub
  const finalFragment = lineFragment
    ? `#${lineFragment}`
    : fragment
      ? `#${fragment}`
      : '';

  if (isDir) {
    const href = `${ctx.repoUrl}/tree/main/${cleanRepoRel}${queryString}${finalFragment}`;
    return { href };
  }

  const href = `${ctx.repoUrl}/blob/main/${cleanRepoRel}${queryString}${finalFragment}`;
  return { href };
}

/**
 * Recursive AST walker for specified node types.
 */
function visit(tree, types, fn) {
  const typeSet = Array.isArray(types) ? new Set(types) : new Set([types]);
  function walk(node) {
    if (typeSet.has(node.type)) fn(node);
    if (Array.isArray(node.children)) {
      for (const child of node.children) walk(child);
    }
  }
  walk(tree);
}

/**
 * Remark plugin to rewrite documentation links.
 */
export function remarkDocLinks(options = {}) {
  const repoUrl = options.repoUrl || 'https://github.com/vox-foundation/vox';
  const repoRoot = options.repoRoot || DEFAULT_REPO_ROOT;
  const docsSrc = options.docsSrc || DEFAULT_DOCS_SRC;

  let mountsMap = options.mountsMap;
  let routeToRepoMap = options.routeToRepoMap;
  if (!mountsMap || !routeToRepoMap) {
    const contract = options.contract || loadMountContract();
    const mounts = discoverMounts({ repoRoot, docsSrc, contract });
    if (!mountsMap) {
      mountsMap = new Map();
      for (const m of mounts) {
        mountsMap.set(m.repoPath, m.route);
      }
    }
    if (!routeToRepoMap) {
      routeToRepoMap = new Map();
      for (const m of mounts) {
        routeToRepoMap.set(m.route, m.repoPath);
      }
    }
  }

  const managedRedirects = options.managedRedirects ?? loadManagedRedirects(repoRoot);

  return function transformer(tree, file) {
    let filePath = file.path;
    if (!filePath && file.history && file.history.length > 0) {
      filePath = file.history[0];
    }
    if (!filePath) return;
    if (filePath.startsWith('file://')) {
      filePath = fileURLToPath(filePath);
    }

    let realFilePath = filePath;
    try {
      realFilePath = realpathSync(filePath);
    } catch {
      // Fallback
    }

    let realRepoRoot = repoRoot;
    try {
      realRepoRoot = realpathSync(repoRoot);
    } catch {
      // Fallback
    }

    let effectiveFile = realFilePath;
    const frontmatter = file?.data?.astro?.frontmatter;
    if (frontmatter && typeof frontmatter.mounted_from === 'string' && frontmatter.mounted_from.trim()) {
      const candidate = resolve(repoRoot, frontmatter.mounted_from.trim());
      const rel = relative(repoRoot, candidate).replace(/\\/g, '/');
      const withinRepo = rel !== '' && !rel.startsWith('..') && !isAbsolute(rel);
      const allowedByMounts = !mountsMap || mountsMap.size === 0 || mountsMap.has(rel);
      if (withinRepo && allowedByMounts) {
        let symlinkSafe = true;
        if (existsSync(candidate)) {
          try {
            const realCandidate = realpathSync(candidate);
            const realRel = relative(realRepoRoot, realCandidate).replace(/\\/g, '/');
            if (realRel.startsWith('..') || isAbsolute(realRel)) {
              symlinkSafe = false;
            }
          } catch {
            symlinkSafe = false;
          }
        }
        if (symlinkSafe) {
          effectiveFile = candidate;
        }
      }
    } else {
      const normalizedPath = filePath.replace(/\\/g, '/');
      const relMatch = normalizedPath.match(/\/repo\/([^/]+)\.(md|mdx)$/);
      if (relMatch && routeToRepoMap && routeToRepoMap.has(relMatch[1])) {
        const repoPath = routeToRepoMap.get(relMatch[1]);
        effectiveFile = resolve(repoRoot, repoPath);
      }
    }

    const relToDocs = relative(docsSrc, effectiveFile).replace(/\\/g, '/');
    const isInsideDocs = !relToDocs.startsWith('..') && !isAbsolute(relToDocs);
    const isArchive = relToDocs === 'archive' || relToDocs.startsWith('archive/');

    const strict = options.strict ?? (isInsideDocs && !isArchive);
    const ctx = { repoRoot, docsSrc, repoUrl, strict, mountsMap, managedRedirects };
    const isOutsideDocs = !isInsideDocs;

    visit(tree, ['link', 'definition', 'html', 'image'], (node) => {
      if (node.type === 'link' || node.type === 'definition') {
        if (typeof node.url !== 'string') return;
        const res = resolveDocLink(node.url, effectiveFile, ctx);
        if (res && res.href) {
          node.url = res.href;
        }
      } else if (node.type === 'image') {
        if (isOutsideDocs && typeof node.url === 'string') {
          node.url = rewriteImageUrl(node.url, effectiveFile, ctx);
        }
      } else if (node.type === 'html' && typeof node.value === 'string') {
        node.value = node.value.replace(
          /(<a\s+[^>]*?href=["'])([^"']+)(["'][^>]*>)/gi,
          (match, prefix, url, suffix) => {
            const res = resolveDocLink(url, effectiveFile, ctx);
            if (res && res.href) {
              return `${prefix}${res.href}${suffix}`;
            }
            return match;
          }
        );
        if (isOutsideDocs) {
          node.value = node.value.replace(
            /(<img\s+[^>]*?src=["'])([^"']+)(["'][^>]*>)/gi,
            (match, prefix, url, suffix) => {
              const rewritten = rewriteImageUrl(url, effectiveFile, ctx);
              return `${prefix}${rewritten}${suffix}`;
            }
          );
        }
      }
    });
  };
}
