import type { Flavor, ReleaseInfo } from '../types';

/**
 * Version comparison helpers mirroring the Rust backend
 * (src-tauri/src/updates.rs) so the dashboard can tell which published
 * releases are actual updates for the installed packs.
 * Covered by unit tests (src/lib/versions.test.ts).
 */

/** Splits a version into numeric parts; returns null when any part is not numeric. */
function numericVersion(value: string): number[] | null {
  const trimmed = value.trim().replace(/^[vV]+/, '');
  if (trimmed === '') return null;
  const parts: number[] = [];
  for (const part of trimmed.split('.')) {
    if (part === '' || !/^[0-9]+$/.test(part)) return null;
    const parsed = Number(part);
    if (!Number.isSafeInteger(parsed)) return null;
    parts.push(parsed);
  }
  return parts;
}

/**
 * True when `candidate` is a newer version than `current`.
 * Numeric versions are compared part by part (missing parts count as 0);
 * anything else falls back to a lexicographic comparison without leading "v".
 */
export function isNewerVersion(candidate: string, current: string): boolean {
  const candidateTrimmed = candidate.trim();
  const currentTrimmed = current.trim();
  if (candidateTrimmed === '') return false;
  if (currentTrimmed === '') return true;

  const candidateParts = numericVersion(candidateTrimmed);
  const currentParts = numericVersion(currentTrimmed);
  if (candidateParts && currentParts) {
    const length = Math.max(candidateParts.length, currentParts.length);
    for (let index = 0; index < length; index += 1) {
      const candidatePart = candidateParts[index] ?? 0;
      const currentPart = currentParts[index] ?? 0;
      if (candidatePart !== currentPart) return candidatePart > currentPart;
    }
    return false;
  }

  const candidateKey = candidateTrimmed.replace(/^[vV]+/, '');
  const currentKey = currentTrimmed.replace(/^[vV]+/, '');
  return candidateKey > currentKey;
}

/**
 * True when `candidate` is a newer release than the installed version.
 * A flavor with nothing installed (no version read from its game folder)
 * has nothing to update, so no update is ever reported for it.
 */
export function isUpdateAvailable(
  installed: string | null | undefined,
  candidate: string,
): boolean {
  const current = (installed ?? '').trim();
  if (current === '') return false;
  return isNewerVersion(candidate, current);
}

/**
 * Newest release per flavor that is strictly newer than the installed version.
 * `installedVersion` reads the current version of a flavor (null when unknown).
 */
export function findAvailableUpdates(
  releases: ReleaseInfo[],
  installedVersion: (flavor: Flavor) => string | null | undefined,
): Map<Flavor, ReleaseInfo> {
  const newest = new Map<Flavor, ReleaseInfo>();
  for (const release of releases) {
    if (!isUpdateAvailable(installedVersion(release.flavor), release.version)) continue;
    const current = newest.get(release.flavor);
    if (!current || isNewerVersion(release.version, current.version)) {
      newest.set(release.flavor, release);
    }
  }
  return newest;
}
