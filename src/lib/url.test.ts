import { describe, expect, it } from 'vitest';
import { isLocalHttpUrl } from './url';

describe('isLocalHttpUrl', () => {
  it('accepts localhost, IPv4 loopback and IPv6 loopback', () => {
    expect(isLocalHttpUrl(new URL('http://localhost:1234/manifest.json'))).toBe(true);
    expect(isLocalHttpUrl(new URL('http://127.0.0.1:1234/manifest.json'))).toBe(true);
    expect(isLocalHttpUrl(new URL('http://127.0.0.2:1234/manifest.json'))).toBe(true);
    expect(isLocalHttpUrl(new URL('http://[::1]:1234/manifest.json'))).toBe(true);
  });

  it('rejects HTTPS, remote hosts and names that look like an IP', () => {
    expect(isLocalHttpUrl(new URL('https://127.0.0.1/manifest.json'))).toBe(false);
    expect(isLocalHttpUrl(new URL('http://example.org/manifest.json'))).toBe(false);
    expect(isLocalHttpUrl(new URL('http://127.example.org/manifest.json'))).toBe(false);
  });
});
