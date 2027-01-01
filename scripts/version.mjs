// package.json is the canonical version; Rust and Tauri also need it before compilation.
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('../', import.meta.url)));
const read = (path) => readFileSync(path, 'utf8');
const pkg = JSON.parse(read('package.json'));
const [command = 'check', value] = process.argv.slice(2);
if (!['set', 'check', 'tag'].includes(command)) throw Error('Expected set, check or tag');
const version = command === 'set' ? value : pkg.version;
if (!/^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-rc\.[1-9]\d*)?$/.test(version))
  throw Error('Expected X.Y.Z or X.Y.Z-rc.N');
if (command === 'tag' && (version.includes('-') || value !== 'v' + version))
  throw Error('Release tag must match a stable package version');

const changes = new Map();
function sync(path, patterns) {
  const before = read(path);
  let after = before;
  for (const pattern of patterns) {
    if (!pattern.test(after)) throw Error('Missing version field: ' + path);
    after = after.replace(pattern, (_, prefix) => prefix + version);
  }
  if (before !== after) changes.set(path, after);
}
const rootVersion = /(^  "version": ")[^"]+/m;
sync('package.json', [rootVersion]);
sync('package-lock.json', [rootVersion, /("": \{[^}]*?"version": ")[^"]+/]);
sync('src-tauri/tauri.conf.json', [rootVersion]);
sync('src-tauri/Cargo.toml', [/(\[package\]\s+name = "ringkit"\s+version = ")[^"]+/]);
sync('src-tauri/Cargo.lock', [/(\[\[package\]\]\s+name = "ringkit"\s+version = ")[^"]+/]);
const heading = /^(# RingKit v)[^\r\n]+/;
const localPackage = /(RingKit-v)[\d.]+(?:-rc\.\d+)?(?=-windows-x64-local\.zip)/;
for (const path of ['README.md', 'README.en.md']) sync(path, [heading, localPackage]);
sync('CHANGELOG.md', [heading]);
if (command !== 'set' && changes.size)
  throw Error(
    'Version mismatch in ' + [...changes.keys()].join(', ') + '. Run npm run version:set -- ' + version,
  );
for (const [path, text] of changes) writeFileSync(path, text);
console.log('RingKit v' + version);
