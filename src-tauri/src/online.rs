use crate::{
    library::*,
    transfer::{self, Report},
};
use anyhow::{bail, ensure, Context, Result};
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
use zip::ZipArchive;

pub fn protect(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        pbData: data.as_ptr() as _,
        cbData: data.len() as _,
    };
    unsafe {
        let mut out: CRYPT_INTEGER_BLOB = std::mem::zeroed();
        let ok = if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), 1, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), 1, &mut out)
        };
        ensure!(ok != 0, "无法读取 Windows 凭据，请重新保存密钥。");
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(bytes)
    }
}
pub(crate) fn agent(long: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(if long { 1200 } else { 25 })))
        .timeout_connect(Some(Duration::from_secs(12)))
        .max_redirects(if long { 6 } else { 0 })
        .user_agent(concat!("RingKit/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}
#[cfg(test)]
pub fn search(q: &str, popular: bool, page: u32, home: bool) -> Result<Value> {
    discover(q, popular, page, home, "", "", &Default::default())
}
pub fn discover(
    q: &str,
    popular: bool,
    page: u32,
    home: bool,
    sort: &str,
    category: &str,
    access: &crate::nexus::Access,
) -> Result<Value> {
    let mut filter = String::from(r#"gameDomainName:[{value:"streetfighter6",op:EQUALS}]"#);
    if !access.adult {
        filter.push_str(",adultContent:[{value:false,op:EQUALS}]")
    }
    if home {
        filter.push_str(r#",categoryName:[{value:"Characters",op:EQUALS}]"#);
    }
    if !home && !category.is_empty() {
        filter.push_str(&format!(
            ",categoryName:[{{value:{},op:EQUALS}}]",
            json!(category)
        ));
    }
    if !q.trim().is_empty() {
        filter.push_str(&format!(
            ",name:[{{value:{},op:WILDCARD}}]",
            json!(q.trim())
        ))
    }
    let order = match sort {
        "updatedAt" | "endorsements" | "downloads" => sort,
        _ if popular => "downloads",
        _ => "createdAt",
    };
    let count = if home { 4 } else { 16 };
    let query=format!("{{mods(filter:{{{filter}}},sort:{{{order}:{{direction:DESC}}}},count:{count},offset:{}){{nodes{{name modId gameId thumbnailUrl pictureUrl author downloads endorsements updatedAt summary version category directDownloadEnabled adultContent uploader{{memberId}} tags{{id}}}}}}}}",page.min(500)*16);
    let data = access.graph(query, 3_000_000)?;
    let nodes = data["data"]["mods"]["nodes"]
        .as_array()
        .context("N 网暂时无法返回列表。")?;
    Ok(json!(nodes
        .iter()
        .filter_map(|m| access.listing(m))
        .collect::<Vec<_>>()))
}
fn rest(root: &Path, path: &str, auth: Option<(String, u64)>) -> Result<Value> {
    let token = crate::nexus::stored(root)?;
    let mut url = tauri::Url::parse(&format!(
        "https://api.nexusmods.com/v1/games/streetfighter6/mods/{path}.json"
    ))?;
    if let Some((key, expires)) = auth {
        url.query_pairs_mut()
            .append_pair("key", &key)
            .append_pair("expires", &expires.to_string());
    }
    let result = agent(false)
        .get(url.as_str())
        .header("Application-Name", "RingKit")
        .header("Application-Version", env!("CARGO_PKG_VERSION"))
        .header("apikey", &token)
        .call();
    let mut response = match result {
        Err(ureq::Error::StatusCode(403)) => bail!("N 网要求网页确认，请选择网页下载。"),
        Err(ureq::Error::StatusCode(401)) => bail!("N 网密钥无效，请在设置中更新。"),
        Err(_) => bail!("无法访问 N 网，请检查网络或重新授权。"),
        Ok(res) => res,
    };
    Ok(serde_json::from_reader(
        response.body_mut().as_reader().take(5_000_000),
    )?)
}
pub fn files(root: &Path, id: u32) -> Result<Value> {
    let f = rest(root, &format!("{id}/files"), None)?;
    Ok(json!(f["files"]
        .as_array()
        .context("没有可下载文件")?
        .iter()
        .filter(|v| {
            let ext = v["file_name"].as_str().unwrap_or("").to_lowercase();
            !matches!(
                v["category_name"].as_str(),
                Some("ARCHIVED" | "OLD_VERSION")
            ) && [".zip", ".rar", ".7z",".pak"].iter().any(|x| ext.ends_with(x))
        })
        .map(|v| json!({"id":v["file_id"],"name":v["file_name"],"label":v["name"],"kind":v["category_name"],"version":v["version"],"bytes":v["size_in_bytes"].as_u64()}))
        .collect::<Vec<_>>()))
}
pub(crate) fn download(
    url: &str,
    dest: &Path,
    limit: u64,
    progress: &Report,
    phase: &'static str,
) -> Result<()> {
    let mut res = agent(true).get(url).call()?;
    let size = res
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    transfer::stream(
        res.body_mut().as_reader(),
        dest,
        size,
        limit,
        progress,
        phase,
    )
}
pub fn download_mod(
    task: u64,
    root: &Path,
    dir: &Path,
    id: u32,
    file: u32,
    name: &str,
    ticket: &str,
    progress: &Report,
) -> Result<PathBuf> {
    let resolved;
    let name = if name.is_empty() {
        // A GraphQL storage URI is not the filename. Resolve it through the
        // authenticated catalogue for direct updates, never use it as a path.
        resolved = files(root, id)?;
        resolved
            .as_array()
            .and_then(|xs| xs.iter().find(|f| f["id"] == file))
            .and_then(|f| f["name"].as_str())
            .context("文件已下架或格式不支持，请重新选文件")?
    } else {
        name
    };
    let p = transfer::available(dir, name)?;
    progress("请求下载链接", name, 0, 0);
    let auth = crate::handoff::credentials(root, ticket, id, file)?;
    let links = rest(root, &format!("{id}/files/{file}/download_link"), auth)?;
    let url = links[0]["URI"].as_str().context("请在 N 网确认下载")?;
    let u = tauri::Url::parse(url)?;
    ensure!(transfer::approved(&u), "不是 N 网下载链接。");
    crate::resume::fetch(root, task, id, file, url, &p, progress)?;
    Ok(p)
}
const URL:&str="https://github.com/praydog/REFramework-nightly/releases/download/nightly-01482-f9bd6498fe44658329ed1486b26f7941a872520a/REFramework.zip";
const DIGEST: &str = "bfdfc92e675bad0f8abae0e3d5491e86b08aa0a05368a95353d852c67b8fb757";
const KEY: &str = "LooseFileLoader_Enabled=true";
const DLL: &str = "dinput8.dll";
const CFG: &str = "re2_fw_config.txt";
pub fn owned(root: &Path, g: &Path) -> bool {
    read::<PathBuf>(&root.join("loader/installed.json")).is_ok_and(|d| d == g)
}
pub fn ready(g: &Path) -> bool {
    valid(g) && g.join(DLL).is_file() && loose_enabled(g)
}
fn loose_enabled(g: &Path) -> bool {
    fs::read_to_string(g.join(CFG)).is_ok_and(|s| {
        s.lines().any(|l| {
            l.trim_start_matches('\u{feff}')
                .replace(' ', "")
                .eq_ignore_ascii_case(KEY)
        })
    })
}
fn verify(file: &Path) -> Result<ZipArchive<File>> {
    // Integrity requirement: only deploy the DLL from the pinned publisher asset.
    let bytes = fs::read(file)?;
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == DIGEST,
        "加载器完整性校验未通过，未写入游戏。"
    );
    Ok(ZipArchive::new(File::open(file)?)?)
}
// Switching back is offline: stage verified files for the same commit as the mods.
// Do not rewrite a loader or configuration that appeared while playing vanilla.
pub fn stage_cached_loader(
    root: &Path,
    g: &Path,
) -> Result<Vec<(PathBuf, tempfile::NamedTempFile)>> {
    let dir = root.join("loader");
    let dll = g.join(DLL);
    let cfg = g.join(CFG);
    let receipt = dir.join("installed.json");
    ensure!(
        !linked(&dll)? && !linked(&cfg)? && !linked(&receipt)?,
        "加载器路径包含链接，已停止"
    );
    ensure!(
        !dll.try_exists()? && !receipt.try_exists()?,
        "已有其他加载器或安装记录，请先在设置中检查 REFramework。"
    );
    let mut files = vec![];
    if cfg.try_exists()? {
        ensure!(
            loose_enabled(g),
            "当前配置未启用 Loose File Loader。请先在设置中配置 REFramework。"
        );
    } else {
        let mut file = tempfile::NamedTempFile::new_in(g)?;
        std::io::Write::write_all(&mut file, format!("\r\n{KEY}\r\n").as_bytes())?;
        files.push((cfg, file));
    }
    let mut archive = verify(&dir.join("REFramework.zip"))
        .context("无法验证本地加载器，请在设置中重新配置 REFramework。")?;
    let mut record = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer(&mut record, &g)?;
    files.push((receipt, record));
    let mut file = tempfile::NamedTempFile::new_in(g)?;
    io::copy(&mut archive.by_name(DLL)?, file.as_file_mut())?;
    files.push((dll, file));
    for (_, f) in &files {
        f.as_file().sync_all()?;
    }
    Ok(files)
}
// Verify ownership and the exact DLL before any part of a restore is committed.
pub fn loader_removals(root: &Path, g: &Path) -> Result<Vec<PathBuf>> {
    let dir = root.join("loader");
    let dll = g.join(DLL);
    let cfg = g.join(CFG);
    let receipt = dir.join("installed.json");
    ensure!(
        !linked(&dll)? && !linked(&cfg)? && !linked(&receipt)?,
        "加载器路径包含链接，已停止"
    );
    ensure!(owned(root, g), "仅可移除本工具安装的加载器。");
    let mut paths = vec![];
    if dll.try_exists()? {
        let mut archive = verify(&dir.join("REFramework.zip"))
            .context("无法验证加载器，请检查 RingKit.data 中的 loader/REFramework.zip。")?;
        let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
        io::copy(&mut archive.by_name(DLL)?, tmp.as_file_mut())?;
        ensure!(same(tmp.path(), &dll)?, "加载器已被其他程序替换，未删除。");
        paths.push(dll);
    }
    if cfg.try_exists()? && fs::read_to_string(&cfg)?.trim() == KEY {
        paths.push(cfg);
    }
    paths.push(receipt);
    Ok(paths)
}
pub fn loader(root: &Path, g: &Path, install: bool, progress: &Report) -> Result<()> {
    idle(g)?;
    let dir = root.join("loader");
    let receipt = dir.join("installed.json");
    let dll = g.join(DLL);
    let cfg = g.join(CFG);
    ensure!(!linked(&dll)? && !linked(&cfg)?, "目录中存在链接，已停止");
    let zip = dir.join("REFramework.zip");
    if !install {
        for path in loader_removals(root, g)? {
            fs::remove_file(path)?;
        }
        return Ok(());
    }
    let fresh = !dll.try_exists()?;
    ensure!(
        fresh || owned(root, g) || cfg.is_file(),
        "发现未知 dinput8.dll，未覆盖。若已安装 REFramework，请先运行一次游戏再退出。"
    );
    let old = if cfg.try_exists()? {
        fs::read_to_string(&cfg)?
    } else {
        String::new()
    };
    let switch = Regex::new(r"(?im)^[ \t]*LooseFileLoader_Enabled[ \t]*=[^\r\n]*")?;
    let clean = old.trim_start_matches('\u{feff}');
    let text = if switch.is_match(clean) {
        switch.replace_all(clean, KEY).into_owned()
    } else {
        format!("{clean}\r\n{KEY}\r\n")
    };
    if fresh {
        ensure!(
            !receipt.exists() || owned(root, g),
            "请先移除其他目录的加载器。"
        );
        if !zip.exists() {
            download(URL, &zip, 50_000_000, progress, "下载加载器")?;
        }
        let mut archive = verify(&zip)?;
        idle(g)?;
        let mut tmp = tempfile::NamedTempFile::new_in(g)?;
        io::copy(&mut archive.by_name(DLL)?, tmp.as_file_mut())?;
        tmp.persist_noclobber(&dll)?;
        save(&receipt, &g)?;
    }
    if text != old {
        if cfg.exists() {
            fs::copy(
                &cfg,
                dir.join(format!("config-{}.txt", uuid::Uuid::new_v4())),
            )?;
        }
        let tmp = tempfile::NamedTempFile::new_in(g)?;
        fs::write(tmp.path(), text)?;
        tmp.persist(cfg)?;
    }
    ensure!(ready(g), "请检查 REFramework 配置。");
    Ok(())
}

pub fn updates(ids: Vec<u32>, access: &crate::nexus::Access) -> Result<Value> {
    ensure!(
        ids.len() <= 12 && ids.iter().all(|i| *i > 0),
        "无效的 N 网编号"
    );
    let fields=ids.iter().map(|id|format!("m{id}:mod(gameId:5329,modId:{id}){{name modId gameId thumbnailUrl pictureUrl author downloads summary version category directDownloadEnabled updatedAt adultContent uploader{{memberId}} tags{{id}}}}")).collect::<Vec<_>>().join(" ");
    let data = access.graph(format!("{{{fields}}}"), 3_000_000)?;
    let nodes = data["data"]
        .as_object()
        .context("无法获取版本信息，请稍后重试。")?;
    Ok(json!(nodes
        .values()
        .filter_map(|m| access.listing(m))
        .collect::<Vec<_>>()))
}
pub fn description(id: u32, access: &crate::nexus::Access) -> Result<Value> {
    ensure!(id > 0, "需要 N 网编号");
    let query = format!("{{mod(gameId:5329,modId:{id}){{modId gameId adultContent uploader{{memberId}} tags{{id}} description}}}}");
    let data = access.graph(query, 1_000_000)?;
    let m = &data["data"]["mod"];
    ensure!(m["modId"] == id && access.visible(m), "无法读取说明。");
    Ok(json!(m["description"].as_str().unwrap_or("")))
}

pub fn verify_slots(path: &Path) -> Result<()> {
    ensure!(
        path.metadata()?.len() == 6896322
            && format!("{:x}", Sha256::digest(fs::read(path)?))
                == "452b49f9a5a52ae881d969de45bbdfd41e0bfe934b25ce37c54418d4d6114382",
        "组件完整性检查失败，请从发布页重新获取。"
    );
    Ok(())
}

pub fn details(id: u32, access: &crate::nexus::Access) -> Result<Value> {
    ensure!(id > 0, "需要 N 网编号");
    let query=format!("{{mod(gameId:5329,modId:{id}){{gameId modId adultContent uploader{{memberId}} tags{{id}} pictureUrl description modRequirements{{nexusRequirements{{nodes{{modId gameId modName notes}}}}}}}} modFiles(gameId:5329,modId:{id}){{fileId name version category uri groupId primary sqid size sizeInBytes description changelogText}}}}");
    let value = access.graph(query, 5_000_000)?;
    let data = &value["data"];
    let m = &data["mod"];
    ensure!(m["modId"] == id && access.visible(m), "无法读取文件信息。");
    let mut images = vec![];
    let re = Regex::new(
        r"(?i)https://staticdelivery\.nexusmods\.com/[^\\\s\[\]<>]+?\.(?:jpe?g|png|webp)",
    )?;
    for url in re.find_iter(if access.blur && m["adultContent"] == true {
        ""
    } else {
        m["description"].as_str().unwrap_or_default()
    }) {
        if images.len() < 15 && !images.contains(&url.as_str()) {
            images.push(url.as_str())
        }
    }
    Ok(
        json!({"files":data["modFiles"],"needs":m["modRequirements"]["nexusRequirements"]["nodes"],"images":images}),
    )
}
