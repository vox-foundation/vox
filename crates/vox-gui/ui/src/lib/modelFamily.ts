/**
 * Version-free model family keys: a line-by-line mirror of the Rust
 * `vox_orchestrator::models::family::family_key` (model-routing plan, Task 2).
 * The GUI shows a family instead of a version whenever a model id was not
 * read from the live OpenRouter catalog.
 */

/** Release-stage words that do not start a new family. */
const QUALIFIERS = new Set(['preview', 'beta', 'exp', 'experimental', 'latest']);

const ALLOWED_CONTINUITY_EXTRAS = new Set(['pro', 'flash', 'sonnet', 'opus', 'thinking']);

interface ContinuityRule {
  vendor: string;
  matchTokens: readonly string[];
  targetFamilyName: string;
}

const CONTINUITY_RULES: readonly ContinuityRule[] = [
  { vendor: 'google', matchTokens: ['gemini', 'carbon'], targetFamilyName: 'gemini-pro' },
  { vendor: 'google', matchTokens: ['gemini', 'argon'], targetFamilyName: 'gemini-pro' },
  { vendor: 'google', matchTokens: ['gemini', 'neon'], targetFamilyName: 'gemini-flash' },
  { vendor: 'openai', matchTokens: ['gpt', 'astra'], targetFamilyName: 'gpt-astra' },
  { vendor: 'openai', matchTokens: ['gpt', 'pro'], targetFamilyName: 'gpt-astra' },
  { vendor: 'openai', matchTokens: ['gpt', 'sol'], targetFamilyName: 'gpt-sol' },
  { vendor: 'anthropic', matchTokens: ['claude', 'fable'], targetFamilyName: 'claude-fable' },
];

function normalizeVendorOrg(rawOrg: string, name: string): string {
  if (rawOrg === 'google-direct' || (rawOrg === 'models' && name.startsWith('gemini'))) return 'google';
  if (rawOrg === 'anthropic-direct') return 'anthropic';
  if (rawOrg === 'openai-direct') return 'openai';
  if (rawOrg === '') {
    if (name.startsWith('gemini-')) return 'google';
    if (name.startsWith('claude-')) return 'anthropic';
    if (name.startsWith('gpt-')) return 'openai';
  }
  return rawOrg;
}

function resolveContinuityName(org: string, words: readonly string[]): string | null {
  if (!org || words.length === 0) return null;
  for (const rule of CONTINUITY_RULES) {
    if (rule.vendor !== org) continue;
    if (!rule.matchTokens.every((req) => words.includes(req))) continue;
    if (words.every((w) => rule.matchTokens.includes(w) || ALLOWED_CONTINUITY_EXTRAS.has(w))) {
      return rule.targetFamilyName;
    }
  }
  return null;
}

/** `8b`, `70b`, `a22b`: a parameter size is a different cost point, so it stays in the key. */
function isSizeToken(tok: string): boolean {
  if (!tok.endsWith('b')) return false;
  const body = tok.slice(0, -1).replace(/^a+/, '');
  return /^[0-9.]+$/.test(body) && /[0-9]/.test(body);
}

/** `org/name-words[:free]`, lowercased, with version numbers, `v4` markers, stage words, and codename continuities normalized. */
export function familyKey(slug: string): string {
  const lower = slug.trim().toLowerCase().replace(/^~/, '');
  const colon = lower.indexOf(':');
  const base = colon >= 0 ? lower.slice(0, colon) : lower;
  const variant = colon >= 0 ? lower.slice(colon + 1) : '';
  const slash = base.indexOf('/');
  const rawOrg = slash >= 0 ? base.slice(0, slash) : '';
  const name = slash >= 0 ? base.slice(slash + 1) : base;
  const org = normalizeVendorOrg(rawOrg, name);
  const words: string[] = [];
  for (const tok of name.split('-')) {
    if (tok === '' || QUALIFIERS.has(tok)) continue;
    if (!/[0-9]/.test(tok) || isSizeToken(tok)) {
      words.push(tok);
      continue;
    }
    if (/^[0-9.]+$/.test(tok) || /^v[0-9.]+$/.test(tok)) continue;
    const letters = tok.replace(/[^a-z]/g, '');
    if (letters) words.push(letters);
  }
  const familyName = resolveContinuityName(org, words) ?? words.join('-');
  let key = org ? `${org}/${familyName}` : familyName;
  if (variant === 'free') key += ':free';
  return key;
}

/**
 * A versioned cloud model id (Claude, GPT, Gemini, o-series, DeepSeek, Llama, Qwen, Kimi, GLM, Grok release
 * numbers). The GUI never hardcodes one; `src/__tests__/noVersionedModelIds.test.ts` enforces it.
 */
export const VERSIONED_CLOUD_MODEL_ID =
  /(opus|sonnet|haiku|fable)-\d|gpt-\d|gemini-\d|\bo\d-mini|deepseek-v\d|llama-?\d|qwen\d|kimi-k\d|glm-\d|grok-\d/i;
