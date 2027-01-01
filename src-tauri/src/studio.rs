use crate::{
    deploy,
    library::*,
    transfer::{Meter, Report},
    *,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io,
};
use uuid::Uuid;

// Recipes are standalone resource sets. Nothing is written to the game until enabled.
pub fn recipe(root: &Path, args: &Value, progress: &Report) -> Result<String> {
    let name = args["name"].as_str().unwrap_or_default().trim();
    ensure!(
        !name.is_empty() && name.chars().count() <= 90,
        "请填写搭配名。"
    );
    let sources: BTreeMap<String, Vec<String>> = serde_json::from_value(args["sources"].clone())?;
    let mut result = Mod {
        id: Uuid::new_v4().simple().to_string(),
        name: name.into(),
        recipe: true,
        author: "我的搭配".into(),
        ..Default::default()
    };
    let mut seen = HashSet::new();
    let mut copies = vec![];
    let mut models = HashSet::new();
    let mut fighters = HashSet::new();
    let mut cover = None;
    let mut requires = Vec::new();
    let mut names = HashSet::new();
    let re = regex::Regex::new(r"(?i)\\esf(\d{3})[\\_](\d{3})(?:[\\_.]|$)")?;
    for (id, files) in sources {
        let m = Mod::load(root, &id)?;
        ensure!(!m.pak() && !m.stage, "不支持混合 PAK 或舞台。");
        let valid: HashSet<_> = m.files.iter().collect();
        if !files.is_empty() {
            if result.group.is_empty() {
                result.group = m.group.clone()
            }
            names.insert(m.name.to_lowercase());
            if m.nexus > 0 {
                names.insert(format!("#{}", m.nexus));
            }
            requires.extend(m.requires.clone());
            if cover.is_none() && m.dir(root).join("cover").is_file() {
                cover = Some(m.dir(root).join("cover"))
            }
        }
        for f in files {
            ensure!(
                valid.contains(&f) && seen.insert(f.to_lowercase()),
                "来源不明或重复的资源。"
            );
            if let Some(c) = re.captures(&f) {
                fighters.insert(c[1].to_string());
                // 000 supplies shared body textures, not an additional costume.
                if &c[2] != "000" || preview::is_mesh(&f) {
                    models.insert(c[2].to_string());
                }
            }
            let src = target(&m.dir(root), &f)?;
            result.size = result
                .size
                .checked_add(src.metadata()?.len())
                .context("容量异常")?;
            copies.push((src, f));
        }
    }
    ensure!(
        result.size > 0 && result.size <= 3 * 1024 * 1024 * 1024,
        "搭配为空或超过 3 GB。"
    );
    ensure!(
        fighters.len() <= 1 && models.len() <= 1,
        "不可直接合并不同角色或原槽位的模型。"
    );
    result.requires = requires
        .into_iter()
        .filter(|s| !names.contains(&s.to_lowercase()))
        .collect();
    result.requires.sort();
    result.requires.dedup();
    let tmp = tempfile::tempdir_in(root)?;
    let d = tmp.path().join(&result.id);
    let mut meter = Meter::new(progress, "合成搭配", name, result.size);
    for (src, f) in copies {
        let dest = target(&d, &f)?;
        fs::create_dir_all(dest.parent().unwrap())?;
        io::copy(
            &mut File::open(src)?,
            &mut meter.wrap(&mut File::create_new(dest)?),
        )?;
        result.files.push(f)
    }
    let meshes: Vec<_> = result
        .files
        .iter()
        .filter(|f| preview::is_mesh(f))
        .map(|f| d.join(f))
        .collect();
    let textures: Vec<_> = result
        .files
        .iter()
        .filter(|f| material::albedo(f))
        .take(32)
        .map(|f| d.join(f))
        .collect();
    if let Ok(png) = preview::cover(&meshes, &textures) {
        fs::write(d.join("cover"), png)?;
        result.photos = 1;
        if let Some(pic) = cover {
            fs::copy(pic, d.join("preview-1"))?;
            result.photos = 2;
        }
    } else if let Some(pic) = cover {
        fs::copy(pic, d.join("cover"))?;
        result.photos = 1
    }
    save(&d.join("mod.json"), &result)?;
    fs::rename(d, result.dir(root))?;
    Ok(result.id)
}
pub fn gallery(root: &Path, id: &str, index: u32) -> Result<Value> {
    let m = Mod::load(root, id)?;
    ensure!(index < m.photos && index < 12, "图片不存在");
    if index == 0 {
        return Ok(json!(m.cover));
    }
    let path = m.dir(root).join(format!("preview-{index}"));
    ensure!(
        !linked(&path)? && path.metadata()?.len() <= 5_000_000,
        "图片无效"
    );
    let data = fs::read(path)?;
    let mime = if data.starts_with(b"\x89PNG") {
        "png"
    } else {
        "jpeg"
    };
    Ok(json!(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(data)
    )))
}
pub fn remove(root: &Path, ids: Vec<String>) -> Result<()> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for id in ids {
        let m = Mod::load(root, &id)?;
        ensure!(!m.on && seen.insert(id), "含正在使用或重复的模组。");
        items.push(m);
    }
    for m in items {
        m.remove(root)?
    }
    Ok(())
}
pub fn trash(root: &Path, game: &Path, id: &str, deactivate: bool, report: &Report) -> Result<()> {
    let m = Mod::load(root, id)?;
    if !m.on {
        return m.remove(root);
    }
    ensure!(deactivate, "模组已启用，请重新确认删除。");
    let bin = root.join("removed");
    fs::create_dir_all(&bin)?;
    ensure!(
        !linked(&bin)? && !bin.join(id).try_exists()?,
        "回收站不可用"
    );
    let plan = deploy::current(&Mod::list(root)?)
        .into_iter()
        .filter(|x| x.id != id)
        .collect();
    // Reuse deployment's dependency, game-running and external-file checks.
    deploy::apply(root, game, plan, report)?;
    m.remove(root)
        .context("已停用，未能移入回收站。请重试删除。")
}
fn trash_item(root: &Path, id: &str) -> Result<(PathBuf, Mod)> {
    ensure!(id.len() == 32 && Uuid::parse_str(id).is_ok(), "无效编号");
    let bin = root.join("removed");
    let from = bin.join(id);
    ensure!(
        !linked(&bin)?
            && !linked(&from)?
            && from.is_dir()
            && !linked(&from.join("mod.json"))?
            && !from.join("active.json").try_exists()?
            && !root.join("library").join(id).try_exists()?,
        "回收记录已失效。"
    );
    let m: Mod = read(&from.join("mod.json"))?;
    ensure!(m.id == id, "回收记录与目录不符");
    Ok((from, m))
}
pub fn undo_remove(root: &Path, id: &str) -> Result<()> {
    let (from, m) = trash_item(root, id)?;
    fs::rename(from, m.dir(root))?;
    Ok(())
}
pub fn purge(root: &Path, ids: Vec<String>) -> Result<()> {
    ensure!(!ids.is_empty(), "没有选中模组");
    let mut checked = HashSet::new();
    for id in ids {
        let (dir, m) = trash_item(root, &id)?;
        let allowed: HashSet<PathBuf> = m
            .files
            .iter()
            .map(|p| dir.join(p))
            .chain([dir.join("cover"), dir.join("mod.json")])
            .chain((1..12).map(|n| dir.join(format!("preview-{n}"))))
            .collect();
        for entry in walkdir::WalkDir::new(&dir).follow_links(false) {
            let entry = entry?;
            ensure!(
                !linked(entry.path())?
                    && (entry.file_type().is_dir() || allowed.contains(entry.path())),
                "回收目录中有其他文件或链接，已保留：{}",
                entry.path().display()
            );
        }
        checked.insert(dir);
    }
    for dir in checked {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

// Limit archive management to identifiable Nexus downloads in the configured
// directory. Never accept a parent path from a task or from the UI.
fn archive_info(dest: &Path, name: &str) -> Result<Value> {
    transfer::archive_name(name)?;
    let (id, _) = nexus_metadata(name, 0);
    ensure!(id > 0, "不是可识别的 N 网安装包");
    let path = dest.join(name);
    ensure!(path.is_file() && !linked(&path)?, "文件不存在或是链接");
    let meta = path.metadata()?;
    Ok(
        json!({"name":name,"nexus":id,"size":meta.len(),"modified":meta.modified()?.duration_since(UNIX_EPOCH)?.as_nanos().to_string()}),
    )
}
pub fn archives(root: &Path, game: &Path, dest: &Path, remove: Option<&Value>) -> Result<Value> {
    ensure!(
        dest.is_absolute() && dest.is_dir() && !linked(dest)?,
        "请检查下载目录"
    );
    let resolved = dest.canonicalize()?;
    let data = root.canonicalize()?;
    ensure!(
        (!resolved.starts_with(&data) || resolved == data.join("downloads"))
            && (!valid(game) || !resolved.starts_with(game.canonicalize()?)),
        "此目录不能清理安装包"
    );
    if let Some(item) = remove {
        let name = item["name"].as_str().context("未选择安装包")?;
        ensure!(
            archive_info(dest, name)? == *item,
            "文件已变化，请刷新后重试。"
        );
        fs::remove_file(dest.join(name))?;
    }
    let mut items = vec![];
    for entry in fs::read_dir(dest)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            if let Ok(info) = archive_info(dest, name) {
                items.push(info)
            }
        }
    }
    Ok(json!(items))
}
pub fn removed(root: &Path) -> Result<Vec<Value>> {
    let mut items = vec![];
    let bin = root.join("removed");
    if bin.is_dir() && !linked(&bin)? {
        for entry in fs::read_dir(bin)? {
            let path = entry?.path();
            if linked(&path)? {
                continue;
            }
            if let Some((_, m)) = path
                .file_name()
                .and_then(|x| x.to_str())
                .and_then(|id| trash_item(root, id).ok())
            {
                items.push(json!({"name":m.name,"id":m.id,"size":m.size}))
            }
        }
    }
    Ok(items)
}
pub fn space(root: &Path, dest: &Path) -> Result<Value> {
    let mods = Mod::list(root)?;
    let mut archives = 0;
    if dest.is_dir() {
        for e in fs::read_dir(dest)?.flatten() {
            if e.path().is_file()
                && transfer::archive_name(&e.file_name().to_string_lossy()).is_ok()
            {
                archives += e.metadata()?.len()
            }
        }
    }
    let mut duplicates = Vec::new();
    let mut indexed = BTreeMap::<(u64, Vec<String>), Vec<&Mod>>::new();
    for m in &mods {
        let mut paths = m.files.iter().map(|s| s.to_lowercase()).collect::<Vec<_>>();
        paths.sort();
        let candidates = indexed.entry((m.size, paths)).or_default();
        let mut found = false;
        for other in candidates.iter() {
            let mut equal = true;
            for f in &m.files {
                if !same(&target(&m.dir(root), f)?, &target(&other.dir(root), f)?)? {
                    equal = false;
                    break;
                }
            }
            if equal {
                duplicates.push(json!([other.id, m.id]));
                found = true;
                break;
            }
        }
        if !found {
            candidates.push(m)
        }
    }
    Ok(json!({"archives":archives,"duplicates":duplicates}))
}

pub fn migrate(root: &Path, progress: &Report) -> Result<Value> {
    let Some(base) = rfd::FileDialog::new()
        .set_title("选择 Fluffy 的 Games / SF6 / Mods 目录")
        .pick_folder()
    else {
        return Ok(json!({"ids":[],"errors":[]}));
    };
    ensure!(
        !valid(&base) && !base.starts_with(root),
        "请选择外部 Fluffy 模组目录。"
    );
    let mut ids = vec![];
    let mut errors = vec![];
    for entry in fs::read_dir(&base)? {
        let e = entry?;
        let p = e.path();
        if linked(&p)?
            || (!p.is_dir() && transfer::archive_name(&e.file_name().to_string_lossy()).is_err())
        {
            continue;
        }
        match import_progress(root, &p, 0, "", progress) {
            Ok(batch) => ids.extend(batch),
            Err(e) => errors.push(format!("{}：{e}", p.file_name().unwrap().to_string_lossy())),
        }
    }
    Ok(json!({"ids":ids,"errors":errors}))
}
pub fn replace(root: &Path, g: &Path, old: &str, new: &str, report: &Report) -> Result<()> {
    let mods = Mod::list(root)?;
    let a = Mod::load(root, old)?;
    let b = Mod::load(root, new)?;
    ensure!(
        a.nexus > 0 && a.nexus == b.nexus && !b.on && b.pak() == a.pak() && b.group == a.group,
        "新版来源、类型或槽位不同，请手动确认。"
    );
    if !a.on {
        return Ok(());
    }
    let mut plan = deploy::current(&mods);
    let choice = plan
        .iter_mut()
        .find(|c| c.id == old)
        .context("原模组状态变化")?;
    let existing: HashSet<_> = a.files.iter().map(|s| s.to_lowercase()).collect();
    if !a.extra && !a.pak() {
        let others: HashSet<_> = mods
            .iter()
            .filter(|m| m.id != old && m.on && !m.extra && !m.pak())
            .flat_map(|m| m.files.iter().map(|s| s.to_lowercase()))
            .collect();
        ensure!(
            !b.files.iter().any(
                |f| !existing.contains(&f.to_lowercase()) && others.contains(&f.to_lowercase())
            ),
            "新版新增文件冲突，请手动选择覆盖关系。"
        );
    }
    choice.id = new.to_owned();
    choice
        .pins
        .retain(|p| b.files.iter().any(|f| p.eq_ignore_ascii_case(f)));
    deploy::apply(root, g, plan, report)
}

pub fn export(root: &Path, id: &str, dest: &Path, report: &Report) -> Result<()> {
    let m = Mod::load(root, id)?;
    ensure!(!m.stage && !m.pak(), "仅支持散装服装资源");
    ensure!(
        dest.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            && !dest.exists(),
        "请选择新的 ZIP 文件名"
    );
    let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().context("请选择保存位置")?)?;
    let mut z = zip::ZipWriter::new(tmp.as_file_mut());
    let mut meter = Meter::new(report, "导出资源", &m.name, m.size);
    for f in &m.files {
        let src = target(&m.dir(root), f)?;
        z.start_file(
            f.replace('\\', "/"),
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )?;
        io::copy(&mut File::open(src)?, &mut meter.wrap(&mut z))?;
    }
    z.finish()?.sync_all()?;
    tmp.persist_noclobber(dest)?;
    Ok(())
}
