import { beforeEach, describe, expect, it } from 'vitest';
import {
  AXIS_LOCALE_STORAGE_KEY,
  applyDocumentLang,
  changeLocale,
  getActiveAxisLocale,
  initLocaleOnBoot,
  normalizeAxisLocale,
} from './localeController';

describe('localeController', () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.lang = 'en';
  });

  it('normalizes aliases, region subtags, and underscores', () => {
    expect(normalizeAxisLocale('zh-CN')).toBe('zh-Hans');
    expect(normalizeAxisLocale('zh_SG.UTF-8')).toBe('zh-Hans');
    expect(normalizeAxisLocale('zh')).toBe('zh-Hans');
    expect(normalizeAxisLocale('ja_JP')).toBe('ja');
    expect(normalizeAxisLocale('ko-KR')).toBe('ko');
    expect(normalizeAxisLocale('es-419')).toBe('es');
    expect(normalizeAxisLocale('pt')).toBe('pt-BR');
    expect(normalizeAxisLocale('de-DE')).toBe('de');
    expect(normalizeAxisLocale('fr-FR')).toBe('fr');
    expect(normalizeAxisLocale('xx-ZZ')).toBe('en');
    expect(normalizeAxisLocale(null)).toBe('en');
  });

  it('updates document.documentElement.lang and persists locale', () => {
    changeLocale('ja');
    expect(getActiveAxisLocale()).toBe('ja');
    expect(document.documentElement.lang).toBe('ja');
    expect(document.documentElement.dir).toBe('ltr');
    expect(window.localStorage.getItem(AXIS_LOCALE_STORAGE_KEY)).toBe('ja');
  });

  it('boots from persisted storage and applies document lang', () => {
    window.localStorage.setItem(AXIS_LOCALE_STORAGE_KEY, 'de');
    expect(initLocaleOnBoot()).toBe('de');
    expect(document.documentElement.lang).toBe('de');
  });

  it('applies lang safely', () => {
    applyDocumentLang('zh-Hans');
    expect(document.documentElement.lang).toBe('zh-Hans');
  });
});
