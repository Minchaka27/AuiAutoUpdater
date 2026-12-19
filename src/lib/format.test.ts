import { describe, expect, it } from 'vitest';
import { cx, errorMessage, formatBytes, formatDateTime, truncateMiddle } from './format';
import { flavorPathKey, withFlavorPath, type Settings } from '../types';

describe('formatBytes', () => {
  it('handles edge cases', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(-1)).toBe('—');
    expect(formatBytes(Number.NaN)).toBe('—');
  });

  it('converts to English units by default', () => {
    expect(formatBytes(1024)).toBe('1 KB');
    expect(formatBytes(2048)).toBe('2 KB');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(5 * 1024 * 1024)).toBe('5 MB');
    expect(formatBytes(2.5 * 1024 * 1024 * 1024)).toBe('2.5 GB');
    expect(formatBytes(3 * 1024 * 1024 * 1024 * 1024)).toBe('3 TB');
  });

  it('converts to French units when the locale is fr', () => {
    expect(formatBytes(0, 'fr')).toBe('0 o');
    expect(formatBytes(1024, 'fr')).toBe('1 Ko');
    expect(formatBytes(1536, 'fr')).toBe('1.5 Ko');
    expect(formatBytes(5 * 1024 * 1024, 'fr')).toBe('5 Mo');
    expect(formatBytes(2.5 * 1024 * 1024 * 1024, 'fr')).toBe('2.5 Go');
    expect(formatBytes(3 * 1024 * 1024 * 1024 * 1024, 'fr')).toBe('3 To');
  });
});

describe('truncateMiddle', () => {
  it('leaves short strings intact', () => {
    expect(truncateMiddle('abcdef', 10)).toBe('abcdef');
  });

  it('keeps the beginning and the end', () => {
    expect(truncateMiddle('abcdefghijklmnop', 7)).toBe('abc…nop');
    expect(truncateMiddle('C:\\Games\\World of Warcraft\\_retail_', 20).length).toBeLessThanOrEqual(
      20,
    );
  });
});

describe('cx', () => {
  it('ignores falsy values', () => {
    expect(cx('a', false, 'b', null, undefined, '')).toBe('a b');
    expect(cx()).toBe('');
  });
});

describe('errorMessage', () => {
  it('extracts messages from Tauri errors', () => {
    expect(errorMessage(new Error('boom'))).toBe('boom');
    expect(errorMessage('raw string')).toBe('raw string');
    expect(errorMessage({ message: 'backend error' })).toBe('backend error');
    expect(errorMessage({ code: 42 })).toBe('{"code":42}');
  });
});

describe('formatDateTime', () => {
  it('returns the original string if the date is invalid', () => {
    expect(formatDateTime('not a date')).toBe('not a date');
    expect(formatDateTime('not a date', 'fr')).toBe('not a date');
  });

  it('formats a valid ISO date', () => {
    expect(formatDateTime('2024-06-15T12:00:00Z')).toContain('2024');
    expect(formatDateTime('2024-06-15T12:00:00Z', 'fr')).toContain('2024');
  });
});

describe('Flavor contract helpers', () => {
  const base: Settings = {
    retailPath: 'C:\\retail',
    foreverPath: null,
    backupRoot: 'C:\\backups',
    downloadsPath: null,
    manifestUrl: null,
    checkIntervalMinutes: 60,
    notificationsEnabled: true,
    launchOnStartup: false,
    retainBackups: 5,
  };

  it('maps the correct path key', () => {
    expect(flavorPathKey('retail')).toBe('retailPath');
    expect(flavorPathKey('forever')).toBe('foreverPath');
  });

  it('updates the path without touching the other flavor', () => {
    const next = withFlavorPath(base, 'forever', 'C:\\forever');
    expect(next.foreverPath).toBe('C:\\forever');
    expect(next.retailPath).toBe('C:\\retail');
    expect(base.foreverPath).toBeNull();
  });
});
