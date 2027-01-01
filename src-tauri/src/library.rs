use crate::transfer::{Meter, Report};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::LazyLock,
};
use uuid::Uuid;
use zip::ZipArchive;

pub fn save(p: &Path, data: &impl Serialize) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
    serde_json::to_writer(&mut f, data)?;
    f.as_file().sync_all()?;
    f.persist(p)?;
    Ok(())
}
pub fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    Ok(serde_json::from_reader(File::open(p)?)?)
}
pub fn valid(g: &Path) -> bool {
    g.is_absolute()
        && g.join("StreetFighter6.exe").is_file()
        && g.join("re_chunk_000.pak").is_file()
}
pub fn detect() -> PathBuf {
    use winreg::{enums::*, RegKey};
    let mut roots = Vec::new();
    for (h, k, v) in [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
    ] {
        if let Ok(s) = RegKey::predef(h)
            .open_subkey(k)
            .and_then(|k| k.get_value::<String, _>(v))
        {
            roots.push(PathBuf::from(s))
        }
    }
    for c in 'C'..='Z' {
        for name in ["Steam", "SteamLibrary", r"Program Files (x86)\Steam"] {
            roots.push(format!("{c}:\\{name}").into());
        }
    }
    let path = Regex::new(r#""path"\s*"([^"]+)""#).unwrap();
    for p in roots.clone() {
        if let Ok(s) = fs::read_to_string(p.join("steamapps/libraryfolders.vdf")) {
            for c in path.captures_iter(&s) {
                roots.push(c[1].replace(r"\\", r"\").into())
            }
        }
    }
    let dir = Regex::new(r#""installdir"\s*"([^"]+)""#).unwrap();
    for p in roots {
        if let Ok(s) = fs::read_to_string(p.join("steamapps/appmanifest_1364780.acf")) {
            if let Some(m) = dir.captures(&s) {
                let game = p.join("steamapps").join("common").join(&m[1]);
                if valid(&game) {
                    return game;
                }
            }
        }
    }
    PathBuf::new()
}
pub fn idle(g: &Path) -> Result<()> {
    ensure!(valid(g), "请先选择街霸 6 安装目录。");
    #[cfg(test)]
    if crate::tests::is_fixture(g) {
        return Ok(());
    }
    use windows_sys::Win32::{Foundation::*, System::Diagnostics::ToolHelp::*};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        ensure!(snap != INVALID_HANDLE_VALUE, "无法检查游戏运行状态。");
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of_val(&e) as _;
        let mut ok = Process32FirstW(snap, &mut e);
        let mut open = false;
        while ok != 0 {
            if String::from_utf16_lossy(&e.szExeFile)
                .trim_end_matches('\0')
                .eq_ignore_ascii_case("StreetFighter6.exe")
            {
                open = true;
                break;
            }
            ok = Process32NextW(snap, &mut e)
        }
        CloseHandle(snap);
        ensure!(!open, "请先退出街霸 6，再更改模组。");
    }
    Ok(())
}
pub fn linked(p: &Path) -> Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(m) => Ok(m.file_attributes() & 0x400 != 0),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
pub fn safe(s: &str) -> Result<()> {
    static DEV: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(con|prn|aux|nul|com\d|lpt\d)(\.|$)").unwrap());
    ensure!(
        s.len() <= 500
            && !s
                .chars()
                .any(|c| c.is_control() || r#"/:*?"<>|"#.contains(c))
            && s.split('\\')
                .all(|c| !c.is_empty() && !c.ends_with([' ', '.']) && !DEV.is_match(c)),
        "包含不安全路径，已取消。"
    );
    Ok(())
}
fn code_path(s: &str) -> bool {
    static CODE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"(?i)\.(?:dll|lua|luac|exe|sys|scr|bat|cmd|ps1|psm1|vbs|vbe|js|jse|mjs|cjs|msi|msp|asi|lnk|com|jar|hta|wsf|wsh|url|reg|cpl|ocx|pif|py|sh|so|dylib|wasm)(?:\.|$)"
    ).unwrap()
    });
    CODE.is_match(s.rsplit('\\').next().unwrap_or(s))
}

pub(crate) fn resource(s: &str) -> bool {
    const PREFIX: &str = "natives\\stm\\";
    if !s
        .get(..PREFIX.len())
        .is_some_and(|root| root.eq_ignore_ascii_case(PREFIX))
        || code_path(s)
    {
        return false;
    }
    // RE Engine: asset.type.version[.platform][.language]. New resource types
    // can be deployed as opaque data. Some version IDs (lmap) are signed.
    static VERSIONED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"(?i)\.[a-z][a-z0-9_]{0,39}\.-?[0-9]{1,10}(?:\.(?:x64|stm))?(?:\.(?:ja|en|fr|it|de|es|es419|ru|pl|ko|zhcn|zhtw|ptbr|pt|ar|th|tr|nl|sv|da|fi|no|cs|hu|el|id|vi|uk))?$"
    ).unwrap()
    });
    // Preserve legacy and unversioned formats without treating any filename
    // under natives as an asset (especially arbitrary .x64 files).
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
        r"(?i)\.(?:tex|mesh|mdf2|mmtr|motlist|motbank|mot|chain2?|cfil|scn|user|pfb|gui|msg|uvar|uvs|fsmv2|efx|material|bnk|pck|spck|wem|mov|via|fbxskel|skeleton|gpuc|rcol|rtex|sdf|oft|gcf|mcol|mcsk|mcmt|ucurve|vfx|sbnk|fbx|motfsm2|motcam|clip|mcam|chf|fur|meshlet|mdf|bnk2|wcc2?|ucontainer|bvh",
        r"|ainvm|aiwayp|bhvt|cdef|cmat|dblc|def|eem|efcsv|fbik|fchar|fcmndatals|fextdata|finf|fol|fpolygon|fslt|fsubchar|fxct|gcp|gpbf|gpumotlist|havokcloth|ies|ift|ikbodyrig|iklookat2|jcns|jmap|jointlodgroup|lfa|lmap|lod|lprb|mame|mameac|mamenes|mcambank|mcamlist|mmtrs|ncf|pci|prb|psop|rbs|rcf|rcfg|rdd|rmesh|rtbs|rtmr|sss|sst|star|stmesh|swms|tean|tml|tmlbld|tmlfsm2|vsdf)",
        r"(?:\.[0-9]+)?(?:\.stm)?(?:\.[0-9]+)?$"
    )).unwrap()
    });
    VERSIONED.is_match(s) || KNOWN.is_match(s)
}
pub fn target(g: &Path, rel: &str) -> Result<PathBuf> {
    safe(rel)?;
    ensure!(
        resource(rel) || rel == r"pak\mod.pak",
        "不支持该资源：{rel}"
    );
    let mut p = g.to_owned();
    for c in rel.split('\\') {
        p.push(c);
        ensure!(!linked(&p)?, "路径含链接，已停止：{}", p.display())
    }
    Ok(p)
}
pub fn same(a: &Path, b: &Path) -> Result<bool> {
    let mut a = File::open(a)?;
    let mut b = File::open(b)?;
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let mut buf = [0; 32768];
    let mut other = [0; 32768];
    loop {
        let n = a.read(&mut buf)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut other[..n])?;
        if buf[..n] != other[..n] {
            return Ok(false);
        }
    }
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Mod {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub group: String,
    pub nexus: u32,
    pub size: u64,
    pub files: Vec<String>,
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub cover: String,
    #[serde(default)]
    pub incomplete: bool,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub extra: bool,
    #[serde(default)]
    pub patch: u32,
    #[serde(default)]
    pub source_version: String,
    #[serde(default)]
    pub pack: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub variant: String,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub exclusive: String,
    #[serde(default)]
    pub incompatible: Vec<String>,
    #[serde(default)]
    pub stage: bool,
    #[serde(default)]
    pub photos: u32,
    #[serde(default)]
    pub pins: Vec<String>,
    #[serde(default)]
    pub recipe: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Receipt {
    pub game: PathBuf,
    pub complete: bool,
    #[serde(default)]
    pub pins: Vec<String>,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub extra: bool,
    #[serde(default)]
    pub patch: u32,
}
impl Mod {
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join("library").join(&self.id)
    }
    pub fn receipt(&self, root: &Path) -> PathBuf {
        self.dir(root).join("active.json")
    }
    pub fn load(root: &Path, id: &str) -> Result<Self> {
        ensure!(
            Uuid::parse_str(id).is_ok() && id.len() == 32,
            "无效的模组编号"
        );
        let d = root.join("library").join(id);
        ensure!(!linked(&d)?, "模组路径无效");
        let mut m: Mod = read(&d.join("mod.json"))?;
        ensure!(m.id == id, "模组记录不匹配");
        let r = m.receipt(root);
        m.on = r.exists();
        if m.on {
            let receipt = read::<Receipt>(&r)?;
            m.incomplete = !receipt.complete;
            m.pins = receipt.pins;
            m.priority = receipt.priority;
            m.extra = receipt.extra;
            m.patch = receipt.patch;
        }
        if let Ok(pic) = fs::read(d.join("cover")) {
            let mime = if pic.starts_with(b"\x89PNG") {
                "png"
            } else {
                "jpeg"
            };
            m.cover = format!("data:image/{mime};base64,{}", STANDARD.encode(pic));
        }
        Ok(m)
    }
    pub fn list(root: &Path) -> Result<Vec<Mod>> {
        let mut mods = Vec::new();
        for e in fs::read_dir(root.join("library"))? {
            let e = e?;
            if e.path().join("mod.json").exists() {
                mods.push((
                    e.metadata()?.modified()?,
                    Self::load(root, &e.file_name().to_string_lossy())?,
                ))
            }
        }
        mods.sort_by_key(|a| std::cmp::Reverse(a.0));
        Ok(mods.into_iter().map(|x| x.1).collect())
    }
    pub fn pak(&self) -> bool {
        self.files.len() == 1 && self.files[0] == r"pak\mod.pak"
    }
    pub fn write_info(&self, root: &Path) -> Result<()> {
        let mut info = self.clone();
        info.cover.clear();
        info.incomplete = false;
        info.on = false;
        info.extra = false;
        info.pins.clear();
        info.priority = 0;
        info.patch = 0;
        save(&self.dir(root).join("mod.json"), &info)
    }
    pub fn remove(&self, root: &Path) -> Result<()> {
        ensure!(!self.receipt(root).exists(), "请先关闭模组。");
        let d = self.dir(root);
        ensure!(!linked(&d)?, "不能移除链接目录");
        let trash = root.join("removed");
        fs::create_dir_all(&trash)?;
        ensure!(!linked(&trash)?, "回收站路径无效");
        fs::rename(d, trash.join(&self.id))?;
        Ok(())
    }
}
const LIMIT: u64 = 3 * 1024 * 1024 * 1024;
struct Entry {
    path: String,
    size: u64,
    index: usize,
}
enum Source {
    Folder(PathBuf),
    Zip(Box<ZipArchive<File>>),
    Seven(PathBuf, PathBuf),
}
fn seven() -> Result<PathBuf> {
    for dir in ["7-Zip", "7-Zip-Zstandard"] {
        let path = Path::new(r"C:\Program Files").join(dir).join("7z.exe");
        if path.is_file() {
            return Ok(path);
        }
    }
    bail!("请安装 7-Zip 或解压后拖入文件夹。")
}
fn cmd(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    c.creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    c
}
impl Source {
    fn open(p: &Path) -> Result<(Self, Vec<Entry>)> {
        let mut items = Vec::new();
        let src = if p.is_dir() {
            ensure!(!valid(p), "请拖入模组文件夹，不要拖入游戏本体。");
            for e in walkdir::WalkDir::new(p).max_depth(48) {
                let e = e?;
                ensure!(!linked(e.path())?, "不支持链接文件");
                if e.file_type().is_file() {
                    items.push(Entry {
                        path: e
                            .path()
                            .strip_prefix(p)?
                            .to_string_lossy()
                            .replace('/', "\\"),
                        size: e.metadata()?.len(),
                        index: 0,
                    })
                }
                ensure!(items.len() <= 10000, "文件过多")
            }
            Self::Folder(p.into())
        } else {
            match p
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .as_str()
            {
                "pak" => {
                    ensure!(!linked(p)?, "不能导入链接");
                    items.push(Entry {
                        path: p.file_name().unwrap().to_string_lossy().into_owned(),
                        size: p.metadata()?.len(),
                        index: 0,
                    });
                    Self::Folder(p.parent().unwrap().into())
                }
                "zip" => {
                    let mut zip = ZipArchive::new(File::open(p)?).context("无法读取 ZIP 文件")?;
                    ensure!(zip.len() <= 15000, "文件过多");
                    for i in 0..zip.len() {
                        let f = zip.by_index_raw(i)?;
                        if f.is_dir() {
                            continue;
                        }
                        ensure!(!f.is_symlink() && !f.encrypted(), "不接受链接或加密 ZIP");
                        items.push(Entry {
                            path: f.name().replace('/', "\\"),
                            size: f.size(),
                            index: i,
                        });
                    }
                    Self::Zip(Box::new(zip))
                }
                "rar" | "7z" => {
                    let exe = seven()?;
                    let mut proc = cmd(&exe)
                        .args(["l", "-slt", "-ba", "-sccUTF-8", "-p-", "--"])
                        .arg(p)
                        .stdout(Stdio::piped())
                        .spawn()?;
                    let mut out = String::new();
                    proc.stdout
                        .take()
                        .unwrap()
                        .take(16_000_001)
                        .read_to_string(&mut out)?;
                    ensure!(
                        proc.wait()?.success() && out.len() <= 16_000_000,
                        "压缩包过大、损坏或加密。"
                    );
                    for block in out.replace("\r\n", "\n").split("\n\n") {
                        let value =
                            |k: &str| block.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("");
                        let name = value("Path = ");
                        if name.is_empty()
                            || value("Folder = ") == "+"
                            || value("Attributes = ").starts_with('D')
                        {
                            continue;
                        }
                        ensure!(
                            !name.starts_with('@') && value("Encrypted = ") != "+",
                            "不支持加密包或特殊文件名。"
                        );
                        items.push(Entry {
                            path: name.into(),
                            size: value("Size = ").parse()?,
                            index: 0,
                        });
                    }
                    Self::Seven(exe, p.into())
                }
                _ => bail!("请拖入 ZIP、RAR、7Z、PAK 或含 natives 的文件夹。"),
            }
        };
        ensure!(items.len() <= 10000, "文件过多。");
        let mut size = 0u64;
        let mut seen = HashSet::new();
        for e in &items {
            safe(&e.path)?;
            ensure!(seen.insert(e.path.to_lowercase()), "压缩包内有重复文件。");
            ensure!(
                !code_path(&e.path),
                "检测到程序或脚本，未安装。\n{}",
                e.path
            );
            size = size.saturating_add(e.size);
            ensure!(size <= LIMIT, "单包解压上限 3 GB。")
        }
        Ok((src, items))
    }
    fn copy(&mut self, e: &Entry, out: &mut impl Write) -> Result<()> {
        let n = match self {
            Self::Folder(p) => io::copy(&mut File::open(p.join(&e.path))?.take(e.size + 1), out)?,
            Self::Zip(zip) => io::copy(&mut zip.by_index(e.index)?.take(e.size + 1), out)?,
            Self::Seven(exe, path) => {
                let mut proc = cmd(exe)
                    .args(["x", "-so", "-spd", "-p-", "--"])
                    .arg(path)
                    .arg(&e.path)
                    .stdout(Stdio::piped())
                    .spawn()?;
                let result = io::copy(&mut proc.stdout.take().unwrap().take(e.size + 1), out);
                ensure!(proc.wait()?.success(), "无法读取压缩包资源");
                result?
            }
        };
        ensure!(n == e.size, "模组数据长度不符。");
        Ok(())
    }
}
fn group(files: &[String]) -> String {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\\esf(\d{3})(?:[\\_](\d{3})(?:[\\_.]|$))?").unwrap());
    let mut tags = Vec::new();
    let names="通用|隆|卢克|金佰莉|春丽|曼侬|桑吉尔夫|JP|达尔西姆|嘉米|肯|迪杰|莉莉|阿鬼|拉希德|布兰卡|蛛俐|玛丽莎|古烈|爱德|本田|杰米|豪鬼|||沙加特|维加|特瑞|不知火舞|艾莲娜|深红毒蛇|阿历克斯|英格丽德|雅丝米|阿琼";
    for f in files {
        if let Some(c) = RE.captures(f) {
            let i = c[1].parse().unwrap_or(0);
            let name = names.split('|').nth(i).unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let slot = c
                .get(2)
                .and_then(|m| m.as_str().parse::<u32>().ok())
                .unwrap_or(0);
            let label = if (1..100).contains(&slot) {
                format!("{name}  /  服装 {slot:02}")
            } else {
                name.into()
            };
            if !tags.contains(&label) {
                tags.push(label)
            }
            if tags.len() == 3 {
                break;
            }
        }
    }
    if tags.is_empty() {
        "通用".into()
    } else {
        tags.join(" · ")
    }
}
#[cfg(test)]
pub fn import(root: &Path, p: &Path, nexus: u32) -> Result<Vec<String>> {
    import_progress(root, p, nexus, "", &|_, _, _, _| {})
}
// Nexus uses both the historical dash suffix and a space-separated suffix
// ending in the per-file slug. Never infer a mod id from an arbitrary number.
fn modern_name(name: &str) -> Option<(u32, &str, &str)> {
    static NEW: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"(?i)^.+ ([1-9][0-9]{0,9}) ([^ ]+) \d{4}-\d\d-\d\dT\d\d-\d\d(?:-\d\d)?Z ([a-z0-9_-]{5,32})(?: \(\d+\))?\.(zip|rar|7z|pak)$"
    ).unwrap()
    });
    let parts = NEW.captures(name)?;
    Some((
        parts[1].parse().ok()?,
        parts.get(2)?.as_str(),
        parts.get(3)?.as_str(),
    ))
}
pub(crate) fn nexus_metadata(name: &str, known: u32) -> (u32, String) {
    if let Some((id, version, _)) = modern_name(name) {
        return if known == 0 || known == id {
            (id, version.to_string())
        } else {
            (known, String::new())
        };
    }
    static SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)-([1-9]\d{0,7})-(v?\d+(?:[.-]\d+){0,4})-(?:1[6-9]|2\d)\d{8}(?: \(\d+\))?\.(?:zip|rar|7z|pak)$").unwrap()
    });
    let Some(parts) = SUFFIX.captures(name) else {
        return (known, String::new());
    };
    let id = parts[1].parse::<u32>().unwrap_or_default();
    if known > 0 && known != id {
        return (known, String::new());
    }
    (id, parts[2].replace('-', "."))
}
pub fn nexus_matches(name: &str, id: u32, slug: &str, expected: &str) -> bool {
    if id == 0 || crate::transfer::archive_name(name).is_err() {
        return false;
    }
    if let Some((actual, _, key)) = modern_name(name) {
        return id == actual && (slug.is_empty() || slug == key);
    }
    static COPY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" \(\d+\)(\.[^.]+)$").unwrap());
    let normalized = COPY.replace(name, "$1");
    if !expected.is_empty() && crate::transfer::archive_name(expected).is_ok() {
        return normalized.eq_ignore_ascii_case(expected) || name.eq_ignore_ascii_case(expected);
    }
    if !slug.is_empty() {
        return normalized.rsplit_once('.').is_some_and(|(stem, _)| {
            stem.ends_with(&format!(" {slug}")) && stem.contains(&format!(" {id} "))
        });
    }
    let (actual, _) = nexus_metadata(name, 0);
    if actual != 0 {
        actual == id
    } else {
        name.contains(&format!("-{id}-"))
    }
}

// Only reuse a specific Nexus release, never an arbitrary archive for the same mod.
pub fn cached_archive(
    dir: &Path,
    id: u32,
    slug: &str,
    expected: &str,
    bytes: u64,
    kib: u64,
) -> Option<PathBuf> {
    if id == 0 || (bytes == 0 && kib == 0) || linked(dir).ok()? {
        return None;
    }
    let exact = crate::transfer::archive_name(expected).is_ok();
    if !exact && slug.is_empty() {
        return None;
    }
    let mut best = None;
    for e in fs::read_dir(dir).ok()?.flatten() {
        let Some(name) = e.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !nexus_matches(&name, id, slug, expected) {
            continue;
        }
        let unique = modern_name(&name)
            .is_some_and(|(n, _, key)| n == id && key == slug && !slug.is_empty());
        if !unique
            && (!exact
                || !name.eq_ignore_ascii_case(expected)
                || nexus_metadata(&name, 0).0 != id
                || bytes == 0)
        {
            continue;
        }
        let path = e.path();
        if linked(&path).unwrap_or(true) {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let len = meta.len();
        if !meta.is_file() || len == 0 || len > crate::transfer::MAX {
            continue;
        }
        if bytes != 0 {
            if len != bytes {
                continue;
            }
        } else if !unique || name.to_lowercase().ends_with(".pak") || len / 1024 != kib {
            continue;
        }
        if name.eq_ignore_ascii_case(expected) {
            return Some(path);
        }
        if best
            .as_ref()
            .is_none_or(|p: &PathBuf| p.as_os_str().len() > path.as_os_str().len())
        {
            best = Some(path)
        }
    }
    best
}

pub fn import_progress(
    root: &Path,
    p: &Path,
    nexus: u32,
    source_version: &str,
    progress: &Report,
) -> Result<Vec<String>> {
    let name = p.file_name().unwrap_or_default().to_string_lossy();
    let (nexus, guessed) = nexus_metadata(&name, nexus);
    progress("检查压缩包", &name, 0, 0);
    ensure!(
        p.is_absolute() && !p.starts_with(root.join("library")),
        "无效的导入位置。"
    );
    let (mut source, entries) = Source::open(p)?;
    let re = Regex::new(r"(?i)(?:^|\\)natives\\stm\\")?;
    let mut groups: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
    for e in &entries {
        if e.path.to_ascii_lowercase().ends_with(".pak") {
            ensure!(
                !Path::new(&e.path)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("re_chunk_000.pak"),
                "不能导入游戏主包"
            );
            groups.entry(e.path.clone()).or_default().push(e);
        } else if let Some(m) = re.find(&e.path) {
            let prefix = &e.path[..m.start()];
            groups.entry(prefix.to_string()).or_default().push(e)
        }
    }
    ensure!(
        !groups.is_empty() && groups.len() <= 80,
        "未找到 natives\\stm 或 PAK 资源，或分包过多。"
    );
    let temp = tempfile::tempdir_in(root)?;
    let mut ids = Vec::new();
    let meta = Regex::new(r"(?i)\.(txt|ini|jpg|jpeg|png|md|db)$")?;
    let total = groups
        .values()
        .flatten()
        .filter(|e| !meta.is_match(&e.path))
        .map(|e| e.size)
        .sum();
    let mut meter = Meter::new(progress, "解压中", &name, total);
    let pack = Uuid::new_v4().simple().to_string();
    for (prefix, files) in groups {
        let pak = files.len() == 1 && files[0].path == prefix;
        let parent = if pak {
            Path::new(&prefix).parent().unwrap()
        } else {
            Path::new(&prefix)
        };
        let siblings: Vec<_> = entries
            .iter()
            .filter(|e| Path::new(&e.path).parent() == Some(parent))
            .collect();
        let mut info = BTreeMap::new();
        if let Some(ini) = siblings
            .iter()
            .find(|e| e.size < 131072 && e.path.to_lowercase().ends_with("modinfo.ini"))
        {
            let mut raw = Vec::new();
            source.copy(ini, &mut raw)?;
            let text = std::str::from_utf8(&raw)
                .map(str::to_owned)
                .unwrap_or_else(|_| encoding_rs::GBK.decode(&raw).0.into_owned());
            for line in text.trim_start_matches('\u{feff}').lines() {
                if let Some((k, v)) = line.split_once('=') {
                    info.insert(
                        k.trim().to_lowercase(),
                        v.trim().trim_matches('"').to_owned(),
                    );
                }
            }
        }
        let lines = |k: &str| {
            info.get(k)
                .into_iter()
                .flat_map(|s| s.split([';', ',', '|']))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let mut requires = lines("requires");
        requires.extend(lines("addonfor"));
        requires.extend(lines("dependencies"));
        requires.sort();
        requires.dedup();
        let incompatible = lines("incompatible");
        let mut m = Mod {
            pack: pack.clone(),
            origin: name.to_string(),
            variant: prefix.clone(),
            requires,
            incompatible,
            exclusive: info
                .remove("exclusivegroup")
                .or_else(|| info.remove("mutuallyexclusivegroup"))
                .unwrap_or_default(),
            id: Uuid::new_v4().simple().to_string(),
            nexus,
            source_version: source_version.chars().take(80).collect(),
            name: info.remove("name").unwrap_or_default(),
            author: info.remove("author").unwrap_or_default(),
            version: info.remove("version").unwrap_or_default(),
            ..Default::default()
        };
        if m.source_version.is_empty() && m.version.is_empty() {
            m.source_version = guessed.clone();
        }
        if m.name.is_empty() {
            m.name = Path::new(&prefix)
                .file_name()
                .or_else(|| p.file_stem())
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        let dir = temp.path().join(&m.id);
        fs::create_dir(&dir)?;
        for e in files {
            let rel = if pak {
                r"pak\mod.pak"
            } else {
                e.path[prefix.len()..].trim_start_matches('\\')
            };
            if meta.is_match(rel) {
                continue;
            }
            let dest = target(&dir, rel)?;
            fs::create_dir_all(dest.parent().unwrap())?;
            source.copy(e, &mut meter.wrap(&mut File::create_new(&dest)?))?;
            if pak {
                let mut buf = [0u8; 16];
                File::open(&dest)?.read_exact(&mut buf)?;
                let count = u32::from_le_bytes(buf[8..12].try_into()?) as u64;
                ensure!(
                    &buf[..4] == b"KPKA" && buf[4] == 4 && count > 0 && count * 48 + 16 <= e.size,
                    "不是支持的 RE Engine v4 PAK 包。"
                );
            }
            m.files.push(rel.to_owned());
            m.size += e.size;
        }
        ensure!(m.size > 0, "没有可安装的资源");
        m.group = group(&m.files);
        m.stage = m.files.iter().any(|f| {
            f.split('\\')
                .any(|c| c.eq_ignore_ascii_case("stage") || c.eq_ignore_ascii_case("stages"))
        });
        if m.stage {
            m.group = "舞台".into();
        }
        let mut pictures: Vec<_> = siblings
            .iter()
            .filter(|e| {
                e.size < 5_000_000
                    && ["png", "jpg", "jpeg"].contains(
                        &Path::new(&e.path)
                            .extension()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_lowercase()
                            .as_str(),
                    )
            })
            .collect();
        pictures.sort_by_key(|e| {
            !info
                .get("screenshot")
                .is_some_and(|s| e.path.to_lowercase().ends_with(&s.to_lowercase()))
        });
        let mut bytes = 0;
        for pic in pictures.into_iter().take(12) {
            bytes += pic.size;
            if bytes > 24_000_000 {
                break;
            }
            let mut data = Vec::new();
            source.copy(pic, &mut data)?;
            if !data.starts_with(b"\x89PNG\r\n\x1a\n") && !data.starts_with(&[255, 216, 255]) {
                continue;
            }
            let file = if m.photos == 0 {
                "cover".to_owned()
            } else {
                format!("preview-{}", m.photos)
            };
            fs::write(dir.join(file), data)?;
            m.photos += 1;
        }
        save(&dir.join("mod.json"), &m)?;
        ids.push(m.id);
    }
    for id in &ids {
        fs::rename(temp.path().join(id), root.join("library").join(id))?
    }
    Ok(ids)
}
