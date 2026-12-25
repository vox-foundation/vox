import * as m from '../../paraglide/messages';
import { getLocale } from '../../paraglide/runtime';

const VUV_MESSAGE_TABLE = m as unknown as Readonly<Record<string, () => string>>;

/**
 * Resolve a localized VUV deck string key from Paraglide messages.
 * Preserves the exact English literal fallback when active locale is `en`.
 */
export function vuvText(key: string, fallback: string): string {
  try {
    if (getLocale() === 'en') return fallback;
    const fn = VUV_MESSAGE_TABLE[key];
    if (typeof fn === 'function') {
      const value = fn();
      if (value) return value;
    }
  } catch {
    return fallback;
  }
  return fallback;
}
