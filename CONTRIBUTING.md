# Contributing

Use Windows x64, Node 24, stable Rust MSVC, Visual Studio C++ Build Tools and Edge WebView2. Run these in the repository root:

```powershell
npm ci
npm run build
node scripts/sign.mjs test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml --release --locked -- --test-threads=1
cargo test --manifest-path src-tauri/Cargo.toml --release --locked --features nexus-testing -- --test-threads=1
npm install --ignore-scripts --prefix "$env:TEMP/ringkit-ui" playwright@1.56.1
$env:NODE_PATH = "$env:TEMP/ringkit-ui/node_modules"
node checks/ui.cjs
```

Build with `npm run desktop`. For UI screenshots, set RINGKIT_SCREENSHOTS=1 only for the screenshot run. The browser tests mock IPC and account access. Rust tests use temporary game fixtures. The ignored live test requires network access; it is not a release credential test.

## Where to make changes

- `src/bridge.ts` is the desktop IPC boundary. Keep its payloads consistent with `src-tauri/src/main.rs`.
- `src/library.ts` holds outfit and library rules; `src/studio.tsx` hosts the editor. The Rust library, deploy and studio modules own filesystem changes and recovery.
- `src/nexus.ts` handles Nexus metadata and update matching. Download queue state lives in `src/downloads.tsx`; the native transfer and resume modules handle file I/O.

Run `npm run version:check` to check the app version. Maintainers use `npm run version:set -- X.Y.Z` to sync the app version, lockfiles and documentation headings. After staging new files, run `python scripts/pack-source.py --check` with Python 3. Update the source allowlist when adding new paths.

## Pull requests

Keep user data out of fixtures. Never include mods, tokens, browser profiles, signed links, proprietary assets or generated executables in a pull request. Preserve stored identifiers across translations and add interface strings to src/en.json. Include a minimal reproduction and tests for changes to deployment or downloads. See [security reporting](SECURITY.md).

欢迎提交中文 Issue 和 PR。部署相关改动请覆盖失败回滚和外部文件保护，不要附带实际游戏文件。贡献按本项目 MIT 许可提交。
