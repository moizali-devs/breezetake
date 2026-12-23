#!/usr/bin/env node
// Builds "Breezetake" for Apple Silicon and puts it in a disk image: `node scripts/build-mac.mjs` on a Mac set up as
// README.md says. The app is signed ad hoc, not by an Apple developer account. Beside the image go this program's
// source and a list of where every bundled library came from, which have to travel with it (README.md, Licence), and the
// package that the app updates itself with, not signed yet.
// `--older 0.0.1` makes only a disk image that says it is that version, in the folder `older`: tests/mac/update.sh
// updates it.
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { COMMIT as ORT_COMMIT, VERSION as ORT_VERSION, fetchOnnxRuntime } from './fetch-onnxruntime.mjs';

if (process.platform !== 'darwin' || process.arch !== 'arm64') throw new Error('This needs a Mac with Apple Silicon.');
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
process.chdir(root);
const target = path.resolve(process.env.CARGO_TARGET_DIR || 'target');
const run = (command, args) => execFileSync(command, args, { stdio: 'inherit' });
const output = (command, args) => execFileSync(command, args, { encoding: 'utf8', maxBuffer: 1 << 28 }).trim();
const older = process.argv[2] === '--older' && process.argv[3];
const { productName, ...settings } = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'));
const version = older || settings.version;

// ONNX Runtime is opened when faces are looked for, so nothing links it; bundle-macos-libs.py copies it.
const ort = await fetchOnnxRuntime();
const licences = (dir) => readdirSync(`assets/${dir}`).filter((name) => name.endsWith('.txt'))
  .map((name) => [path.join(root, 'assets', dir, name), `licenses/${dir}/${name}`]);
const resources = Object.fromEntries([
  [path.join(root, 'LICENSE'), 'licenses/LICENSE'],
  ...ort.notices.map((file) => [file, `licenses/onnxruntime/${path.basename(file)}`]),
  ...['stickers', 'sample', 'sounds'].flatMap(licences),
  ...readdirSync('assets/fonts', { withFileTypes: true }).filter((entry) => entry.isDirectory())
    .map(({ name }) => [path.join(root, 'assets/fonts', name, 'OFL.txt'), `licenses/fonts/${name}/OFL.txt`]),
]);
mkdirSync(target, { recursive: true });
const config = path.join(target, 'bundle-config.json');
writeFileSync(config, JSON.stringify({ version, bundle: { resources } }, null, 2));
run(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'build', '--bundles', 'app', '--config', config, '--', '--locked']);

const bundle = path.join(target, 'release', 'bundle');
const app = path.join(bundle, 'macos', `${productName}.app`);
run('python3', ['scripts/bundle-macos-libs.py', app, ort.library]);

const out = path.join(bundle, older ? 'older' : 'dmg');
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const name = `${productName.replaceAll(' ', '-')}-${version}`;

const stage = mkdtempSync(path.join(target, 'dmg-'));
try {
  run('ditto', [app, path.join(stage, `${productName}.app`)]);
  symlinkSync('/Applications', path.join(stage, 'Applications'));
  cpSync('scripts/first-open.txt', path.join(stage, 'Read me first.txt'));
  const args = ['create', '-ov', '-format', 'UDZO', '-volname', productName, '-srcfolder', stage, path.join(out, `${name}-apple-silicon.dmg`)];
  // GitHub's runners sometimes hold a disk image for a moment (actions/runner-images#7522).
  for (let tries = 1; spawnSync('hdiutil', args, { stdio: 'inherit' }).status !== 0; tries++) {
    if (tries === 4) throw new Error('hdiutil could not make the disk image');
    execFileSync('sleep', [String(5 * tries)]);
  }
} finally {
  rmSync(stage, { recursive: true, force: true });
}

if (older) process.exit();

// Without the ._ files that a Mac adds for its own attributes: they would break the signature.
execFileSync('tar', ['-czf', path.join(out, `${name}-apple-silicon.app.tar.gz`), '-C', path.dirname(app), path.basename(app)],
  { stdio: 'inherit', env: { ...process.env, COPYFILE_DISABLE: '1' } });
run('git', ['archive', '--format=tar.gz', `--prefix=${name}/`, '-o', path.join(out, `${name}-source.tar.gz`), 'HEAD']);
// Each copied library's Homebrew folder names its formula and version.
const libraries = readFileSync(path.join(app, 'Contents/Resources/bundled-libraries.txt'), 'utf8').trim();
const formulae = [...new Set([...libraries.matchAll(/\/Cellar\/([^/]+)\//g)].map((found) => found[1]))].sort();
const sources = formulae.length ? JSON.parse(output('brew', ['info', '--json=v2', '--formula', ...formulae])).formulae : [];
// The recipe each library was built with, as Homebrew keeps it beside the library, with its patches and options.
const recipes = path.join(out, 'homebrew-recipes');
mkdirSync(recipes);
for (const keg of new Set([...libraries.matchAll(/(\/\S*\/Cellar\/[^/]+\/[^/]+)\//g)].map((found) => found[1]))) {
  for (const file of readdirSync(path.join(keg, '.brew'))) cpSync(path.join(keg, '.brew', file), path.join(recipes, file));
  cpSync(path.join(keg, 'INSTALL_RECEIPT.json'), path.join(recipes, `${path.basename(path.dirname(keg))}-receipt.json`));
}
writeFileSync(path.join(out, `${name}-build-info.txt`), [
  `${productName} ${version}, commit ${output('git', ['rev-parse', 'HEAD'])}`,
  output('rustc', ['--version']),
  `ONNX Runtime ${ORT_VERSION}, https://github.com/microsoft/onnxruntime/tree/${ORT_COMMIT}`,
  'Signature: ad hoc, not notarized',
  '', 'Homebrew formulae of the bundled libraries, with their licences and sources:',
  ...sources.map((f) => `${f.full_name} ${f.installed.map((i) => i.version).join(', ')} | ${f.license} | ${f.urls.stable.url} | sha256 ${f.urls.stable.checksum}`),
  '', 'Bundled libraries:', libraries, '',
].join('\n'));
console.log(`\nDone: ${out}`);
