//! Portable updates are pinned to a repository and a maintainer's Ed25519 public key.
//! Never accept a repository, public key, path or asset URL from the webview.
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::signature;
use semver::Version;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

fn repo() -> Option<&'static str> {
    let name = option_env!("RINGKIT_REPOSITORY")?;
    let (owner, project) = name.split_once('/')?;
    let valid = |s: &str| {
        !s.is_empty()
            && s.len() < 101
            && !matches!(s, "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    };
    (valid(owner) && valid(project) && !cfg!(feature = "nexus-testing")).then_some(name)
}
fn public_key() -> Option<[u8; 32]> {
    STANDARD
        .decode(option_env!("RINGKIT_UPDATE_PUBLIC_KEY")?)
        .ok()?
        .try_into()
        .ok()
}
pub fn configured() -> bool {
    repo().is_some() && public_key().is_some()
}
fn valid_new(version: &str) -> Result<()> {
    let target = Version::parse(version).context("无效的版本号")?;
    ensure!(
        target.pre.is_empty()
            && target.build.is_empty()
            && target > Version::parse(env!("CARGO_PKG_VERSION"))?,
        "只安装更新的正式版本。"
    );
    Ok(())
}
pub fn check() -> Result<Value> {
    ensure!(configured(), "此构建未配置签名更新。");
    let repository = repo().unwrap();
    let mut response = crate::online::agent(false)
        .get(format!(
            "https://api.github.com/repos/{repository}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("无法读取 GitHub 发布信息。")?;
    let data: Value = serde_json::from_reader(response.body_mut().as_reader().take(2_000_000))?;
    ensure!(
        data["draft"] == false && data["prerelease"] == false,
        "没有可用的正式版。"
    );
    let version = data["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .context("版本标签无效。")?;
    if valid_new(version).is_err() {
        return Ok(Value::Null);
    }
    let assets = data["assets"].as_array().context("无法读取更新文件。")?;
    for name in ["RingKit.exe", "RingKit.exe.sig"] {
        ensure!(
            assets
                .iter()
                .any(|a| a["name"] == name && a["state"] == "uploaded"),
            "签名更新文件不完整。"
        );
    }
    Ok(json!(version))
}
fn verify(bytes: &[u8], version: &str, sig: &str, key: &[u8]) -> Result<()> {
    valid_new(version)?;
    let text = format!("RingKit-SF6/v{version}\n{:x}", Sha256::digest(bytes));
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(text.as_bytes(), &STANDARD.decode(sig.trim())?)
        .map_err(|_| anyhow::anyhow!("更新签名无效，未替换程序。"))
}
fn replace(exe: &Path, update: tempfile::NamedTempFile) -> Result<()> {
    let dir = exe.parent().context("程序目录不可用")?;
    let backup = tempfile::Builder::new()
        .prefix("RingKit-backup-")
        .tempdir_in(dir)?
        .into_path();
    let old = backup.join("RingKit.exe.bak");
    fs::rename(exe, &old).context("程序被占用，未替换。")?;
    if let Err(e) = update.persist_noclobber(exe) {
        if !exe.try_exists()? {
            fs::rename(&old, exe).with_context(|| format!("请从 {} 恢复程序。", old.display()))?;
        }
        bail!("未能安装更新：{}", e.error);
    }
    Ok(())
}
pub fn install(version: &str, report: &crate::transfer::Report) -> Result<()> {
    valid_new(version)?;
    ensure!(
        check()?.as_str() == Some(version),
        "发布版本已变化，请重新检查。"
    );
    let repo = repo().context("未设置发布仓库")?;
    let key = public_key().context("缺少更新公钥")?;
    let base = format!("https://github.com/{repo}/releases/download/v{version}/RingKit.exe");
    let mut sig = String::new();
    crate::online::agent(true)
        .get(format!("{base}.sig"))
        .call()?
        .body_mut()
        .as_reader()
        .take(512)
        .read_to_string(&mut sig)?;
    let exe = std::env::current_exe()?;
    let mut file = tempfile::NamedTempFile::new_in(exe.parent().unwrap())?;
    let mut response = crate::online::agent(true).get(&base).call()?;
    const LIMIT: u64 = 192 * 1024 * 1024;
    let size = response
        .headers()
        .get("content-length")
        .and_then(|l| l.to_str().ok()?.parse().ok())
        .unwrap_or(0);
    ensure!(size <= LIMIT, "更新文件过大。");
    let mut meter = crate::transfer::Meter::new(report, "更新程序", "RingKit.exe", size);
    let length = std::io::copy(
        &mut response.body_mut().as_reader().take(LIMIT + 1),
        &mut meter.wrap(file.as_file_mut()),
    )?;
    ensure!(
        length > 0 && length <= LIMIT && (size == 0 || size == length),
        "更新文件不完整。"
    );
    file.as_file().sync_all()?;
    verify(&fs::read(file.path())?, version, &sig, &key)?;
    replace(&exe, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn signed_portable_update() -> Result<()> {
        let random = ring::rand::SystemRandom::new();
        let doc = Ed25519KeyPair::generate_pkcs8(&random).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
        let text = format!("RingKit-SF6/v99.0.1\n{:x}", Sha256::digest(b"new"));
        let sig = STANDARD.encode(pair.sign(text.as_bytes()));
        let check = |b: &[u8], v: &str| verify(b, v, &sig, pair.public_key().as_ref());
        check(b"new", "99.0.1")?;
        assert!(check(b"tampered", "99.0.1").is_err());
        assert!(check(b"new", "99.0.2").is_err());
        assert!(valid_new("0.0.1").is_err());
        assert!(valid_new("99.0.1-beta").is_err());
        let d = tempfile::tempdir()?;
        let exe = d.path().join("app.exe");
        fs::write(&exe, b"old")?;
        let new = tempfile::NamedTempFile::new_in(d.path())?;
        fs::write(new.path(), b"new")?;
        replace(&exe, new)?;
        assert_eq!(fs::read(&exe)?, b"new");
        let backup = fs::read_dir(d.path())?
            .flatten()
            .find(|f| f.path().is_dir())
            .unwrap()
            .path();
        assert_eq!(fs::read(backup.join("RingKit.exe.bak"))?, b"old");
        Ok(())
    }
}
