#!/usr/bin/env node
// `node scripts/third-party-source.mjs <folder>` puts the source of every library inside the app in one archive, which
// has to be offered wherever the app is (docs/third-party.md). The folder is the one scripts/build-mac.mjs filled. Needs
// curl, git, tar, xz and cargo.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const folder = path.resolve(process.argv[2]);
const run = (command, args, cwd = root) => execFileSync(command, args, { cwd, stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 1 << 28 });
const infoFile = readdirSync(folder).find((name) => name.endsWith('-build-info.txt'));
const name = infoFile.replace('-build-info.txt', '');
const info = readFileSync(path.join(folder, infoFile), 'utf8');
const stage = mkdtempSync(path.join(folder, 'sources-'));
const libraries = path.join(stage, 'libraries');
mkdirSync(libraries);
cpSync(path.join(folder, infoFile), path.join(stage, infoFile));
cpSync(path.join(folder, 'homebrew-recipes'), path.join(stage, 'homebrew-recipes'), { recursive: true });

const formulae = info.split('\n').map((line) => line.split(' | ')).filter((parts) => parts.length === 4);
if (!formulae.length) throw new Error('The build info lists no libraries');
const snapshots = [];
for (const [title, , url, sum] of formulae) {
  const formula = title.split(' ')[0];
  const wanted = sum.replace('sha256 ', '').trim();
  if (wanted !== 'null') {
    const file = path.join(libraries, url.split('/').pop());
    run('curl', ['-fsSL', '--retry', '5', '--retry-all-errors', '--connect-timeout', '30', '-o', file, url]);
    const got = createHash('sha256').update(readFileSync(file)).digest('hex');
    if (got !== wanted) throw new Error(`${formula}: the archive at ${url} has another checksum`);
  } else {
    // Built from a git repository, at the commit its recipe names.
    const commit = readFileSync(path.join(folder, 'homebrew-recipes', `${formula}.rb`), 'utf8').match(/revision:\s*"([0-9a-f]{40})"/)[1];
    const clone = path.join(stage, 'clone');
    run('git', ['init', '-q', clone]);
    run('git', ['fetch', '-q', '--depth', '1', url, commit], clone);
    const short = `${formula}-${commit.slice(0, 7)}`;
    run('git', ['archive', '--format=tar.gz', `--prefix=${short}/`, '-o', path.join(libraries, `${short}.tar.gz`), commit], clone);
    rmSync(clone, { recursive: true, force: true });
    snapshots.push(`${formula} at ${commit}`);
  }
  console.log(`ok  ${title}`);
}

const rust = path.join(stage, 'rust');
mkdirSync(rust);
writeFileSync(path.join(rust, 'cargo-config.toml'), String(run('cargo', ['vendor', '--locked', '--quiet', path.join(rust, 'vendor')]))
  .replace(/^directory = .*$/m, 'directory = "vendor"'));
run('tar', ['-cf', 'vendor.tar', 'vendor'], rust);
run('xz', ['-T0', '-6', 'vendor.tar'], rust);
rmSync(path.join(rust, 'vendor'), { recursive: true, force: true });

const ort = info.match(/^ONNX Runtime (\S+), (\S+)$/m);
writeFileSync(path.join(stage, 'README.txt'), `SOURCE OF THE LIBRARIES INSIDE ${name.replace('-', ' ').toUpperCase()} FOR MAC

libraries/          The source of every Homebrew library in the app, at the exact version in the build-info file. Each
                    archive was checked against the SHA-256 in its Homebrew recipe. Snapshots of a git repository, at
                    the commit the recipe names: ${snapshots.join(', ') || 'none'}.
homebrew-recipes/   The recipe and install receipt each library was built with: options, commands, patches and versions.
                    To rebuild one, use its recipe with Homebrew.
rust/               vendor.tar.xz holds the source of every Rust library, whisper.cpp among them, at the versions in
                    Cargo.lock. Unpack it beside this program's source and copy cargo-config.toml to
                    .cargo/config.toml there; cargo then builds from it.
Not included        ONNX Runtime ${ort[1]}, which is under the MIT licence and used unchanged as Microsoft built it:
                    ${ort[2]}

Breezetake's own source is ${name}-source.tar.gz.
`);
run('tar', ['-cf', path.join(folder, `${name}-third-party-source.tar`), ...readdirSync(stage).sort()], stage);
rmSync(stage, { recursive: true, force: true });
console.log(`Done: ${name}-third-party-source.tar`);
