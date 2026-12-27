import { createContext, useContext, useSyncExternalStore, type ReactNode } from 'react';
import { setLocale } from '../../paraglide/runtime';

export const AXIS_LOCALE_STORAGE_KEY = 'vox.locale';

export type AxisLocale = 'en' | 'zh-Hans' | 'ja' | 'ko' | 'es' | 'pt-BR' | 'de' | 'fr';

export interface AxisLocaleEntry {
  readonly code: AxisLocale;
  readonly nativeLabel: string;
}

export const AXIS_LOCALES: readonly AxisLocaleEntry[] = [
  { code: 'en', nativeLabel: 'English' },
  { code: 'zh-Hans', nativeLabel: '简体中文' },
  { code: 'ja', nativeLabel: '日本語' },
  { code: 'ko', nativeLabel: '한국어' },
  { code: 'es', nativeLabel: 'Español' },
  { code: 'pt-BR', nativeLabel: 'Português (Brasil)' },
  { code: 'de', nativeLabel: 'Deutsch' },
  { code: 'fr', nativeLabel: 'Français' },
] as const;

const ALIAS_MAP: Readonly<Record<string, AxisLocale>> = {
  en: 'en',
  'en-us': 'en',
  'en-gb': 'en',
  'zh-hans': 'zh-Hans',
  'zh-cn': 'zh-Hans',
  'zh-sg': 'zh-Hans',
  zh: 'zh-Hans',
  ja: 'ja',
  'ja-jp': 'ja',
  ko: 'ko',
  'ko-kr': 'ko',
  es: 'es',
  'es-419': 'es',
  'es-es': 'es',
  'es-mx': 'es',
  'pt-br': 'pt-BR',
  pt: 'pt-BR',
  de: 'de',
  'de-de': 'de',
  fr: 'fr',
  'fr-fr': 'fr',
  'fr-ca': 'fr',
};

export function normalizeAxisLocale(raw: string | null | undefined): AxisLocale {
  if (!raw) return 'en';
  const cleaned = raw.trim().split(/[.#@]/)[0].replace(/_/g, '-').toLowerCase();
  if (!cleaned) return 'en';
  const direct = ALIAS_MAP[cleaned];
  if (direct) return direct;
  const base = cleaned.split('-')[0];
  return ALIAS_MAP[base] ?? 'en';
}

function readStoredLocale(): string | null {
  try {
    return typeof window !== 'undefined' ? window.localStorage.getItem(AXIS_LOCALE_STORAGE_KEY) : null;
  } catch {
    return null;
  }
}

function persistStoredLocale(locale: AxisLocale): void {
  try {
    if (typeof window !== 'undefined') {
      window.localStorage.setItem(AXIS_LOCALE_STORAGE_KEY, locale);
    }
  } catch {
    // Ignore storage denial (private browsing / restricted WKWebView)
  }
}

export function applyDocumentLang(locale: AxisLocale): void {
  if (typeof document !== 'undefined' && document.documentElement) {
    document.documentElement.lang = locale;
    document.documentElement.dir = 'ltr';
  }
}

let activeLocale: AxisLocale = 'en';
const listeners = new Set<() => void>();

function notifyListeners(): void {
  for (const listener of listeners) {
    listener();
  }
}

export function subscribeLocale(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function getActiveAxisLocale(): AxisLocale {
  return activeLocale;
}

export function initLocaleOnBoot(): AxisLocale {
  const stored = readStoredLocale();
  const navLang = typeof navigator !== 'undefined' ? navigator.language : null;
  const resolved = normalizeAxisLocale(stored ?? navLang);
  activeLocale = resolved;
  try {
    setLocale(resolved, { reload: false });
  } catch {
    // Allow isolated tests to run cleanly if runtime is mocked or uninitialized
  }
  applyDocumentLang(resolved);
  return resolved;
}

export function changeLocale(locale: AxisLocale): void {
  const normalized = normalizeAxisLocale(locale);
  activeLocale = normalized;
  persistStoredLocale(normalized);
  try {
    setLocale(normalized, { reload: false });
  } catch {
    // Ignore in test environments without browser storage
  }
  applyDocumentLang(normalized);
  notifyListeners();
}

export function useAxisLocale(): AxisLocale {
  return useSyncExternalStore(subscribeLocale, getActiveAxisLocale, () => 'en');
}

const LocaleContext = createContext<AxisLocale>('en');

export function LocaleProvider({ children }: { children: ReactNode }) {
  const locale = useAxisLocale();
  return <LocaleContext.Provider value={locale}>{children}</LocaleContext.Provider>;
}

export function useLocaleContext(): AxisLocale {
  return useContext(LocaleContext);
}
