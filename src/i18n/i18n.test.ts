import { afterEach, describe, expect, it, vi } from 'vitest';
import { en } from './en';
import { fr } from './fr';
import {
  applyLocalePreference,
  detectLocale,
  getLocaleOverride,
  resolveLocale,
  setLocaleOverride,
  translate,
} from './index';

describe('dictionaries', () => {
  it('en and fr expose exactly the same keys', () => {
    expect(Object.keys(fr).sort()).toEqual(Object.keys(en).sort());
  });

  it('has no empty message', () => {
    for (const [key, value] of Object.entries(en)) {
      expect(value, `en.${key}`).not.toBe('');
    }
    for (const [key, value] of Object.entries(fr)) {
      expect(value, `fr.${key}`).not.toBe('');
    }
  });
});

describe('translate', () => {
  it('resolves keys in the requested locale', () => {
    expect(translate('en', 'common.confirm')).toBe('Confirm');
    expect(translate('fr', 'common.confirm')).toBe(fr['common.confirm']);
    expect(translate('fr', 'common.confirm')).not.toBe(translate('en', 'common.confirm'));
  });

  it('falls back to English, then to the key itself', () => {
    expect(translate('en', 'missing.key')).toBe('missing.key');
    expect(translate('fr', 'missing.key')).toBe('missing.key');
  });

  it('interpolates {name} placeholders', () => {
    expect(translate('en', 'app.dismissDownloadError', { error: 'boom' })).toBe(
      'Could not dismiss this download: boom',
    );
    const frTitle = translate('fr', 'game.confirmTitle', { flavor: 'Retail' });
    expect(frTitle).toContain('Retail');
    expect(frTitle).not.toContain('{flavor}');
  });

  it('leaves unknown placeholders untouched', () => {
    expect(translate('en', 'dashboard.watchedFolder', {})).toBe('Watched folder: {path}');
  });
});

describe('detectLocale', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('returns fr when the primary language is French', () => {
    vi.stubGlobal('navigator', { language: 'fr-FR', languages: ['fr-FR', 'en-US'] });
    expect(detectLocale()).toBe('fr');
  });

  it('returns fr for any French variant, case-insensitive', () => {
    vi.stubGlobal('navigator', { language: 'FR-ca', languages: ['FR-ca'] });
    expect(detectLocale()).toBe('fr');
  });

  it('falls back to navigator.language when languages is empty', () => {
    vi.stubGlobal('navigator', { language: 'fr-BE', languages: [] });
    expect(detectLocale()).toBe('fr');
  });

  it('returns en for any other language (English is the default)', () => {
    vi.stubGlobal('navigator', { language: 'en-US', languages: ['en-US'] });
    expect(detectLocale()).toBe('en');
    vi.stubGlobal('navigator', { language: 'de-DE', languages: ['de-DE'] });
    expect(detectLocale()).toBe('en');
    vi.stubGlobal('navigator', { language: 'es-ES', languages: ['es-ES'] });
    expect(detectLocale()).toBe('en');
  });

  it('returns en when navigator is unavailable', () => {
    vi.stubGlobal('navigator', undefined);
    expect(detectLocale()).toBe('en');
  });
});

describe('locale override', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  function stubStorage() {
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
      removeItem: (key: string) => void store.delete(key),
    });
    return store;
  }

  it('returns null when storage is unavailable', () => {
    expect(getLocaleOverride()).toBeNull();
  });

  it('persists an override and resolves it ahead of detection', () => {
    stubStorage();
    vi.stubGlobal('navigator', { language: 'fr-FR', languages: ['fr-FR'] });
    expect(resolveLocale()).toBe('fr');

    setLocaleOverride('en');
    expect(getLocaleOverride()).toBe('en');
    expect(resolveLocale()).toBe('en');

    setLocaleOverride(null);
    expect(getLocaleOverride()).toBeNull();
    expect(resolveLocale()).toBe('fr');
  });

  it('ignores invalid stored values', () => {
    const store = stubStorage();
    store.set('aui-updater-locale', 'de');
    expect(getLocaleOverride()).toBeNull();
  });

  it('survives a throwing storage (catch path)', () => {
    vi.stubGlobal('localStorage', {
      getItem: () => {
        throw new Error('denied');
      },
      setItem: () => {
        throw new Error('denied');
      },
      removeItem: () => {
        throw new Error('denied');
      },
    });
    expect(getLocaleOverride()).toBeNull();
    expect(() => setLocaleOverride('en')).not.toThrow();
    expect(() => setLocaleOverride(null)).not.toThrow();
  });

  it('applies a forced locale and persists it', () => {
    stubStorage();
    vi.stubGlobal('navigator', { language: 'fr-FR', languages: ['fr-FR'] });
    expect(applyLocalePreference('en')).toBe('en');
    expect(getLocaleOverride()).toBe('en');
  });

  it("applies 'auto' by clearing the override and re-detecting", () => {
    stubStorage();
    vi.stubGlobal('navigator', { language: 'fr-FR', languages: ['fr-FR'] });
    setLocaleOverride('en');
    expect(applyLocalePreference('auto')).toBe('fr');
    expect(getLocaleOverride()).toBeNull();
  });
});
