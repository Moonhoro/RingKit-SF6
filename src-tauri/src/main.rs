#![windows_subsystem = "windows"]
mod deploy;
mod handoff;
mod languages;
mod library;
mod material;
mod nexus;
mod online;
mod preview;
mod resume;
mod sso;
mod studio;
#[cfg(test)]
mod tests;
mod transfer;
mod updater;

use anyhow::{bail, ensure, Context, Result};
use library::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::Mutex,
    time::UNIX_EPOCH,
};
use tauri::Manager;
use windows_sys::Win32::UI::Shell::ShellExecuteW;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
static BACKGROUND: AtomicBool = AtomicBool::new(false);
static DOWNLOAD: AtomicU64 = AtomicU64::new(0);
struct Active;
impl Drop for Active {
    fn drop(&mut self) {
        DOWNLOAD.store(0, Ordering::SeqCst);
    }
}
static LOCK: Mutex<()> = Mutex::new(());
fn root() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .unwrap()
        .join("RingKit.data"))
}
fn init(root: &Path) -> Result<()> {
    for d in ["library", "loader", "downloads"] {
        fs::create_dir_all(root.join(d))?
    }
    Ok(())
}
fn location(root: &Path, file: &str, default: impl FnOnce() -> PathBuf) -> Result<PathBuf> {
    let p = root.join(file);
    if p.exists() {
        read(&p)
    } else {
        let value = default();
        save(&p, &value)?;
        Ok(value)
    }
}
fn open(target: &str) -> Result<()> {
    let w: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let ok = unsafe { ShellExecuteW(null_mut(), null(), w.as_ptr(), null(), null(), 1) };
    ensure!(ok as isize > 32, "无法打开，请检查默认浏览器或 Steam。");
    Ok(())
}
fn saved_import(
    root: &Path,
    path: &Path,
    id: u32,
    version: &str,
    report: &transfer::Report,
) -> Result<Value> {
    let saved = path.file_name().context("文件名无效")?.to_string_lossy();
    Ok(match import_progress(root, path, id, version, report) {
        Ok(ids) => json!({"ids":ids,"errors":[],"path":path,"saved":saved}),
        Err(e) => json!({"ids":[],"errors":[format!("{e:#}")],"path":path,"saved":saved}),
    })
}
fn request(root: &Path, op: &str, v: Value, main: Option<&tauri::WebviewWindow>) -> Result<Value> {
    let task = v["task"].as_u64().unwrap_or_default();
    if op == "background" {
        BACKGROUND.store(v["active"] == true, Ordering::SeqCst);
        return Ok(Value::Null);
    }
    if op == "confirm" {
        let w = main
            .context("需要主窗口")?
            .app_handle()
            .get_webview_window(&format!("nexus-{task}"))
            .context("窗口已关闭")?;
        w.show()?;
        w.unminimize()?;
        w.set_focus()?;
        return Ok(Value::Null);
    }
    let report = |phase: &str, name: &str, done: u64, total: u64| {
        if let Some(w) = main {
            transfer::emit(w, task, phase, name, done, total)
        }
    };
    if op == "appCheck" {
        return updater::check();
    }
    if op == "rate" {
        resume::rate(v["limit"].as_u64().unwrap_or_default());
        return Ok(Value::Null);
    }
    if matches!(op, "pause" | "cancel") {
        if let Some(state) = resume::control(task) {
            if op == "pause" {
                state.pause.store(true, Ordering::Release)
            } else {
                state.stop.store(true, Ordering::Release)
            }
            return Ok(Value::Null);
        }
    }
    if op == "cancel" {
        if task > 0 && DOWNLOAD.load(Ordering::SeqCst) == task {
            transfer::STOP.store(true, Ordering::SeqCst);
        }
        return Ok(Value::Null);
    }

    let text = |k: &str| v[k].as_str().unwrap_or("");
    let n = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
    let id = n("nexus");
    let mode = sso::mode();
    if op == "ssoCancel" {
        sso::cancel();
        return Ok(Value::Null);
    }
    if op == "sso" {
        return sso::login(root);
    }
    if matches!(op, "nexusLogin" | "token") || (op == "web" && text("target") == "token") {
        ensure!(mode == "testing", "个人密钥仅限自用测试版。");
    }
    if mode == "local"
        && matches!(
            op,
            "account"
                | "adult"
                | "details"
                | "description"
                | "files"
                | "updates"
                | "search"
                | "download"
        )
    {
        bail!("本地版未连接 N 网，请在官网选择文件后导入。");
    }
    if op == "nexusLogin" {
        nexus::signin(main.context("需要窗口")?)?;
        return Ok(Value::Null);
    }
    if matches!(op, "account" | "token" | "disconnect" | "adult") {
        let result = nexus::account(root, op, &v)?;
        if matches!(op, "token" | "disconnect") {
            if let Some(w) = main.and_then(|m| m.app_handle().get_webview_window("nexus-login")) {
                let _ = w.close();
            }
        }
        return Ok(result);
    }
    if op == "details" {
        return online::details(id, &nexus::access(root));
    }
    if op == "updates" {
        return online::updates(
            serde_json::from_value(v["ids"].clone())?,
            &nexus::access(root),
        );
    }
    if op == "description" {
        return online::description(id, &nexus::access(root));
    }
    if op == "translate" {
        let provider = v["provider"].as_str().unwrap_or("memory");
        return languages::translate(root, provider, text("summary"));
    }
    if op == "translation_config" {
        return languages::config(root);
    }
    if op == "translation_key" {
        ensure!(v["key"].is_string(), "请检查密钥");
        return languages::configure(root, text("provider"), text("key"), text("region"));
    }
    if op == "search" {
        return online::discover(
            text("q"),
            v["popular"] == true,
            n("page"),
            v["home"] == true,
            text("sort"),
            text("category"),
            &nexus::access(root),
        );
    }
    if op == "files" {
        return online::files(root, id);
    }
    if op == "web" {
        let url = match text("target") {
            "token" => nexus::PORTAL.to_owned(),
            "github" => "https://github.com/praydog/REFramework-nightly/releases".into(),
            "slots" => {
                "https://github.com/ZZtaii/slotsloader-manager/releases/tag/manager-v1.8".into()
            }
            "suite" => "https://github.com/Wael3rd/SF6-ModSuite/releases".into(),
            "palette" => "https://colorsync-sf6.pages.dev/".into(),
            "listing" => "https://www.nexusmods.com/games/streetfighter6/mods".into(),
            "details" => format!("https://www.nexusmods.com/streetfighter6/mods/{id}"),
            _ => transfer::files_url(id, n("file")),
        };
        open(&url)?;
        return Ok(Value::Null);
    }
    let _guard = LOCK.lock().map_err(|_| anyhow::anyhow!("请重启工具。"))?;
    if op == "appInstall" {
        ensure!(
            !resume::running()
                && DOWNLOAD.load(Ordering::Acquire) == 0
                && !BACKGROUND.load(Ordering::Acquire),
            "请先等待下载和安装结束。"
        );
        updater::install(text("version"), &report)?;
        return Ok(Value::Null);
    }
    if matches!(op, "pause" | "resume") {
        ensure!(
            task > 0 && DOWNLOAD.load(Ordering::Acquire) == task,
            "任务已结束"
        );
        let pause = op == "pause";
        transfer::control(main.context("需要窗口")?, task, pause)?;
        resume::PAUSE.store(pause, Ordering::Release);
        return Ok(Value::Null);
    }
    if op == "outfitScene" {
        return preview::interactive(
            root,
            serde_json::from_value(v["items"].clone())?,
            serde_json::from_value(v["maps"].clone())?,
        );
    }
    if op == "meshPreview" {
        return Ok(json!(preview::preview(
            root,
            serde_json::from_value(v["items"].clone())?,
            n("angle")
        )?));
    }
    if op == "inbox" {
        let msg = handoff::inbox(root)?;
        if !msg.is_null() {
            if let Some(w) = main {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }
        return Ok(msg);
    }
    if op == "nxm" {
        ensure!(
            mode != "local" || v["enable"] != true,
            "本地版不支持 NXM 授权。"
        );
        handoff::register(v["enable"] == true)?;
        return Ok(Value::Null);
    }
    if matches!(op, "profileIn" | "profileOut" | "shortcut") {
        return handoff::profile(root, op, &v);
    }
    let game = location(root, "game.json", detect)?;
    let downloads = location(root, "folder.json", || {
        dirs::download_dir().unwrap_or_else(|| root.join("downloads"))
    })?;
    let token = nexus::keypath(root);
    let default_dest = location(root, "destination.json", || root.join("downloads"))?;
    if op == "archives" {
        return studio::archives(root, &game, &default_dest, None);
    }
    if op == "deleteArchive" {
        ensure!(
            v["directory"] == json!(default_dest)
                && !resume::running()
                && DOWNLOAD.load(Ordering::Acquire) == 0,
            "下载目录已变化或仍有任务运行"
        );
        return studio::archives(root, &game, &default_dest, Some(&v["item"]));
    }
    let dest = if task != 0 && !text("destination").is_empty() {
        let d = PathBuf::from(text("destination"));
        ensure!(
            d.is_absolute()
                && d.is_dir()
                && !d.starts_with(root.join("library"))
                && (!valid(&game) || !d.starts_with(&game)),
            "任务的下载目录不可用。"
        );
        d
    } else {
        default_dest.clone()
    };

    match op {
        "discard" => {
            ensure!(
                task > 0
                    && DOWNLOAD.load(Ordering::Acquire) != task
                    && resume::control(task).is_none(),
                "任务正在下载"
            );
            resume::discard(root, task, &dest)?;
        }
        "audit" => return deploy::audit(root, &game),
        "paletteZip" => {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("ZIP", &["zip"])
                .set_file_name("RingKit-outfit.zip")
                .save_file()
            else {
                return Ok(Value::Null);
            };
            ensure!(
                !path.starts_with(root.join("library"))
                    && (!valid(&game) || !path.starts_with(&game)),
                "请保存到模组库和游戏目录以外的位置"
            );
            studio::export(root, text("id"), &path, &report)?;
            return Ok(json!(true));
        }
        "recipe" => return Ok(json!(studio::recipe(root, &v, &report)?)),
        "gallery" => return studio::gallery(root, text("id"), n("index")),
        "snapshots" => {
            return Ok(json!({"history":deploy::history(root)?,"removed":studio::removed(root)?}))
        }
        "trash" => studio::trash(root, &game, text("id"), v["deactivate"] == true, &report)?,
        "purge" => studio::purge(root, serde_json::from_value(v["ids"].clone())?)?,
        "restore" => studio::undo_remove(root, text("id"))?,
        "removeMany" => studio::remove(root, serde_json::from_value(v["ids"].clone())?)?,
        "storage" => return studio::space(root, &dest),
        "migrate" => return studio::migrate(root, &report),
        "upgrade" => studio::replace(root, &game, text("old"), text("id"), &report)?,
        "pure" | "modded" => {
            ensure!(
                !resume::running()
                    && DOWNLOAD.load(Ordering::Acquire) == 0
                    && !BACKGROUND.load(Ordering::Acquire),
                "请先等待下载和安装结束，或取消任务。"
            );
            if op == "modded" {
                return Ok(json!(deploy::switch_back(root, &game, &report)?));
            }
            return deploy::restore(root, &game);
        }
        "state" => {
            let mut mods = Mod::list(root)?;
            deploy::inspect(&mut mods, &game)?;
            let slots = deploy::slots(&game);
            let last_mods = if valid(&game) && !mods.iter().any(|m| m.on) {
                deploy::last_count(root, &game)
            } else {
                0
            };
            return Ok(
                json!({"lastMods":last_mods,"nxm":handoff::registered(),"slots":slots,"game":game,"valid":valid(&game),"folder":downloads,"destination":dest,"appUpdates":updater::configured(),"integration":mode,"version":env!("CARGO_PKG_VERSION"),"token":mode!="local"&&token.is_file(),"ready":online::ready(&game),"owned":online::owned(root,&game),"mods":mods}),
            );
        }
        "scan" | "game" => {
            let g = if op == "scan" {
                detect()
            } else {
                let Some(p) = rfd::FileDialog::new()
                    .set_title("选择街霸 6 安装目录")
                    .pick_folder()
                else {
                    return Ok(Value::Null);
                };
                p
            };
            ensure!(
                valid(&g),
                "没有找到 StreetFighter6.exe 和游戏资源，请手动选择目录。"
            );
            if g != game {
                ensure!(
                    !online::owned(root, &game) && !Mod::list(root)?.iter().any(|m| m.on),
                    "切换目录前，请先关闭模组并移除本工具安装的加载器。"
                );
                save(&root.join("game.json"), &g)?
            }
        }
        "destination" => {
            if let Some(d) = rfd::FileDialog::new()
                .set_title("模组压缩包保存到")
                .set_directory(&dest)
                .pick_folder()
            {
                ensure!(
                    !d.starts_with(root.join("library"))
                        && (!valid(&game) || !d.starts_with(&game)),
                    "请将压缩包保存在游戏和模组库之外。"
                );
                let _ = tempfile::NamedTempFile::new_in(&d).context("无法写入该目录。")?;
                save(&root.join("destination.json"), &d)?;
            }
        }
        "folder" => {
            if let Some(d) = rfd::FileDialog::new()
                .set_title("选择浏览器的下载文件夹")
                .pick_folder()
            {
                save(&root.join("folder.json"), &d)?
            }
        }
        "watch" => {
            let since = v["since"].as_u64().unwrap_or(u64::MAX) as u128;
            let mut folders = vec![&downloads];
            if dest != downloads {
                folders.push(&dest)
            }
            for folder in folders {
                if !folder.is_dir() {
                    continue;
                }
                for f in fs::read_dir(folder)?.flatten() {
                    let path = f.path();
                    if !nexus_matches(
                        &f.file_name().to_string_lossy(),
                        id,
                        text("slug"),
                        text("name"),
                    ) || linked(&path)?
                    {
                        continue;
                    }
                    let Ok(meta) = f.metadata() else { continue };
                    let recent = [meta.created(), meta.modified()]
                        .into_iter()
                        .flatten()
                        .filter_map(|t| t.duration_since(UNIX_EPOCH).ok())
                        .any(|d| d.as_millis() >= since);
                    if meta.is_file() && meta.len() > 0 && recent {
                        return Ok(json!({"path":path,"size":meta.len()}));
                    }
                }
            }
            return Ok(Value::Null);
        }
        "import" | "pick" | "pickDir" => {
            let paths: Vec<PathBuf> = match op {
                "pick" => rfd::FileDialog::new()
                    .add_filter("街霸 6 模组", &["zip", "rar", "7z", "pak"])
                    .pick_files()
                    .unwrap_or_default(),
                "pickDir" => rfd::FileDialog::new().pick_folder().into_iter().collect(),
                _ => serde_json::from_value(v["paths"].clone())?,
            };
            drop(_guard);
            let mut ids = Vec::new();
            let mut errors = Vec::new();
            for path in paths {
                let path = if id > 0 && v["archive"] == true {
                    transfer::collect(&path, &dest, &report)?
                } else {
                    path
                };
                if task != 0 && id > 0 && op == "import" && v["archive"] == true {
                    return saved_import(root, &path, id, text("version"), &report);
                }
                match import_progress(root, &path, id, text("version"), &report) {
                    Ok(batch) => ids.extend(batch),
                    Err(e) => errors.push(format!(
                        "{}：{e:#}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    )),
                }
            }
            return Ok(json!({"ids":ids,"errors":errors}));
        }
        "download" | "portal" => {
            let portal = op == "portal";
            ensure!(
                task > 0
                    && DOWNLOAD.load(Ordering::Acquire) == 0
                    && (!portal || !resume::running()),
                "已有下载任务。"
            );
            if v["reuse"] == true
                && n("file") > 0
                && text("ticket").is_empty()
                && dest == default_dest
            {
                if let Some(p) = cached_archive(
                    &dest,
                    id,
                    text("slug"),
                    text("name"),
                    v["bytes"].as_u64().unwrap_or(0),
                    v["kib"].as_u64().unwrap_or(0),
                ) {
                    let mut batch = saved_import(root, &p, id, text("version"), &report)?;
                    batch["reused"] = json!(true);
                    return Ok(batch);
                }
            }
            let native = if portal {
                transfer::STOP.store(false, Ordering::Release);
                resume::PAUSE.store(false, Ordering::Release);
                DOWNLOAD.store(task, Ordering::Release);
                Some(Active)
            } else {
                None
            };
            let direct = if portal {
                None
            } else {
                Some(resume::start(task, n("limit") as u64)?)
            };
            drop(_guard);
            let path = if native.is_some() {
                let path = transfer::portal(
                    main.context("需要桌面窗口")?,
                    &dest,
                    id,
                    task,
                    n("file"),
                    text("slug").into(),
                    text("name").into(),
                )?;
                ensure!(!transfer::STOP.load(Ordering::Acquire), "已取消下载");
                path
            } else {
                let path = online::download_mod(
                    task,
                    root,
                    &dest,
                    id,
                    n("file"),
                    text("name"),
                    text("ticket"),
                    &report,
                )?;
                ensure!(
                    !direct.as_ref().unwrap().1.stop.load(Ordering::Acquire),
                    "已取消下载"
                );
                path
            };
            let _guard = LOCK.lock().map_err(|_| anyhow::anyhow!("请重启工具。"))?;
            return saved_import(root, &path, id, text("version"), &report);
        }
        "installSaved" => {
            let name = text("saved");
            ensure!(
                task > 0 && nexus_matches(name, id, text("slug"), text("name")),
                "保存的文件与所选模组不符，请手动导入"
            );
            let path = dest.join(name);
            ensure!(
                path.is_file() && !linked(&path)?,
                "原文件已移动，请重新选择文件"
            );
            return saved_import(root, &path, id, text("version"), &report);
        }
        "loader" => {
            let install = v["install"] == true;
            if !install {
                ensure!(!Mod::list(root)?.iter().any(|m| m.on), "请先关闭全部模组。")
            }
            online::loader(root, &game, install, &report)?;
        }
        "edit" => {
            let mut m = Mod::load(root, text("id"))?;
            ensure!(
                text("group").len() <= 300 && text("version").len() <= 80,
                "标签或版本号过长。"
            );
            if let Some(stage) = v["stage"].as_bool() {
                ensure!(stage == m.stage || !m.on, "请先关闭再改舞台类型。");
                m.stage = stage;
            }
            if let Some(r) = v["requires"].as_array() {
                ensure!(!m.on, "请先关闭再修改依赖。");
                m.requires = serde_json::from_value(json!(r))?;
                m.exclusive = text("exclusive").to_owned();
            }
            m.nexus = id;
            m.source_version = text("version").trim().to_owned();
            m.version = m.source_version.clone();
            if !text("group").trim().is_empty() {
                m.group = text("group").trim().into();
            }
            if m.stage {
                m.group = "舞台".into();
            }
            m.write_info(root)?;
        }
        "component" => {
            let path = root.join("components/SLM-1.8.zip");
            if path.exists() {
                online::verify_slots(&path)?;
                open(&path.to_string_lossy())?;
            } else {
                open("https://github.com/ZZtaii/slotsloader-manager/releases/tag/manager-v1.8")?;
            }
        }
        "toggle" | "apply" | "off" | "repair" | "maintenance" => {
            let mods = Mod::list(root)?;
            let mut plan = deploy::current(&mods);
            match op {
                "maintenance" => {
                    if !deploy::changed(root, &game)? {
                        return Ok(Value::Null);
                    }
                    if plan.is_empty() {
                        save(&root.join("game-build.json"), &deploy::stamp(&game)?)?;
                        return Ok(Value::Null);
                    }
                    ensure!(
                        !plan.iter().any(|s| s.extra),
                        "游戏已更新，请先按 Slots Loader 的说明清理旧补丁，再手动修复。"
                    );
                }
                "off" => plan.clear(),
                "apply" => plan = serde_json::from_value(v["plan"].clone())?,
                "toggle" => {
                    let m = Mod::load(root, text("id"))?;
                    let extra = v["extra"] == true;
                    plan.retain(|x| x.id != m.id);
                    if m.on && v["enableOnly"] == true {
                        return Ok(Value::Null);
                    }
                    if !m.on || (extra && !m.extra) {
                        if !m.pak() && !extra {
                            let files: std::collections::HashSet<_> =
                                m.files.iter().map(|f| f.to_lowercase()).collect();
                            let conflicts: Vec<_> = mods
                                .iter()
                                .filter(|x| {
                                    x.on && !x.extra
                                        && !x.pak()
                                        && x.files.iter().any(|f| files.contains(&f.to_lowercase()))
                                })
                                .collect();
                            if !conflicts.is_empty() && v["replace"] != true && v["overlay"] != true
                            {
                                return Ok(
                                    json!({"conflicts":conflicts.iter().map(|m|&m.name).collect::<Vec<_>>() }),
                                );
                            }
                            if v["replace"] == true {
                                plan.retain(|s| !conflicts.iter().any(|m| s.id == m.id));
                            }
                        }
                        plan.insert(
                            0,
                            deploy::Selection {
                                id: m.id,
                                extra,
                                pins: vec![],
                            },
                        );
                    }
                }
                _ => {}
            }
            deploy::apply(root, &game, plan, &report)?;
            if op == "maintenance" {
                return Ok(json!(true));
            }
        }
        "remove" => Mod::load(root, text("id"))?.remove(root)?,
        "play" => {
            ensure!(valid(&game), "请先设置游戏目录。");
            open("steam://rungameid/1364780")?;
        }
        "show" => {
            let d = if text("which") == "destination" {
                dest
            } else if text("which") == "game" {
                game
            } else {
                root.to_owned()
            };
            ensure!(d.is_dir(), "目录不存在");
            open(&d.to_string_lossy())?;
        }
        _ => bail!("操作不可用"),
    }
    Ok(Value::Null)
}
#[tauri::command]
async fn run(
    window: tauri::WebviewWindow,
    op: String,
    args: Value,
) -> std::result::Result<Value, String> {
    if window.label() != "main" {
        return Err("仅允许主窗口调用。".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        root()
            .and_then(|root| request(&root, &op, args, Some(&window)))
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
fn main() {
    let d = root().unwrap();
    if let Err(e) = init(&d) {
        rfd::MessageDialog::new()
            .set_title("RingKit")
            .set_description(format!("请将工具放到可写的文件夹：{e}"))
            .show();
        return;
    }
    let forwarded = match handoff::receive(
        &d,
        &std::env::args_os()
            .skip(1)
            .map(|s| s.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
    ) {
        Ok(x) => x,
        Err(e) => {
            rfd::MessageDialog::new()
                .set_title("RingKit")
                .set_description(format!("无法接收请求：{e}"))
                .show();
            return;
        }
    };
    let Ok(_lock) = fs::File::create(d.join("session.lock")).and_then(|f| {
        f.try_lock()?;
        Ok(f)
    }) else {
        if forwarded {
            return;
        }
        rfd::MessageDialog::new()
            .set_title("RingKit")
            .set_description("请使用已打开的 RingKit 窗口。")
            .show();
        return;
    };
    tauri::Builder::default()
        .on_window_event(|window, e| {
            if window.label() == "main"
                && (BACKGROUND.load(Ordering::SeqCst)
                    || resume::running()
                    || DOWNLOAD.load(Ordering::SeqCst) > 0)
            {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    let _ = window.minimize();
                }
            }
            if window.label() == "main" && matches!(e, tauri::WindowEvent::Destroyed) {
                resume::stop_all();
                transfer::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
                window.app_handle().exit(0)
            }
        })
        .invoke_handler(tauri::generate_handler![run])
        .run(tauri::generate_context!())
        .expect("RingKit");
}
