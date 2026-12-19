import { describe, expect, it } from 'vitest';
import type { Flavor, ReleaseInfo } from '../types';
import { findAvailableUpdates, isNewerVersion, isUpdateAvailable } from './versions';

describe('isNewerVersion', () => {
  it('compares numeric versions part by part', () => {
    expect(isNewerVersion('v31.2', 'v31.1')).toBe(true);
    expect(isNewerVersion('1.0.1', '1.0')).toBe(true);
    expect(isNewerVersion('1.0.0', '1.0')).toBe(false);
    expect(isNewerVersion('1.0', '1.0.1')).toBe(false);
    expect(isNewerVersion('2.0', '')).toBe(true);
    expect(isNewerVersion('', '1.0')).toBe(false);
  });

  it('falls back to lexicographic comparison for non-numeric versions', () => {
    expect(isNewerVersion('1.0b', '1.0a')).toBe(true);
    expect(isNewerVersion('1.0a', '1.0b')).toBe(false);
  });
});

describe('isUpdateAvailable', () => {
  it('reports no update without an installed version', () => {
    expect(isUpdateAvailable(null, '31.1')).toBe(false);
    expect(isUpdateAvailable(undefined, '31.1')).toBe(false);
    expect(isUpdateAvailable('', '31.1')).toBe(false);
    expect(isUpdateAvailable('   ', '31.1')).toBe(false);
  });

  it('compares the candidate against the installed version', () => {
    expect(isUpdateAvailable('31', '31.1')).toBe(true);
    expect(isUpdateAvailable('31.1', '31.1')).toBe(false);
    expect(isUpdateAvailable('31.1', '31')).toBe(false);
  });
});

describe('findAvailableUpdates', () => {
  const release = (flavor: Flavor, version: string): ReleaseInfo => ({
    flavor,
    version,
    notes: '',
    releasedAt: null,
    url: null,
    sha256: null,
  });

  it('keeps only releases newer than the installed version, newest per flavor', () => {
    const releases = [
      release('retail', '31.0'),
      release('retail', '31.2'),
      release('retail', '31.1'),
      release('forever', '31.2'),
    ];
    const updates = findAvailableUpdates(releases, (flavor) =>
      flavor === 'retail' ? '31.1' : '31.2',
    );
    expect(updates.size).toBe(1);
    expect(updates.get('retail')?.version).toBe('31.2');
    expect(updates.has('forever')).toBe(false);
  });

  it('reports nothing when no flavor has an installed version', () => {
    const updates = findAvailableUpdates([release('retail', '31.2')], () => null);
    expect(updates.size).toBe(0);
  });

  it('reports nothing when the release list is empty', () => {
    const updates = findAvailableUpdates([], () => '31.0');
    expect(updates.size).toBe(0);
  });
});
