// Run after npm ci and Cargo build. Collect actual Windows target dependency notices.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
const notices = [
  'RingKit · Third-party software\nSee the accompanying LICENSE for project code. Dependencies retain their own licenses.\n',
];
const args = [
  'metadata',
  '--format-version',
  '1',
  '--locked',
  '--offline',
  '--filter-platform',
  'x86_64-pc-windows-msvc',
  '--manifest-path',
  'src-tauri/Cargo.toml',
];
if (process.argv.includes('--mirror')) args.unshift('--config', 'offline.toml');
const deps = JSON.parse(execFileSync('cargo', args, { maxBuffer: 40 * 1024 * 1024, encoding: 'utf8' }));
function add(name, license, source, dir) {
  const files = fs
    .readdirSync(dir, { withFileTypes: true })
    .filter(
      (f) => f.isFile() && /^(licen[cs]e|copying|notice|copyright|unlicense)([_.-].+)?$/i.test(f.name),
    );
  notices.push('\n' + name + ' · ' + (license || 'See upstream notice') + '\n' + source);
  for (const file of files) notices.push(fs.readFileSync(path.join(dir, file.name), 'utf8').trim());
  // bcdec_rs 0.2.1 omits the repository-level MIT notice from the crate tarball.
  if (!files.length && name === 'bcdec_rs 0.2.1') {
    notices.push(
      'https://github.com/ScanMountGoat/image_dds/blob/5e1ef829f8c44980e21bdcda2e1ffb574b81b57b/LICENSE',
      fs.readFileSync('LICENSE', 'utf8').replace(/^Copyright .*$/m, 'Copyright (c) 2023 SMG'),
    );
  } else if (!files.length) notices.push('License text and corresponding source: ' + source);
}
for (const p of deps.packages) {
  if (p.name === 'ringkit') continue;
  add(
    p.name + ' ' + p.version,
    p.license,
    'https://crates.io/crates/' + p.name + '/' + p.version,
    path.dirname(p.manifest_path),
  );
}
const packages = JSON.parse(fs.readFileSync('package-lock.json', 'utf8')).packages;
for (const [dir, p] of Object.entries(packages)) {
  if (!dir || p.dev || !fs.existsSync(dir)) continue;
  const name = dir.split('node_modules/').pop();
  add(name + ' ' + p.version, p.license, p.resolved, dir);
}
for (const name of ['SOURCES.txt', 'MPL-2.0.txt'])
  notices.push(fs.readFileSync('public/offline/' + name, 'utf8'));
fs.mkdirSync('release', { recursive: true });
const text = notices.join('\n\n');
if (/[A-Z]:\\Users\\/i.test(text)) throw new Error('Personal path found in generated notices');
fs.writeFileSync('release/THIRD-PARTY.txt', text);
console.log('Third-party notices:', text.length, 'characters');
