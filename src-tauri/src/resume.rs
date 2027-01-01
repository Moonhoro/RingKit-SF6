use crate::{
    library::{linked, read, save},
    transfer::{Report, MAX},
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub static PAUSE: AtomicBool = AtomicBool::new(false);
#[derive(Default)]
pub struct Control {
    pub stop: AtomicBool,
    pub pause: AtomicBool,
    pub limit: std::sync::atomic::AtomicU64,
}
pub struct Active(pub u64, pub std::sync::Arc<Control>);
static ACTIVE: std::sync::Mutex<std::collections::BTreeMap<u64, std::sync::Arc<Control>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());
impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.lock().unwrap().remove(&self.0);
    }
}
pub fn start(task: u64, kib: u64) -> Result<Active> {
    let mut list = ACTIVE.lock().unwrap();
    ensure!(
        task > 0 && list.len() < 3 && !list.contains_key(&task),
        "下载队列已满"
    );
    let state = std::sync::Arc::new(Control::default());
    state.limit.store(kib.min(102400) * 1024, Ordering::Release);
    list.insert(task, state.clone());
    Ok(Active(task, state))
}
pub fn control(task: u64) -> Option<std::sync::Arc<Control>> {
    ACTIVE.lock().unwrap().get(&task).cloned()
}
pub fn running() -> bool {
    !ACTIVE.lock().unwrap().is_empty()
}
pub fn rate(kib: u64) {
    for c in ACTIVE.lock().unwrap().values() {
        c.limit.store(kib.min(102400) * 1024, Ordering::Release);
    }
}
pub fn stop_all() {
    for c in ACTIVE.lock().unwrap().values() {
        c.stop.store(true, Ordering::Release);
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    part: PathBuf,
    nexus: u32,
    file: u32,
    validator: String,
    total: u64,
}

fn checkpoint(root: &Path, task: u64) -> PathBuf {
    root.join(format!("resume-{task}.json"))
}
fn previous(root: &Path, task: u64, dir: &Path) -> Result<Option<Record>> {
    let meta = checkpoint(root, task);
    if !meta.try_exists()? {
        return Ok(None);
    }
    let r: Record = read(&meta)?;
    ensure!(
        r.part.parent() == Some(dir)
            && r.part
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with(".ringkit-") && s.ends_with(".part"))
            && !linked(&r.part)?,
        "续传目录或文件已更改。"
    );
    Ok(Some(r))
}
pub fn discard(root: &Path, task: u64, dir: &Path) -> Result<()> {
    if let Some(r) = previous(root, task, dir)? {
        if r.part.try_exists()? {
            fs::remove_file(r.part)?
        }
        fs::remove_file(checkpoint(root, task))?;
    }
    Ok(())
}

// Store only a local checkpoint. Each attempt obtains a new, authorized CDN URL.
pub fn fetch(
    root: &Path,
    task: u64,
    nexus: u32,
    file: u32,
    url: &str,
    dest: &Path,
    report: &Report,
) -> Result<()> {
    let state = control(task).context("下载任务已结束")?;
    let dir = dest.parent().context("无效路径")?;
    let result = (|| -> Result<()> {
        let mut r = match previous(root, task, dir)? {
            Some(r) if r.part.is_file() => {
                ensure!(r.file == file && r.nexus == nexus, "续传任务不匹配");
                r
            }
            _ => {
                let (_, part) = tempfile::Builder::new()
                    .prefix(".ringkit-")
                    .suffix(".part")
                    .tempfile_in(dir)?
                    .keep()?;
                let r = Record {
                    part,
                    nexus,
                    file,
                    validator: String::new(),
                    total: 0,
                };
                save(&checkpoint(root, task), &r)?;
                r
            }
        };
        let mut offset = r.part.metadata()?.len();
        if r.validator.is_empty() || offset >= r.total {
            offset = 0;
        }
        let mut req = crate::online::agent(true)
            .get(url)
            .header("Accept-Encoding", "identity");
        if offset > 0 {
            req = req
                .header("Range", format!("bytes={offset}-"))
                .header("If-Range", &r.validator);
        }
        let mut response = req
            .call()
            .map_err(|e| anyhow::anyhow!("下载连接失败：{e}"))?;
        let header = |key: &str| response.headers().get(key).and_then(|h| h.to_str().ok());
        let validator = header("etag")
            .filter(|s| s.starts_with('"'))
            .or_else(|| header("last-modified"))
            .unwrap_or("")
            .to_owned();
        let len = header("content-length").and_then(|s| s.parse::<u64>().ok());
        ensure!(
            header("content-encoding").is_none_or(|s| s == "identity"),
            "服务器返回了压缩传输，请重新下载。"
        );
        let name = dest.file_name().unwrap().to_string_lossy();
        if response.status() == 206 {
            let expected = format!("bytes {offset}-{}/{}", r.total.saturating_sub(1), r.total);
            ensure!(
                offset > 0
                    && r.total <= MAX
                    && header("content-range") == Some(expected.as_str())
                    && len.is_none_or(|n| n == r.total - offset)
                    && (validator.is_empty() || validator == r.validator),
                "服务器返回的续传范围或版本不匹配，已停止。"
            );
        } else {
            ensure!(
                response.status() == 200 && len.is_none_or(|n| n > 0 && n <= MAX),
                "下载无效或超过 3 GB。"
            );
            offset = 0;
            r.validator = validator;
            r.total = len.unwrap_or_default();
        }
        let mut out = fs::OpenOptions::new()
            .write(true)
            .append(offset != 0)
            .truncate(offset == 0)
            .open(&r.part)?;
        save(&checkpoint(root, task), &r)?;
        let mut reader = response.body_mut().as_reader();
        let mut buf = [0; 65536];
        let mut last = std::time::Instant::now();
        report("下载中", &name, offset, r.total);
        loop {
            if state.stop.load(Ordering::Acquire) {
                bail!("已取消下载")
            }
            if state.pause.load(Ordering::Acquire) {
                out.sync_all()?;
                report("下载中", &name, offset, r.total);
                bail!("下载已暂停")
            }
            let started = std::time::Instant::now();
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            offset += n as u64;
            ensure!(
                offset <= MAX && (r.total == 0 || offset <= r.total),
                "下载长度超出限制"
            );
            out.write_all(&buf[..n])?;
            loop {
                let limit = state.limit.load(Ordering::Acquire);
                if limit == 0
                    || state.stop.load(Ordering::Acquire)
                    || state.pause.load(Ordering::Acquire)
                {
                    break;
                }
                let delay = std::time::Duration::from_secs_f64(n as f64 / limit as f64)
                    .saturating_sub(started.elapsed());
                if delay.is_zero() {
                    break;
                }
                std::thread::sleep(delay.min(std::time::Duration::from_millis(60)));
            }
            if last.elapsed().as_millis() >= 90 {
                report("下载中", &name, offset, r.total);
                last = std::time::Instant::now();
            }
        }
        ensure!(
            offset > 0 && (r.total == 0 || offset == r.total),
            "下载不完整，请重试续传。"
        );
        out.sync_all()?;
        drop(out);
        ensure!(!dest.try_exists()?, "同名文件已存在");
        tempfile::TempPath::from_path(&r.part).persist_noclobber(dest)?;
        let _ = fs::remove_file(checkpoint(root, task));
        report("下载中", &name, offset, offset);
        Ok(())
    })();
    if state.stop.load(Ordering::Acquire) {
        discard(root, task, dir)?;
        bail!("已取消下载")
    }
    result
}
