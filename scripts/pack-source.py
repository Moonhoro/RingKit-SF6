"""Build a source-only GitHub import archive from an explicit allowlist."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import json
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
version = json.loads((root / 'package.json').read_text(encoding='utf-8'))['version']
subprocess.run(['node', 'scripts/version.mjs', 'check'], cwd=root, check=True)
out = root / 'release' / f'v{version}' / f'RingKit-SF6-v{version}-source.zip'
files = """
.gitattributes .gitignore LICENSE NOTICE.md CONTRIBUTING.md CHANGELOG.md SECURITY.md README.md README.en.md
.github/workflows/windows.yml .github/ISSUE_TEMPLATE/bug.md .github/pull_request_template.md
package.json package-lock.json tsconfig.json index.html checks/ui.cjs
scripts/notices.mjs scripts/pack-source.py scripts/prepare-offline.mjs scripts/sign.mjs scripts/version.mjs
public/offline/SOURCES.txt public/offline/MPL-2.0.txt public/offline/model.bin public/offline/lex.bin public/offline/srcvocab.bin public/offline/trgvocab.bin
src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json src-tauri/build.rs src-tauri/icons/icon.ico src-tauri/capabilities/main.json
docs/release.md docs/nexus-request.txt docs/guide.zh.md docs/images/ringkit.svg
docs/images/library-en.png docs/images/library-zh.png docs/images/wardrobe-en.png docs/images/wardrobe-zh.png
src/en.json src/style.css
""".split()
for glob in ('src/*.ts', 'src/*.tsx', 'src-tauri/src/*.rs'):
    files.extend(sorted(f.relative_to(root).as_posix() for f in root.glob(glob)))
if len(files) != len(set(files)):
    raise ValueError('Duplicate paths')
for name in files:
    f = root / name
    if not f.is_file() or f.resolve() != f or f.stat().st_size == 0:
        raise ValueError(name)
if (root / '.git').exists():
    tracked = subprocess.check_output(['git', 'ls-files', '-z'], cwd=root).decode().split('\0')[:-1]
    difference = set(tracked) ^ set(files)
    if difference:
        raise ValueError(f'Git and source package differ: {sorted(difference)}')
if sys.argv[1:] == ['--check']:
    print('Source inventory:', len(files), 'files')
    sys.exit(0)
out.parent.mkdir(parents=True, exist_ok=True)
with ZipFile(out, 'w', compression=ZIP_DEFLATED, compresslevel=5) as archive:
    for name in files:
        archive.write(root / name, name)
with ZipFile(out) as archive:
    if set(archive.namelist()) != set(files):
        raise ValueError('Invalid archive')
print(out.name, len(files), 'files')
