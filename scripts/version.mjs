#!/usr/bin/env node
// `node scripts/version.mjs 0.6.0` writes a new version everywhere it is kept. `node scripts/version.mjs --check` says
// whether all those places agree and CHANGELOG.md has news for it, and prints it.
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { news } from './latest.mjs';

process.chdir(path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'));
const NUMBER = String.raw`\d+\.\d+\.\d+`;
const places = [
  ['src-tauri/tauri.conf.json', `("version": ")(${NUMBER})`],
  ['src-tauri/Cargo.toml', `(name = "breezetake"\\nversion = ")(${NUMBER})`],
  ['crates/pipeline/Cargo.toml', `(name = "breezetake-pipeline"\\nversion = ")(${NUMBER})`],
  ['Cargo.lock', `(name = "breezetake"\\nversion = ")(${NUMBER})`],
  ['Cargo.lock', `(name = "breezetake-pipeline"\\nversion = ")(${NUMBER})`],
  ['package.json', `("version": ")(${NUMBER})`],
  ['package-lock.json', `("name": "breezetake",\\n  "version": ")(${NUMBER})`],
  ['package-lock.json', `("name": "breezetake",\\n      "version": ")(${NUMBER})`],
].map(([file, text]) => [file, new RegExp(text)]);
const wanted = process.argv[2];
if (wanted === '--check') {
  const found = places.map(([file, text]) => [file, readFileSync(file, 'utf8').match(text)?.[2]]);
  const version = found[0][1];
  const wrong = found.filter(([, one]) => one !== version);
  if (!version || wrong.length) throw new Error(`These do not say ${version}: ${wrong.map(([file]) => file).join(', ')}`);
  news(version);
  console.log(version);
} else {
  if (!new RegExp(`^${NUMBER}$`).test(wanted ?? '')) throw new Error('Give a version such as 0.6.0');
  for (const [file, text] of places) {
    const before = readFileSync(file, 'utf8');
    if (!text.test(before)) throw new Error(`No version found in ${file}`);
    writeFileSync(file, before.replace(text, (_, start) => start + wanted));
  }
  console.log(`Now ${wanted}. Write what is new in CHANGELOG.md.`);
}
