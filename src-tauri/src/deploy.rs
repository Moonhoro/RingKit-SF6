use super::{
    library::*,
    online,
    transfer::{Meter, Report},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Default)]
pub struct Selection {
    pub id: String,
    #[serde(default)]
    pub extra: bool,
    #[serde(default)]
    pub pins: Vec<String>,
}
pub fn current(mods: &[Mod]) -> Vec<Selection> {
    let mut active = mods.iter().filter(|m| m.on).collect::<Vec<_>>();
    active.sort_by_key(|m| m.priority);
    active
        .into_iter()
        .map(|m| Selection {
            id: m.id.clone(),
            extra: m.extra,
            pins: m.pins.clone(),
        })
        .collect()
}
pub fn slots(g: &Path) -> bool {
    valid(g)
        && [
            "amd_ags_x64_real.dll",
            "amd_ags_x64.dll",
            "reframework/plugins/SF6_CostumeSlotsNative.dll",
        ]
        .iter()
        .all(|s| g.join(s).is_file())
}

fn character(m: &Mod) -> Result<&'static str> {
    let names="|Ryu|Luke|Kimberly|Chun-Li|Manon|Zangief|JP|Dhalsim|Cammy|Ken|Dee Jay|Lily|A.K.I|Rashid|Blanka|Juri|Marisa|Guile|Ed|E. Honda|Jamie|Akuma|||Sagat|M. Bison|Terry|Mai|Elena|C. Viper|Alex|Ingrid|Yasmine|Arjun";
    let re = regex::Regex::new(r"(?i)\\esf(\d{3})\\(\d{3})\\")?;
    let mut slots = HashSet::new();
    for f in &m.files {
        if let Some(c) = re.captures(f) {
            slots.insert((c[1].parse::<usize>()?, c[2].parse::<usize>()?));
        }
    }
    ensure!(
        slots.len() == 1,
        "仅支持包含单个角色和原服装槽的 natives 服装包。"
    );
    let (i, s) = slots.into_iter().next().unwrap();
    names
        .split('|')
        .nth(i)
        .filter(|name| !name.is_empty() && s > 0 && s < 100)
        .context("无法识别原服装槽。")
}
fn prefix(m: &Mod) -> Result<PathBuf> {
    if m.stage {
        return Ok(Path::new("reframework/stage_mods").join(format!("RingKit-{}", m.id)));
    }
    Ok(Path::new("reframework/costume_mods")
        .join(character(m)?)
        .join(format!("RingKit-{}", &m.id)))
}
fn patch(n: u32) -> String {
    format!("re_chunk_000.pak.patch_{n:03}.pak")
}
fn output(m: &Mod, f: &str) -> Result<PathBuf> {
    if m.pak() {
        ensure!(!m.extra && (1..1000).contains(&m.patch), "PAK 编号无效");
        Ok(patch(m.patch).into())
    } else if m.extra {
        Ok(prefix(m)?.join(f))
    } else {
        Ok(f.into())
    }
}
pub fn inspect(mods: &mut [Mod], game: &Path) -> Result<()> {
    for m in mods.iter_mut().filter(|m| m.on) {
        for f in &m.files {
            if !game.join(output(m, f)?).is_file() {
                m.incomplete = true;
                break;
            }
        }
    }
    Ok(())
}
pub fn stamp(g: &Path) -> Result<String> {
    let file = g.join("StreetFighter6.exe").metadata()?;
    let build = fs::read_to_string(g.join("../../appmanifest_1364780.acf")).unwrap_or_default();
    let line = build
        .lines()
        .find(|l| l.trim_start().starts_with("\"buildid\""))
        .unwrap_or("");
    Ok(format!(
        "{}:{}:{line}",
        file.len(),
        file.modified()?.duration_since(UNIX_EPOCH)?.as_nanos()
    ))
}
pub fn changed(root: &Path, g: &Path) -> Result<bool> {
    if !valid(g) {
        return Ok(false);
    }
    let p = root.join("game-build.json");
    let current = stamp(g)?;
    if !p.exists() {
        save(&p, &current)?;
        return Ok(false);
    }
    Ok(read::<String>(&p)? != current)
}

type Files = BTreeMap<PathBuf, PathBuf>;
// Resolve overlaps per resource. First entry wins; its lower layers stay in the library.
fn files(root: &Path, g: &Path, mods: &[Mod]) -> Result<Files> {
    let mut result = BTreeMap::new();
    for m in mods {
        let pins: HashSet<_> = m.pins.iter().map(|p| p.to_lowercase()).collect();
        for f in &m.files {
            let src = target(&m.dir(root), f)?;
            let rel = output(m, f)?;
            let mut path = g.to_owned();
            for c in rel.components() {
                path.push(c);
                ensure!(!linked(&path)?, "部署路径包含链接：{}", path.display());
            }
            let dest = g.join(rel.to_string_lossy().to_lowercase());
            if pins.contains(&f.to_lowercase()) {
                result.insert(dest, src);
            } else {
                result.entry(dest).or_insert(src);
            }
        }
    }
    Ok(result)
}
struct Change {
    dest: PathBuf,
    new: Option<tempfile::NamedTempFile>,
    old: bool,
}
// Stage everything before changing the game. Keep old files beside their destinations
// so either move is atomic even when the library is on another volume.
fn commit(changes: Vec<Change>) -> Result<()> {
    let mut undo = Vec::new();
    let result = (|| -> Result<()> {
        for c in changes {
            let backup = if c.old {
                let f = tempfile::NamedTempFile::new_in(c.dest.parent().unwrap())?.into_temp_path();
                fs::rename(&c.dest, &f)?;
                Some(f)
            } else {
                None
            };
            undo.push((c.dest.clone(), backup, false));
            if let Some(file) = c.new {
                file.persist_noclobber(&c.dest)?;
                undo.last_mut().unwrap().2 = true;
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let mut failed = Vec::new();
        for (p, backup, written) in undo.into_iter().rev() {
            if written && fs::remove_file(&p).is_err() {
                failed.push(p.display().to_string());
            }
            if let Some(old) = backup {
                if let Err(e) = old.persist_noclobber(&p) {
                    let path = e.path.to_path_buf();
                    let _ = e.path.keep();
                    failed.push(path.display().to_string());
                }
            }
        }
        ensure!(failed.is_empty(), "回滚受阻，请检查：{}", failed.join("，"));
    }
    result
}

const LAST_SETUP: &str = "last-mod-setup.json";
#[derive(Serialize, Deserialize)]
struct Setup {
    game: PathBuf,
    plan: Vec<Selection>,
    loader: Option<bool>,
}
fn last_setup(root: &Path, g: &Path) -> Result<Option<Setup>> {
    let path = root.join(LAST_SETUP);
    if path.try_exists()? {
        let saved: Setup = read(&path).context("上次模组配置无法读取，请从配置快照恢复。")?;
        return Ok((saved.game == g && !saved.plan.is_empty()).then_some(saved));
    }
    // Legacy builds stored the outgoing combination as their most recent snapshot.
    Ok(history(root)?
        .into_iter()
        .next()
        .filter(|h| !h.plan.is_empty())
        .map(|h| Setup {
            game: g.into(),
            plan: h.plan,
            loader: None,
        }))
}
pub fn last_count(root: &Path, g: &Path) -> usize {
    last_setup(root, g)
        .ok()
        .flatten()
        .map_or(0, |saved| saved.plan.len())
}
pub fn switch_back(root: &Path, g: &Path, report: &Report) -> Result<usize> {
    let saved = last_setup(root, g)?.context("当前游戏目录没有可恢复的模组配置。")?;
    let count = saved.plan.len();
    apply_plan(root, g, saved.plan, report, Mode::Modded(saved.loader))?;
    Ok(count)
}
#[derive(Clone, Copy)]
enum Mode {
    Edit,
    Original(bool),
    Modded(Option<bool>),
}
pub fn apply(root: &Path, g: &Path, plan: Vec<Selection>, report: &Report) -> Result<()> {
    apply_plan(root, g, plan, report, Mode::Edit).map(|_| ())
}

pub fn restore(root: &Path, g: &Path) -> Result<serde_json::Value> {
    let loader = online::owned(root, g);
    let disabled = apply_plan(root, g, vec![], &|_, _, _, _| {}, Mode::Original(loader))?;
    let mut external = vec![];
    if g.join("dinput8.dll").is_file() {
        external.push("dinput8.dll");
    }
    if slots(g) {
        external.push("Slots Loader");
    }
    Ok(serde_json::json!({"disabled":disabled,"loader":loader,"external":external}))
}

fn apply_plan(
    root: &Path,
    g: &Path,
    plan: Vec<Selection>,
    report: &Report,
    mode: Mode,
) -> Result<usize> {
    idle(g)?;
    let mut all = Mod::list(root)?;
    all.sort_by_key(|m| m.priority);
    let old: Vec<_> = all.iter().filter(|m| m.on).cloned().collect();
    if matches!(mode, Mode::Modded(_)) {
        ensure!(old.is_empty(), "已有模组启用，请先检查当前配置。");
        ensure!(
            plan.iter().all(|p| all.iter().any(|m| m.id == p.id)),
            "上次配置中的模组已移除，请先到回收站还原，或在「维护与恢复」选择其他快照。"
        );
    }
    let mut needs_loader = false;
    for m in &old {
        ensure!(
            read::<Receipt>(&m.receipt(root))?.game == g,
            "已启用的模组属于另一个游戏目录。"
        );
    }
    let mut seen = HashSet::new();
    let mut new = Vec::new();
    for (i, choice) in plan.iter().enumerate() {
        ensure!(seen.insert(&choice.id), "预设中有重复模组。");
        let mut m = all
            .iter()
            .find(|m| m.id == choice.id)
            .context("预设中的模组已移除，请重新保存。")?
            .clone();
        if choice.extra {
            ensure!(!m.pak() && (m.extra || slots(g)), "请先配置 Slots Loader");
            if !m.stage {
                character(&m)?;
            }
        } else if !m.pak() && (!m.on || m.extra) {
            needs_loader = true;
        }
        m.pins = choice.pins.clone();
        m.extra = choice.extra;
        m.priority = (i + 1) as u32;
        new.push(m);
    }
    validate(&new)?;
    let reinstall = match mode {
        Mode::Modded(owned) => owned.unwrap_or(needs_loader) && !online::ready(g),
        _ => false,
    };
    ensure!(
        !needs_loader || reinstall || online::ready(g),
        "请先在设置中配置 REFramework 加载器。"
    );
    let previous: HashSet<_> = old.iter().filter(|m| m.pak()).map(|m| m.patch).collect();
    if !previous.is_empty() || new.iter().any(Mod::pak) {
        let re = regex::Regex::new(r"(?i)^re_chunk_000\.pak\.patch_(\d{3})\.pak$")?;
        let mut external = 0;
        for entry in fs::read_dir(g)? {
            let name = entry?.file_name();
            if let Some(c) = re.captures(&name.to_string_lossy()) {
                let n = c[1].parse::<u32>()?;
                if !previous.contains(&n) {
                    external = external.max(n)
                }
            }
        }
        let mut index = previous.iter().min().map_or(external, |n| n - 1);
        for m in new.iter_mut().rev().filter(|m| m.pak()) {
            index += 1;
            ensure!(index <= 999, "PAK 编号已满。");
            m.patch = index;
        }
        ensure!(
            previous.is_empty() || external <= index || index >= *previous.iter().max().unwrap(),
            "其他组件在此之后创建了补丁。请先用对应组件清理这些补丁，避免编号断档。"
        );
    }
    let before = files(root, g, &old)?;
    let after = files(root, g, &new)?;
    let mut pending = Vec::new();
    let mut total = 0;
    for dest in before
        .keys()
        .chain(after.keys().filter(|d| !before.contains_key(*d)))
    {
        let exists = dest.try_exists()?;
        let src = after.get(dest);
        if exists {
            let old_file = before
                .get(dest)
                .with_context(|| format!("已有外部文件，未覆盖：{}", dest.display()))?;
            if Some(old_file) == src {
                continue;
            }
            ensure!(
                same(dest, old_file)?,
                "文件被其他程序修改，已保留：{}",
                dest.display()
            );
        } else if src.is_none() {
            continue;
        }
        if let Some(src) = src {
            total += src.metadata().context("库中缺少资源，请重新导入")?.len();
        }
        pending.push((dest, src, exists));
    }
    let mut meter = Meter::new(
        report,
        "安装中",
        new.first().map_or("更新部署", |m| &m.name),
        total,
    );
    let mut changes = vec![];
    for (dest, src, exists) in pending {
        let staged = if let Some(src) = src {
            let parent = dest.parent().unwrap();
            fs::create_dir_all(parent)?;
            let mut file = tempfile::NamedTempFile::new_in(parent)?;
            io::copy(
                &mut fs::File::open(src)?,
                &mut meter.wrap(file.as_file_mut()),
            )?;
            file.as_file().sync_all()?;
            Some(file)
        } else {
            None
        };
        changes.push(Change {
            dest: dest.clone(),
            new: staged,
            old: exists,
        });
    }
    for m in all.iter().filter(|m| m.on || seen.contains(&m.id)) {
        let dest = m.receipt(root);
        let staged = if let Some(active) = new.iter().find(|n| n.id == m.id) {
            let mut file = tempfile::NamedTempFile::new_in(m.dir(root))?;
            let receipt = Receipt {
                game: g.into(),
                complete: true,
                priority: active.priority,
                extra: active.extra,
                patch: active.patch,
                pins: active.pins.clone(),
            };
            serde_json::to_writer(&mut file, &receipt)?;
            file.as_file().sync_all()?;
            Some(file)
        } else {
            None
        };
        changes.push(Change {
            dest,
            new: staged,
            old: m.on,
        });
    }
    let was = current(&old);
    if let Mode::Original(loader) = mode {
        if !was.is_empty() {
            let dest = root.join(LAST_SETUP);
            let mut file = tempfile::NamedTempFile::new_in(root)?;
            serde_json::to_writer(
                &mut file,
                &Setup {
                    game: g.into(),
                    plan: was.clone(),
                    loader: Some(loader),
                },
            )?;
            file.as_file().sync_all()?;
            changes.push(Change {
                old: dest.try_exists()?,
                dest,
                new: Some(file),
            });
        }
    }
    if was != plan {
        let mut history = history(root)?;
        history.insert(
            0,
            Snapshot {
                time: std::time::SystemTime::now()
                    .duration_since(UNIX_EPOCH)?
                    .as_millis() as u64,
                plan: was,
            },
        );
        history.truncate(30);
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer(&mut file, &history)?;
        file.as_file().sync_all()?;
        let dest = root.join("history.json");
        changes.push(Change {
            old: dest.try_exists()?,
            dest,
            new: Some(file),
        });
    }
    // Keep loader, game files, receipts and snapshot in one rollback set.
    if reinstall {
        for (dest, file) in online::stage_cached_loader(root, g)? {
            changes.push(Change {
                dest,
                new: Some(file),
                old: false,
            });
        }
    }
    if let Mode::Original(true) = mode {
        for dest in online::loader_removals(root, g)? {
            changes.push(Change {
                dest,
                new: None,
                old: true,
            });
        }
    }
    let dest = root.join("game-build.json");
    let mut build = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer(&mut build, &stamp(g)?)?;
    build.as_file().sync_all()?;
    changes.push(Change {
        old: dest.try_exists()?,
        dest,
        new: Some(build),
    });
    idle(g)?;
    commit(changes)?;
    for m in old
        .iter()
        .filter(|m| m.extra && !new.iter().any(|x| x.id == m.id && x.extra))
    {
        let base = g.join(prefix(m)?);
        for f in &m.files {
            let p = base.join(f);
            for dir in p.ancestors().skip(1).take_while(|d| d.starts_with(&base)) {
                let _ = fs::remove_dir(dir);
            }
        }
    }
    Ok(old.len())
}

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub time: u64,
    pub plan: Vec<Selection>,
}
pub fn history(root: &Path) -> Result<Vec<Snapshot>> {
    let p = root.join("history.json");
    if p.try_exists()? {
        read(&p)
    } else {
        Ok(vec![])
    }
}
pub fn validate(mods: &[Mod]) -> Result<()> {
    let mut pinned = HashSet::new();
    let mut exclusive = HashSet::new();
    for m in mods {
        let matches = |s: &str| {
            mods.iter().any(|o| {
                o.id != m.id
                    && (o.name.trim().to_lowercase() == s.trim().to_lowercase()
                        || (o.nexus > 0 && s == format!("#{}", o.nexus)))
            })
        };
        for s in &m.requires {
            ensure!(matches(s), "「{}」需要先启用「{}」。", m.name, s);
        }
        for s in &m.incompatible {
            ensure!(!matches(s), "「{}」不能和「{}」同时启用。", m.name, s);
        }
        if !m.exclusive.is_empty() {
            ensure!(
                exclusive.insert(m.exclusive.to_lowercase()),
                "「{}」仅可选择一项。",
                m.exclusive
            );
        }
        let all: HashSet<_> = m.files.iter().map(|s| s.to_lowercase()).collect();
        for pin in &m.pins {
            ensure!(
                !m.pak()
                    && !m.extra
                    && all.contains(&pin.to_lowercase())
                    && pinned.insert(pin.to_lowercase()),
                "文件覆盖规则重复或无效：{pin}"
            );
        }
    }
    Ok(())
}

pub fn audit(root: &Path, g: &Path) -> Result<serde_json::Value> {
    ensure!(valid(g), "请先选择游戏目录");
    let mut mods = Mod::list(root)?;
    mods.retain(|m| m.on);
    mods.sort_by_key(|m| m.priority);
    let mut issues = vec![];
    if let Err(e) = validate(&mods) {
        issues.push(e.to_string())
    }
    if mods.iter().any(|m| m.extra) && !slots(g) {
        issues.push("未检测到 Slots Loader".into())
    }
    if mods.iter().any(|m| !m.pak() && !m.extra) && !online::ready(g) {
        issues.push("散装资源加载器未就绪".into())
    }
    let deployed = files(root, g, &mods)?;
    let total = deployed.len();
    let mut count = 0;
    for (dest, src) in deployed {
        let reason = if !src.is_file() {
            "库中缺失"
        } else if !dest.is_file() {
            "尚未部署"
        } else if !same(&dest, &src)? {
            "外部改动"
        } else {
            continue;
        };
        count += 1;
        if count <= 20 {
            issues.push(format!("{reason}：{}", dest.strip_prefix(g)?.display()))
        }
    }
    Ok(
        serde_json::json!({"issues":issues,"count":count,"total":total,"changed":changed(root,g)?,"opaque":mods.iter().filter(|m|m.pak()).count()}),
    )
}
