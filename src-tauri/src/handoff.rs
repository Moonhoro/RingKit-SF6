use super::*;
use deploy::Selection;
use serde::{Deserialize, Serialize};
use std::{os::windows::process::CommandExt, process::Command, time::SystemTime};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
struct Reference {
    selection: Selection,
    name: String,
    group: String,
    nexus: u32,
    version: String,
    size: u64,
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Profile {
    name: String,
    items: Vec<Reference>,
}
pub(crate) fn pack(root: &Path, v: &Value) -> Result<Profile> {
    let name = v["name"].as_str().unwrap_or_default().trim();
    ensure!(
        !name.is_empty() && name.chars().count() <= 64,
        "请检查预设名称"
    );
    let plan: Vec<Selection> = serde_json::from_value(v["plan"].clone())?;
    let mut items = vec![];
    for selection in plan {
        let m = Mod::load(root, &selection.id)?;
        items.push(Reference {
            selection,
            name: m.name,
            group: m.group,
            nexus: m.nexus,
            version: m.version,
            size: m.size,
        });
    }
    Ok(Profile {
        name: name.into(),
        items,
    })
}
pub fn unpack(root: &Path, p: &Path) -> Result<Value> {
    ensure!(p.metadata()?.len() <= 8_000_000, "预设文件过大");
    let profile: Profile = read(p)?;
    ensure!(
        !profile.name.trim().is_empty() && profile.name.chars().count() <= 64,
        "预设名称无效"
    );
    let mods = Mod::list(root)?;
    let mut plan = vec![];
    let mut names = vec![];
    let mut used = std::collections::HashSet::new();
    for item in profile.items {
        let mut selection = item.selection;
        let matches = mods
            .iter()
            .filter(|m| {
                m.name == item.name
                    && m.group == item.group
                    && m.nexus == item.nexus
                    && m.version == item.version
                    && m.size == item.size
            })
            .collect::<Vec<_>>();
        let m = matches
            .iter()
            .find(|m| m.id == selection.id)
            .copied()
            .or_else(|| {
                if matches.len() == 1 {
                    Some(matches[0])
                } else {
                    None
                }
            })
            .with_context(|| format!("没有唯一匹配的本地模组：{} {}", item.name, item.version))?;
        ensure!(
            used.insert(&m.id)
                && selection
                    .pins
                    .iter()
                    .all(|f| m.files.iter().any(|x| x.eq_ignore_ascii_case(f))),
            "预设重复或资源已变化：{}",
            m.name
        );
        selection.id = m.id.clone();
        names.push(&m.name);
        plan.push(selection)
    }
    Ok(json!({"name":profile.name,"plan":plan,"names":names}))
}
pub fn profile(root: &Path, op: &str, v: &Value) -> Result<Value> {
    let picker = || rfd::FileDialog::new().add_filter("RingKit 配置", &["json"]);
    if op == "profileIn" {
        return match picker().pick_file() {
            Some(path) => unpack(root, &path),
            None => Ok(Value::Null),
        };
    }
    let profile = pack(root, v)?;
    if op == "profileOut" {
        let Some(path) = picker().set_file_name("RingKit.json").save_file() else {
            return Ok(Value::Null);
        };
        ensure!(
            path.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json")),
            "请保存为 .json"
        );
        save(&path, &profile)?;
    } else {
        let id = Uuid::new_v4().simple().to_string();
        let d = root.join("shortcuts");
        fs::create_dir_all(&d)?;
        let label: String = profile
            .name
            .chars()
            .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
            .take(36)
            .collect();
        let path = dirs::desktop_dir()
            .context("找不到桌面")?
            .join(format!("RingKit - {label} - {}.lnk", &id[..5]));
        ensure!(!path.exists(), "同名快捷方式已存在");
        let target = d.join(format!("{id}.json"));
        save(&target, &profile)?;
        let script = r#"$ErrorActionPreference='Stop';$l=(New-Object -ComObject WScript.Shell).CreateShortcut($env:RK_LINK);$l.TargetPath=$env:RK_EXE;$l.Arguments='--profile '+$env:RK_ID;$l.Save()"#;
        let status = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").context("系统路径不可用")?)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
        )
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("RK_LINK", &path)
        .env("RK_ID", id)
        .env("RK_EXE", std::env::current_exe()?)
        .status()?;
        ensure!(status.success() && path.is_file(), "未能创建桌面快捷方式");
    }
    Ok(json!(true))
}
fn command() -> Result<String> {
    Ok(format!("\"{}\" \"%1\"", std::env::current_exe()?.display()))
}
pub fn registered() -> bool {
    use winreg::{enums::*, RegKey};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\nxm\shell\open\command")
        .and_then(|k| k.get_value::<String, _>(""))
        .is_ok_and(|cmd| command().is_ok_and(|want| want == cmd))
}
pub fn register(enable: bool) -> Result<()> {
    use winreg::{enums::*, RegKey};
    let cu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Classes\nxm";
    if enable {
        if registered() {
            return Ok(());
        }
        ensure!(
            matches!(RegKey::predef(HKEY_CLASSES_ROOT).open_subkey("nxm"),Err(e) if e.kind()==std::io::ErrorKind::NotFound),
            "已有其他 NXM 处理程序，请先在原工具取消关联。"
        );
        let (key, created) = cu.create_subkey(path)?;
        ensure!(
            created == RegDisposition::REG_CREATED_NEW_KEY,
            "已有 NXM 关联"
        );
        key.set_value("", &"URL:RingKit SF6")?;
        key.set_value("URL Protocol", &"")?;
        key.create_subkey(r"shell\open\command")?
            .0
            .set_value("", &command()?)?;
    } else {
        ensure!(registered(), "关联不属于当前程序");
        let key = cu.open_subkey_with_flags(path, KEY_READ | KEY_WRITE)?;
        ensure!(
            key.get_value::<String, _>("")? == "URL:RingKit SF6",
            "关联已变更"
        );
        for sub in [r"shell\open\command", r"shell\open", "shell"] {
            key.delete_subkey(sub)?
        }
        cu.delete_subkey(path)?;
    }
    Ok(())
}
#[derive(Serialize, Deserialize)]
struct Request {
    nexus: u32,
    file: u32,
    key: String,
    expires: u64,
}
fn nxm(s: &str) -> Result<Request> {
    ensure!(s.len() < 4096, "链接过长");
    let url = tauri::Url::parse(s)?;
    let path = url
        .path_segments()
        .context("链接不完整")?
        .collect::<Vec<_>>();
    ensure!(
        url.scheme() == "nxm"
            && url.host_str() == Some("streetfighter6")
            && url.username().is_empty()
            && url.port().is_none()
            && path.len() == 4
            && path[0] == "mods"
            && path[2] == "files",
        "仅支持街霸 6 的 NXM 文件链接"
    );
    let mut request = Request {
        nexus: path[1].parse()?,
        file: path[3].parse()?,
        key: String::new(),
        expires: 0,
    };
    for (k, v) in url.query_pairs() {
        match &*k {
            "key" => request.key = v.into_owned(),
            "expires" => request.expires = v.parse()?,
            _ => {}
        }
    }
    ensure!(
        request.nexus > 0 && request.file > 0 && (request.key.is_empty() == (request.expires == 0)),
        "下载参数不完整"
    );
    Ok(request)
}
fn uuid(s: &str) -> Result<String> {
    Ok(Uuid::parse_str(s)?.simple().to_string())
}
fn ticket(root: &Path, id: &str) -> Result<PathBuf> {
    Ok(root.join("requests").join(format!("{}.bin", uuid(id)?)))
}
pub fn credentials(root: &Path, id: &str, nexus: u32, file: u32) -> Result<Option<(String, u64)>> {
    if id.is_empty() {
        return Ok(None);
    }
    let p = ticket(root, id)?;
    let r: Request = serde_json::from_slice(&online::protect(
        &fs::read(&p).context("下载请求已失效，请重新从 N 网发起")?,
        false,
    )?)?;
    ensure!(r.nexus == nexus && r.file == file, "文件与下载请求不一致");
    if r.key.is_empty() {
        return Ok(None);
    }
    ensure!(
        r.expires > SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        "授权已过期，请重新从 N 网发起下载"
    );
    Ok(Some((r.key, r.expires)))
}
pub fn receive(root: &Path, args: &[String]) -> Result<bool> {
    if args.is_empty() {
        return Ok(false);
    }
    let id = Uuid::new_v4().simple().to_string();
    let d = root.join("requests");
    fs::create_dir_all(&d)?;
    let msg = match args {
        [flag, profile] if flag == "--profile" => json!({"profile":uuid(profile)?}),
        [s] if s.to_ascii_lowercase().starts_with("nxm://") => {
            let r = nxm(s)?;
            let data = online::protect(&serde_json::to_vec(&r)?, true)?;
            fs::write(ticket(root, &id)?, data)?;
            json!({"ticket":id,"nexus":r.nexus,"file":r.file})
        }
        _ => return Ok(false),
    };
    save(&d.join(format!("{id}.json")), &msg)?;
    Ok(true)
}
pub fn inbox(root: &Path) -> Result<Value> {
    let d = root.join("requests");
    if !d.exists() {
        return Ok(Value::Null);
    }
    for entry in fs::read_dir(d)? {
        let p = entry?.path();
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if uuid(stem).is_err()
            || !matches!(p.extension().and_then(|s| s.to_str()), Some("json" | "bin"))
        {
            continue;
        }
        if p.metadata()?
            .modified()?
            .elapsed()
            .unwrap_or_default()
            .as_secs()
            > 86400
        {
            let _ = fs::remove_file(p);
            continue;
        }
        if !p.ends_with(format!("{stem}.json")) {
            continue;
        }
        let msg: Value = read(&p)?;
        fs::remove_file(p)?;
        if let Some(s) = msg["profile"].as_str() {
            return unpack(
                root,
                &root.join("shortcuts").join(format!("{}.json", uuid(s)?)),
            );
        }
        return Ok(msg);
    }
    Ok(Value::Null)
}
