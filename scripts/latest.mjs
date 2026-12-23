#!/usr/bin/env node
// `node scripts/latest.mjs <folder>` writes what the app reads to find an update (latest.json) and the text of the
// release (release.md), beside the signed package in that folder. The news comes from CHANGELOG.md.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** The lines under a version in CHANGELOG.md. */
export function news(version) {
  const log = readFileSync(path.join(root, 'CHANGELOG.md'), 'utf8').replaceAll('\r', '');
  const text = log.split(/^## /m).find((part) => part.startsWith(`${version},`))?.split('\n').slice(1).join('\n').trim();
  if (!text) throw new Error(`CHANGELOG.md has nothing about ${version}`);
  return text;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const folder = process.argv[2];
  const file = readdirSync(folder).find((name) => name.endsWith('.app.tar.gz'));
  const version = file.match(/-(\d+\.\d+\.\d+)-/)[1];
  const text = news(version);
  const url = `https://github.com/moizali-devs/breezetake/releases/download/v${version}/${file}`;
  const signature = readFileSync(path.join(folder, `${file}.sig`), 'utf8').trim();
  // The app shows plain text.
  const notes = text.replaceAll(/\[([^\]]+)\]\([^)]+\)/g, '$1').replaceAll(/[*`]/g, '');
  const latest = { version, notes, pub_date: new Date().toISOString(), platforms: { 'darwin-aarch64': { signature, url } } };
  writeFileSync(path.join(folder, 'latest.json'), `${JSON.stringify(latest, null, 2)}\n`);
  const name = `Breezetake-${version}`;
  writeFileSync(path.join(folder, 'release.md'), `${text}

**Have Breezetake 0.5.0 or newer?** Click **Check for updates** at the bottom of its window. Nothing to download here.

**New here, or on an older version?** Download \`${name}-apple-silicon.dmg\` below, open it and drag Breezetake onto Applications. You need a Mac with an Apple chip and macOS 15 or newer. The app is not notarized: open it once, click **Done**, then System Settings, Privacy & Security, **Open Anyway**. The first start downloads about 1.3 GB of speech files.

| File | What it is |
|---|---|
| \`${name}-apple-silicon.dmg\` | The app |
| \`${name}-source.tar.gz\` | Its complete source |
| \`${name}-third-party-source.tar\` | The source of the libraries inside it |
| \`${name}-build-info.txt\` | Every bundled library with its version |
| \`${file}\`, its \`.sig\` and \`latest.json\` | For the update button |

Made by Moiz. Built on [Nuzky](https://github.com/nuzkyapp/nuzky) 0.1.21-alpha, which does not make or support this app. GPL-3.0-or-later, no warranty.
`);
}
