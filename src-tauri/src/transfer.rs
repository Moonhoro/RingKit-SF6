use crate::library::safe;
use anyhow::{bail, ensure, Context, Result};
use serde_json::json;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{
    webview::{DownloadEvent, NewWindowResponse},
    Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use webview2_com::{
    BytesReceivedChangedEventHandler, DownloadStartingEventHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2DownloadOperation, ICoreWebView2_4,
        COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED,
    },
};
use windows_core::Interface;

pub const MAX: u64 = 3 * 1024 * 1024 * 1024;
static NATIVE_BYTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static STOP: AtomicBool = AtomicBool::new(false);
pub type Report<'a> = dyn Fn(&str, &str, u64, u64) + 'a;
pub fn emit(main: &WebviewWindow, task: u64, phase: &str, name: &str, done: u64, total: u64) {
    let _ = main.emit_to(
        "main",
        "ringkit-progress",
        json!({"task":task,"phase":phase,"name":name,"done":done,"total":total}),
    );
}
pub struct Meter<'a> {
    report: &'a Report<'a>,
    phase: &'static str,
    name: String,
    done: u64,
    total: u64,
    last: Instant,
}
impl<'a> Meter<'a> {
    pub fn new(report: &'a Report<'a>, phase: &'static str, name: &str, total: u64) -> Self {
        report(phase, name, 0, total);
        Self {
            report,
            phase,
            name: name.into(),
            done: 0,
            total,
            last: Instant::now(),
        }
    }
    pub fn wrap<'b>(&'b mut self, file: &'b mut dyn Write) -> impl Write + 'b + use<'b, 'a> {
        struct Output<'a, 'b>(&'b mut Meter<'a>, &'b mut dyn Write);
        impl Write for Output<'_, '_> {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                let m = &mut self.0;
                if m.phase == "下载中" && STOP.load(Ordering::Relaxed) {
                    return Err(io::Error::other("已取消下载"));
                }
                let n = self.1.write(bytes)?;
                m.done += n as u64;
                if m.done == n as u64
                    || m.last.elapsed() >= Duration::from_millis(90)
                    || m.done == m.total
                {
                    (m.report)(m.phase, &m.name, m.done, m.total);
                    m.last = Instant::now();
                }
                Ok(n)
            }
            fn flush(&mut self) -> io::Result<()> {
                self.1.flush()
            }
        }
        Output(self, file)
    }
}
pub fn approved(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|h| {
            h == "nexusmods.com" || h.ends_with(".nexusmods.com") || h.ends_with(".nexus-cdn.com")
        })
}
pub fn archive_name(name: &str) -> Result<()> {
    safe(name)?;
    ensure!(
        !name.contains('\\')
            && name
                .rsplit_once('.')
                .is_some_and(|(stem, ext)| !stem.is_empty()
                    && matches!(ext.to_lowercase().as_str(), "zip" | "7z" | "rar" | "pak")),
        "只接受 ZIP、RAR、7Z 或 PAK 模组。"
    );
    Ok(())
}
pub fn available(dir: &Path, name: &str) -> Result<PathBuf> {
    archive_name(name)?;
    ensure!(
        dir.is_absolute() && dir.is_dir(),
        "下载目录不可用，请到设置里重新选择。"
    );
    let (stem, ext) = name.rsplit_once('.').unwrap();
    for i in 0..1000 {
        let p = if i == 0 {
            dir.join(name)
        } else {
            dir.join(format!("{stem} ({i}).{ext}"))
        };
        if !p.try_exists()? {
            return Ok(p);
        }
    }
    bail!("同名文件过多，请整理下载目录。")
}
pub fn stream(
    reader: impl Read,
    dest: &Path,
    size: Option<u64>,
    limit: u64,
    progress: &Report,
    phase: &'static str,
) -> Result<()> {
    ensure!(size.unwrap_or_default() <= limit, "文件超过大小限制。");
    let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().context("无效路径")?)
        .context("无法写入下载目录，请检查空间和权限。")?;
    let name = dest.file_name().unwrap().to_string_lossy();
    let mut meter = Meter::new(progress, phase, &name, size.unwrap_or(0));
    let count = io::copy(
        &mut reader.take(limit + 1),
        &mut meter.wrap(tmp.as_file_mut()),
    )?;
    ensure!(
        count > 0 && count <= limit && size.is_none_or(|n| n == count),
        "下载不完整，未安装。"
    );
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(dest)?;
    if size.is_none() {
        progress(phase, &name, count, count)
    }
    Ok(())
}
pub fn collect(src: &Path, dir: &Path, report: &Report) -> Result<PathBuf> {
    let name = src.file_name().context("未找到下载文件")?.to_string_lossy();
    archive_name(&name)?;
    ensure!(
        src.is_file() && !crate::library::linked(src)?,
        "无效的下载文件。"
    );
    if src.parent().is_some_and(|p| p == dir) {
        return Ok(src.to_owned());
    }
    let path = available(dir, &name)?;
    let file = fs::File::open(src)?;
    let len = file.metadata()?.len();
    stream(file, &path, Some(len), MAX, report, "保存压缩包")?;
    Ok(path)
}
thread_local! {
    static NATIVE: std::cell::RefCell<Option<(u64,ICoreWebView2DownloadOperation)>>= const {std::cell::RefCell::new(None)};
}
// The COM operation must remain on WebView2's UI thread.
pub fn control(main: &WebviewWindow, task: u64, pause: bool) -> Result<()> {
    let (tx, rx) = mpsc::channel();
    main.run_on_main_thread(move || {
        let native = NATIVE.with_borrow(|slot| slot.clone());
        let result = (|| -> Result<()> {
            let (_, op) = native
                .filter(|(id, _)| *id == task)
                .context("尚未开始下载")?;
            unsafe {
                if pause {
                    op.Pause()?
                } else {
                    let mut can = windows_core::BOOL::default();
                    op.CanResume(&mut can)?;
                    ensure!(can.as_bool(), "服务器不允许继续，请取消后重新下载。");
                    op.Resume()?
                }
            }
            Ok(())
        })();
        let _ = tx.send(result);
    })?;
    rx.recv_timeout(Duration::from_secs(5))?
}
// WebView2 exposes byte counts without inspecting the page, account or cookies.
fn track(window: &WebviewWindow, main: WebviewWindow, task: u64) -> Result<()> {
    window.with_webview(move |web| unsafe {
        let Ok(view) = web
            .controller()
            .CoreWebView2()
            .and_then(|v| v.cast::<ICoreWebView2_4>())
        else {
            return;
        };
        let _ = view.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let op = args.DownloadOperation()?;
                NATIVE.with_borrow_mut(|slot| {
                    if slot.is_none() {
                        *slot = Some((task, op.clone()))
                    }
                });
                let main = main.clone();
                op.add_BytesReceivedChanged(
                    &BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                        if let Some(op) = op {
                            let (mut n, mut total) = (0i64, 0i64);
                            op.BytesReceived(&mut n)?;
                            NATIVE_BYTES.store(n.max(0) as u64, Ordering::Relaxed);
                            let _ = op.TotalBytesToReceive(&mut total);
                            if n > MAX as i64 || total > MAX as i64 || STOP.load(Ordering::Relaxed)
                            {
                                op.Cancel()?
                            } else {
                                emit(
                                    &main,
                                    task,
                                    "下载中",
                                    "",
                                    n.max(0) as u64,
                                    total.max(0) as u64,
                                )
                            }
                        }
                        Ok(())
                    })),
                    &mut 0,
                )?;
                Ok(())
            })),
            &mut 0,
        );
    })?;
    Ok(())
}
pub fn files_url(id: u32, file: u32) -> String {
    let mut url = format!("https://www.nexusmods.com/streetfighter6/mods/{id}?tab=files");
    if file > 0 {
        url.push_str(&format!("&file_id={file}"))
    }
    url
}
pub fn portal(
    main: &WebviewWindow,
    dir: &Path,
    id: u32,
    task: u64,
    file: u32,
    slug: String,
    expected: String,
) -> Result<PathBuf> {
    ensure!(id > 0, "模组编号无效。");
    let stage = tempfile::tempdir_in(dir).context("无法写入下载目录，请在设置中更改。")?;
    let work = stage.path().to_owned();
    let (tx, rx) = mpsc::channel::<Result<PathBuf>>();
    let close = tx.clone();
    let actual = Arc::new(Mutex::new(None::<PathBuf>));
    let owner = main.clone();
    let title = if file > 0 {
        format!("Nexus Mods  ·  点击 Slow Download 后自动安装  ·  #{id}")
    } else {
        format!("Nexus Mods  ·  在官网选择 Manual Download  ·  #{id}")
    };
    let label = format!("nexus-{task}");
    let url = files_url(id, file).parse()?;
    emit(main, task, "等待 N 网确认", "", 0, 0);
    let window = WebviewWindowBuilder::new(main.app_handle(), label, WebviewUrl::External(url))
        .title(title)
        .inner_size(1060., 760.)
        .center()
        .on_navigation(approved)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(move |view, event| match event {
            DownloadEvent::Requested { url, destination } => {
                let mut target = actual.lock().unwrap();
                if target.is_some() {
                    return false;
                }
                let name = destination
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let reason = if !approved(&url) {
                    Some("下载地址不属于受支持的 N 网域名，请使用外部浏览器。".to_owned())
                } else if archive_name(&name).is_err() {
                    Some(format!(
                        "不是支持的压缩包：{name}。请下载 ZIP、7Z、RAR 或 PAK。"
                    ))
                } else if !crate::library::nexus_matches(&name, id, &slug, &expected) {
                    Some(format!(
                        "文件与所选版本不符：{name}。请重新选择，或用外部浏览器下载后拖入。"
                    ))
                } else {
                    None
                };
                if let Some(reason) = reason {
                    let _ = tx.send(Err(anyhow::anyhow!(reason)));
                    return false;
                }
                *destination = work.join(&name);
                *target = Some(destination.clone());
                emit(&owner, task, "下载中", &name, 0, 0);
                let _ = view.window().hide();

                true
            }
            DownloadEvent::Finished { success, path, .. } => {
                // Wry also reports WebView2's USER_PAUSED interruption as Finished(false).
                if !success
                    && NATIVE.with_borrow(|slot| {
                        slot.as_ref().is_some_and(|(id, op)| {
                            let mut reason = Default::default();
                            *id == task
                                && unsafe { op.InterruptReason(&mut reason) }.is_ok()
                                && reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED
                        })
                    })
                {
                    return true;
                }
                let target = actual.lock().unwrap();
                if let Some(p) = target.as_ref() {
                    let ok = success && path.as_ref().is_none_or(|s| s == p);
                    let _ = tx.send(if ok {
                        Ok(p.clone())
                    } else {
                        Err(anyhow::anyhow!("下载已中断，未安装。"))
                    });
                }
                true
            }
            _ => false,
        })
        .build()?;
    window.on_window_event(move |e| {
        if matches!(e, WindowEvent::Destroyed) {
            let _ = close.send(Err(anyhow::anyhow!("已关闭 N 网确认窗口。")));
        }
    });
    let _ = track(&window, main.clone(), task);
    let mut start = Instant::now();
    let mut last = 0;
    let result = loop {
        if STOP.load(Ordering::Relaxed) {
            break Err(anyhow::anyhow!("已取消下载"));
        }
        let current = NATIVE_BYTES.load(Ordering::Relaxed);
        if current != last || crate::resume::PAUSE.load(Ordering::Relaxed) {
            start = Instant::now();
            last = current;
        }
        if start.elapsed() > Duration::from_secs(3600) {
            break Err(anyhow::anyhow!("下载超时。"));
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(item) => break item,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break Err(anyhow::anyhow!("下载窗口已退出。")),
        }
    };
    let cancel = result.is_err();
    let _ = window.run_on_main_thread(move || {
        let native = NATIVE.with_borrow_mut(|slot| slot.take());
        if let Some((_, op)) = native.filter(|_| cancel) {
            unsafe {
                let _ = op.Cancel();
            }
        }
    });
    let _ = window.destroy();
    let src = result?;
    let n = src.metadata()?.len();
    ensure!(n > 0 && n <= MAX, "压缩包为空或超过 3 GB。");
    let name = src.file_name().unwrap().to_string_lossy();
    let dest = available(dir, &name)?;
    fs::rename(&src, &dest)?;
    emit(main, task, "下载中", &name, n, n);
    Ok(dest)
}
