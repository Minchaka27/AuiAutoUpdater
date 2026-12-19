#!/usr/bin/env node
/**
 * Checks that the application version is identical in the three places that
 * declare it (package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json),
 * so a release can never ship with diverging versions.
 *
 * Usage:
 *   node scripts/check-versions.mjs            # compare the three files
 *   node scripts/check-versions.mjs v1.2.3     # also check a git tag matches
 *
 * Exits with code 1 on any mismatch.
 */
import { readFileSync } from 'node:fs';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

const pkg = JSON.parse(read('package.json'));
const cargoToml = read('src-tauri/Cargo.toml');
const tauriConf = JSON.parse(read('src-tauri/tauri.conf.json'));

const cargoVersion = cargoToml.match(/^version\s*=\s*"([^"]+)"/m)?.[1];

const versions = {
  'package.json': pkg.version,
  'src-tauri/Cargo.toml': cargoVersion,
  'src-tauri/tauri.conf.json': tauriConf.version,
};

let failed = false;

const declared = Object.values(versions).filter(Boolean);
if (cargoVersion === undefined) {
  console.error('FAIL: no version found in src-tauri/Cargo.toml');
  failed = true;
} else if (new Set(declared).size !== 1) {
  console.error('FAIL: version mismatch between files:');
  for (const [file, version] of Object.entries(versions)) {
    console.error(`  ${file}: ${version ?? '(missing)'}`);
  }
  failed = true;
}

// Optional tag check: the tag must be exactly "v" + the declared version.
const tag = process.argv[2];
if (tag !== undefined) {
  const expected = `v${pkg.version}`;
  if (tag !== expected) {
    console.error(`FAIL: tag ${tag} does not match the declared version ${expected}`);
    failed = true;
  }
}

if (failed) {
  process.exit(1);
}
console.log(`OK: version ${pkg.version} is consistent everywhere${tag ? ` (tag ${tag})` : ''}.`);
