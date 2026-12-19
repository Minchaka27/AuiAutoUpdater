import {
  createContext,
  createElement,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import { en } from './en';
import { fr } from './fr';

/** Supported locales. English is the default for every non-French language. */
export type Locale = 'en' | 'fr';

/** Translation function: looks up a key and interpolates {name} placeholders. */
export type TranslateFn = (key: string, params?: Record<string, string | number>) => string;

const DICTIONARIES: Record<Locale, Record<string, string>> = { en, fr };

/**
 * Detects the UI locale from the OS/WebView language.
 * Returns 'fr' when the primary language starts with 'fr' (case-insensitive),
 * 'en' otherwise (English is the default).
 */
export function detectLocale(): Locale {
  if (typeof navigator === 'undefined') return 'en';
  const list =
    navigator.languages && navigator.languages.length > 0
      ? navigator.languages
      : [navigator.language];
  const primary = list[0] ?? '';
  return primary.toLowerCase().startsWith('fr') ? 'fr' : 'en';
}

const LOCALE_STORAGE_KEY = 'aui-updater-locale';

/** Reads the persisted locale override ('en' | 'fr'), or null for automatic detection. */
export function getLocaleOverride(): Locale | null {
  try {
    if (typeof localStorage === 'undefined') return null;
    const stored = localStorage.getItem(LOCALE_STORAGE_KEY);
    return stored === 'en' || stored === 'fr' ? stored : null;
  } catch {
    return null;
  }
}

/** Persists the locale override; pass null to return to automatic detection. */
export function setLocaleOverride(locale: Locale | null): void {
  try {
    if (typeof localStorage === 'undefined') return;
    if (locale === null) localStorage.removeItem(LOCALE_STORAGE_KEY);
    else localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    // Storage unavailable: the override applies for the session only.
  }
}

/** Active locale: persisted override when set, OS/WebView language otherwise. */
export function resolveLocale(): Locale {
  return getLocaleOverride() ?? detectLocale();
}

/**
 * Applies a locale preference: persists the override ('en' | 'fr') or clears it
 * ('auto'), and returns the effective locale.
 */
export function applyLocalePreference(next: Locale | 'auto'): Locale {
  if (next === 'auto') {
    setLocaleOverride(null);
    return detectLocale();
  }
  setLocaleOverride(next);
  return next;
}

function interpolate(template: string, params?: Record<string, string | number>): string {
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (match, name: string) => {
    const value = params[name];
    return value === undefined ? match : String(value);
  });
}

/**
 * Pure lookup with fallback chain: requested locale → 'en' → the key itself.
 */
export function translate(
  locale: Locale,
  key: string,
  params?: Record<string, string | number>,
): string {
  const dictionary = DICTIONARIES[locale] ?? DICTIONARIES.en;
  const template = dictionary[key] ?? DICTIONARIES.en[key] ?? key;
  return interpolate(template, params);
}

/**
 * Module-level active locale, initialized from detectLocale() and kept in sync
 * by I18nProvider. It lets non-React modules (e.g. the lib/tauri.ts web preview
 * messages, or components rendered outside the provider) translate too.
 */
let activeLocale: Locale = resolveLocale();

/** Returns the currently active locale. */
export function getActiveLocale(): Locale {
  return activeLocale;
}

/** Translates using the active locale (module-level, usable outside React). */
export const t: TranslateFn = (key, params) => translate(activeLocale, key, params);

interface I18nContextValue {
  locale: Locale;
  /** Forces a locale ('en' | 'fr') or returns to automatic detection ('auto'). */
  setLocale: (locale: Locale | 'auto') => void;
  t: TranslateFn;
}

const I18nContext = createContext<I18nContextValue | null>(null);

/**
 * Provides the detected locale and a bound translation function to the tree.
 * Also sets document.documentElement.lang to the active locale.
 */
export function I18nProvider({ children }: { children: ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>(() => resolveLocale());

  useEffect(() => {
    activeLocale = locale;
    document.documentElement.lang = locale;
  }, [locale]);

  const setLocale = useCallback((next: Locale | 'auto') => {
    setLocaleState(applyLocalePreference(next));
  }, []);

  const value = useMemo<I18nContextValue>(
    () => ({ locale, setLocale, t: (key, params) => translate(locale, key, params) }),
    [locale, setLocale],
  );

  return createElement(I18nContext.Provider, { value }, children);
}

/** Returns the active locale and its bound translation function. */
export function useI18n(): I18nContextValue {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error('useI18n must be used within <I18nProvider>.');
  return ctx;
}
