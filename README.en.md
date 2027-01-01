# RingKit · Street Fighter 6

[简体中文](README.md) · [Security & privacy](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

A Windows mod manager for Street Fighter 6. Build outfits by fighter and slot, choose which mod supplies a conflicting file, then switch between your saved setup and vanilla without deleting your library.

![Wardrobe with synthetic example data](docs/images/wardrobe-en.png)

## Quick start

1. Use a writable folder outside the game on Windows x64 with WebView2. Keep **RingKit.data** next to the application when upgrading. Install [7-Zip](https://www.7-zip.org/) for RAR and 7Z support.
2. Open RingKit, go to **设置 → English**, confirm the game folder, then drop in a ZIP, RAR, 7Z, PAK or a folder containing `natives`. Choose a variant. Loose files need REFramework; only install components you trust.
3. **Wardrobe** groups outfits by fighter and slot. **Conflicts** lets you change priority and override file sources. A PAK header check cannot detect conflicts inside the package.
4. Exit SF6 and finish transfers before selecting **Go vanilla**. It removes RingKit-managed deployments and the loader installed by RingKit. External tools must clean up their own files. **Restore mods** brings the last combination back. Recovery also keeps up to 30 snapshots.

The outfit editor renders selected SF6 loose meshes locally (internal version 230403828). Select sources by outfit part, or open Advanced to override individual files. Drag to orbit, scroll to zoom and click to enlarge. Matching loose ALBD maps (BC1/BC3/BC7) supply base colors when present. Missing game assets, dye effects and cloth simulation are not rendered. The eight fixed views remain available without WebGL 2. Saved outfits use the front view as a cover when available.

Use mods offline. Game updates may break mods. Do not manage the same files with two managers.

## Build channels

- **Default / local:** library, presets, wardrobe and recovery. Download on the website and drag in the archive.
- **Personal testing:** private testing and Nexus review only. Connect with a personal API key once. Do not distribute this build publicly.
- **Registered:** requires an assigned Nexus Mods application slug. Authorize in your browser. RingKit receives a separate application key via Nexus SSO. Download access is determined by Nexus; some files still require website approval.

Online builds include Nexus browsing, English-to-Chinese translation, update detection and queued downloads. Some native errors and mod metadata retain their original language.

## Build

Install Node.js 24, stable Rust with the Windows MSVC toolchain, Visual Studio C++ Build Tools and WebView2.

```powershell
npm ci
npm run desktop
```

Output: `src-tauri/target/release/ringkit.exe`. The default build does not accept personal keys. [Release guide (Chinese)](docs/release.md) · [License](LICENSE) · [Notices](NOTICE.md).

An independent project, not affiliated with Capcom or Nexus Mods.
