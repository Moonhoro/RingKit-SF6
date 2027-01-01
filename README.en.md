# RingKit v0.1.0

A Street Fighter 6 mod manager for Windows. Drop in a mod, pick an outfit by fighter and costume slot, and switch between vanilla and your last setup without deleting your library.

[简体中文](README.md) · [Installation](#install-ringkit) · [First mod](#install-your-first-mod) · [Outfit editor](#mix-and-match-outfits) · [Troubleshooting](#troubleshooting)

## Install RingKit

1. **Get the Windows x64 ZIP** from **Releases → Assets** on GitHub. The local package is `RingKit-v0.1.0-windows-x64-local.zip`. Neither the GitHub **Source code** downloads nor the `-source.zip` archive contains the app.
2. **Close SF6 and extract the entire ZIP** to a writable folder outside the game, such as `D:\Games\RingKit`. Open `RingKit.exe`. To switch languages, select **设置 → English**.
3. **Check Settings → Street Fighter 6 folder.** If detection fails, click **Browse** and select the folder containing both `StreetFighter6.exe` and `re_chunk_000.pak`.

RingKit needs the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). For RAR and 7Z archives, install [7-Zip](https://www.7-zip.org/) in its default location or extract them yourself and import the folder.

**Already have a library?** Close RingKit and keep the `RingKit.data` folder next to the executable when replacing the app.

## Install your first mod

For this example, pick a replacement for Chun-Li’s first costume.

1. Open **Files** on the [Nexus Mods](https://www.nexusmods.com/streetfighter6) listing. Look for **Chun-Li C1**: C1 replaces the first costume, C2 the second.
2. Download the file. Drag the ZIP, RAR, 7Z or PAK into RingKit, or choose **My mods → Import mod**. If you already extracted it, drag in the folder containing `natives`.
3. Click **Enable now** in the import dialog. If **Conflicts** opens instead, select the variant and its requirements, leave your other active mods selected, then click **Apply**.
4. For loose files (a `natives` folder), choose **Set up & enable** when prompted to install REFramework and enable Loose File Loader. For a PAK patch, verify the source and game compatibility before confirming.
5. Check that the mod is **Active** in **My mods**. Click **Play** and select Chun-Li’s first costume in the game. A replacement changes an existing costume, not the number of slots.

![My mods: import files at the top right and toggle individual mods on each row](docs/images/library-en.png)

## Mix and match outfits

To wear a complete outfit, open **Wardrobe**, select the fighter and costume slot, then click **Wear**. Click a card image to view its previews.

**Want the clothes from outfit A and the hair from outfit B?**

1. Open **Wardrobe → Mix & match** and choose two mods for the same fighter and costume slot.
2. In **Outfit parts**, choose A for **Full outfit** and B for **Hair**. A part can only be swapped if the mod supplies it separately.
3. Drag to rotate a supported model, scroll to zoom or use the arrows to switch views. Name the combination and click **Save outfit**. Both original mods stay in your library.

![Wardrobe: outfits grouped by fighter and costume slot, with Mix & match at the top right](docs/images/wardrobe-en.png)

## Manage and restore setups

| Task | Where to go |
| --- | --- |
| Turn off mods but keep the loader | **My mods → Disable all**. |
| Switch to vanilla and back | Close SF6 and finish pending transfers. Click **Go vanilla** at the top right. Click **Restore mods** in the same place to restore your active mods, slot choices and file priorities. |
| Save multiple setups | **My mods → Presets** saves combinations and priorities. Import or export a preset to share the configuration without the mod files. |
| Resolve overlapping files | In **Conflicts**, pick the source for each file. In **Presets**, move the preferred mod higher. RingKit cannot inspect conflicts inside PAKs. |
| Recover a deleted mod or undo a change | Restore the mod from **My mods → Trash**. Open **Recovery → Snapshots** to restore one of up to 30 recent configurations. |
| Migrate from Fluffy | In **Settings → Import Fluffy**, select `Games\SF6\Mods`. Disable the imported mods in Fluffy before enabling them in RingKit. |

**Go vanilla** removes files deployed by RingKit and the loader it installed. Remove manual patches and other managers’ deployments separately.

## Nexus Mods and downloads

With the **local package**, download files from [Nexus Mods for SF6](https://www.nexusmods.com/streetfighter6) in your browser and drop them into RingKit. If **Settings** includes **Sign in to Nexus**, connect your account for these features:

- **Discover:** Search by fighter or category, sort by popularity and bookmark mods. Optional English-to-Chinese translation switches providers when a quota runs out or can run offline.
- **Download & install:** Select **Settings → Mod download folder**, then click **Download & install** on the mod page. Use **Choose manually** to pick a specific slot such as C1 or C2. If Nexus asks for confirmation, click **Slow Download** on the website.
- **Downloads:** Track download, extraction and installation progress. Pause supported direct transfers and click **Resume** after restarting. If a saved file fails to install, fix the problem and click **Retry install**.
- **Updates:** Check linked mods for updates. When direct access is available and the replacement file is unambiguous, update eligible mods in place. Otherwise, select the file manually.

## Troubleshooting

**No RingKit.exe after extraction?**

Check that you downloaded the Windows x64 package, not the source archive.

**The mod is active but nothing changed in the game.**

Check the fighter and costume slot first. Loose files need Loose File Loader enabled in **Settings**. After a game update, run **My mods → Recovery → Deployment**, then use **Settings → Repair now** to replace missing files. Repair cannot make an incompatible mod work with the game.

**Can I add a slot instead of replacing a costume?**

Extra slots require a separate loader. See [costume and stage slots (Chinese)](docs/guide.zh.md#服装舞台和配色).
