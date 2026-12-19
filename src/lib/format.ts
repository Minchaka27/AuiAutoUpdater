import type { Locale } from '../i18n';

/**
 * Pure formatting and string manipulation helpers.
 * Covered by unit tests (src/lib/format.test.ts).
 */

const BYTE_UNITS: Record<Locale, string[]> = {
  en: ['B', 'KB', 'MB', 'GB', 'TB'],
  fr: ['o', 'Ko', 'Mo', 'Go', 'To'],
};

/** Formats a byte size with locale-appropriate units (B, KB, MB… or o, Ko, Mo…). */
export function formatBytes(bytes: number, locale: Locale = 'en'): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—';
  const units = BYTE_UNITS[locale];
  if (bytes < 1024) return `${Math.round(bytes)} ${units[0]}`;
  let value = bytes;
  let unit = units[1];
  for (const candidate of units.slice(1)) {
    if (value < 1024) break;
    value /= 1024;
    unit = candidate;
  }
  const rounded = value >= 100 ? Math.round(value) : Math.round(value * 10) / 10;
  return `${rounded} ${unit}`;
}

/** Formats an ISO date as a local date/time; returns the original string if invalid. */
export function formatDateTime(iso: string, locale: Locale = 'en'): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(locale === 'fr' ? 'fr-FR' : 'en-US', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

/** Truncates a long string keeping the beginning and the end (paths, hashes…). */
export function truncateMiddle(value: string, max = 24): string {
  if (value.length <= max) return value;
  if (max < 3) return value.slice(0, max);
  const side = Math.max(1, Math.floor((max - 1) / 2));
  return `${value.slice(0, side)}…${value.slice(value.length - side)}`;
}

/** Concatenates CSS classes, ignoring falsy values. */
export function cx(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(' ');
}

/** Extracts a readable message from a Tauri error (Error, string or serde object). */
export function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === 'string') return err;
  if (err && typeof err === 'object' && 'message' in err) {
    const message = (err as { message?: unknown }).message;
    if (typeof message === 'string') return message;
  }
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}
