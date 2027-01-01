use crate::{
    library::{read, save},
    online::{agent, protect},
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{webview::NewWindowResponse, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const PORTAL: &str = "https://www.nexusmods.com/settings/api-keys";
pub fn signin(main: &WebviewWindow) -> Result<()> {
    if let Some(w) = main.app_handle().get_webview_window("nexus-login") {
        w.show()?;
        w.unminimize()?;
        w.set_focus()?;
        return Ok(());
    }
    // The Nexus login page and the confirmation window use the same WebView2
    // profile. No page injection, password access or cookie export.
    WebviewWindowBuilder::new(
        main.app_handle(),
        "nexus-login",
        WebviewUrl::External(PORTAL.parse()?),
    )
    .title("登录 Nexus Mods · 复制个人 API Key 后返回 RingKit")
    .inner_size(980., 740.)
    .center()
    .on_navigation(|u| {
        u.scheme() == "https"
            && u.host_str()
                .is_some_and(|h| h == "nexusmods.com" || h.ends_with(".nexusmods.com"))
    })
    .on_new_window(|_, _| NewWindowResponse::Deny)
    .on_download(|_, _| false)
    .build()?;
    Ok(())
}

#[derive(Default, Clone)]
pub struct Access {
    pub adult: bool,
    pub blur: bool,
    blocked_tags: Vec<String>,
    blocked_authors: Vec<String>,
    root: PathBuf,
}
fn id_str(v: &Value) -> String {
    v.as_u64()
        .map(|n| n.to_string())
        .unwrap_or_else(|| v.as_str().unwrap_or_default().to_owned())
}
fn blocked(data: &Value, field: &str) -> Vec<String> {
    data[field]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| id_str(&x["id"]))
        .filter(|id| !id.is_empty())
        .collect()
}
impl Access {
    fn new(root: &Path, prefs: &Value, enabled: bool) -> Self {
        Self {
            adult: enabled && prefs["adult"] == true,
            blur: prefs["blur_adult_images"] != false,
            blocked_tags: blocked(prefs, "blocked_tags"),
            blocked_authors: blocked(prefs, "blocked_authors"),
            root: root.into(),
        }
    }
    pub fn visible(&self, m: &Value) -> bool {
        m["gameId"] == 5329
            && (m["adultContent"] == false || (self.adult && m["adultContent"] == true))
            && !self
                .blocked_authors
                .contains(&id_str(&m["uploader"]["memberId"]))
            && !m["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|t| self.blocked_tags.contains(&id_str(&t["id"])))
    }
    pub fn listing(&self, m: &Value) -> Option<Value> {
        if !self.visible(m) {
            return None;
        }
        let mut item = m.clone();
        if self.blur && m["adultContent"] == true {
            item["pictureUrl"] = json!("");
            item["thumbnailUrl"] = json!("");
        }
        Some(item)
    }
    pub fn graph(&self, query: String, limit: u64) -> Result<Value> {
        let mut req = agent(false)
            .post("https://api.nexusmods.com/v2/graphql")
            .header("Content-Type", "application/json")
            .header("Application-Name", "RingKit")
            .header("Application-Version", env!("CARGO_PKG_VERSION"));
        if self.adult {
            req = req.header("apikey", stored(&self.root)?)
        }
        let mut res = req
            .send(json!({"query":query}).to_string())
            .map_err(|_| anyhow::anyhow!("无法读取 N 网内容，请检查网络或重新验证账号。"))?;
        Ok(serde_json::from_reader(
            res.body_mut().as_reader().take(limit),
        )?)
    }
}

static ACTIVE: Mutex<Option<(Instant, Access)>> = Mutex::new(None);
static CHANGE: Mutex<()> = Mutex::new(());
pub fn access(root: &Path) -> Access {
    ACTIVE
        .lock()
        .ok()
        .and_then(|a| {
            a.as_ref()
                .filter(|(at, x)| x.root == root && at.elapsed() < Duration::from_secs(1800))
                .map(|(_, x)| x.clone())
        })
        .unwrap_or_default()
}
pub fn keypath(root: &Path) -> PathBuf {
    root.join(if cfg!(feature = "nexus-testing") {
        "nexus.key"
    } else {
        "nexus-sso.key"
    })
}
pub(crate) fn stored(root: &Path) -> Result<String> {
    let data = fs::read(keypath(root)).context("请先在设置中连接 N 网")?;
    String::from_utf8(protect(&data, false)?).map_err(|_| anyhow::anyhow!("请重新连接 N 网账号"))
}
fn fetch(key: &str, path: &str) -> Result<Value> {
    ensure!(
        (8..=4096).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic()),
        "请粘贴完整的个人 API Key。"
    );
    let res = agent(false)
        .get(format!("https://api.nexusmods.com/{path}"))
        .header("Application-Name", "RingKit")
        .header("Application-Version", env!("CARGO_PKG_VERSION"))
        .header("apikey", key)
        .call();
    let mut response = match res {
        Ok(res) => res,
        Err(ureq::Error::StatusCode(401 | 403)) => {
            bail!("N 网未接受此授权，请重新连接账号。")
        }
        Err(ureq::Error::StatusCode(429)) => bail!("N 网请求过多，请稍后重试。"),
        Err(_) => bail!("连接 N 网失败，请检查网络后重试。"),
    };
    serde_json::from_reader(response.body_mut().as_reader().take(1_000_000))
        .context("N 网账号信息暂不可用。")
}
fn profile(user: &Value, prefs: &Value, active: &Access) -> Result<Value> {
    let uid = id_str(&user["user_id"]);
    let name = user["name"].as_str().context("未能读取 N 网用户名")?;
    ensure!(!uid.is_empty() && !name.is_empty(), "未能验证 N 网账号");
    // Never forward the validation response: it also contains the key and email.
    Ok(
        json!({"id":uid,"name":name,"premium":user["is_premium"]==true||user["is_premium?"]==true,
        "allowed":prefs["adult"].as_bool(),"adult":active.adult,"blur":active.blur}),
    )
}
pub fn account(root: &Path, op: &str, v: &Value) -> Result<Value> {
    handle_account(root, op, v, fetch)
}
fn handle_account(
    root: &Path,
    op: &str,
    v: &Value,
    get: impl Fn(&str, &str) -> Result<Value>,
) -> Result<Value> {
    let _change = CHANGE
        .lock()
        .map_err(|_| anyhow::anyhow!("请重启 RingKit"))?;
    let keypath = self::keypath(root);
    let path = root.join(if cfg!(feature = "nexus-testing") {
        "nexus-account.json"
    } else {
        "nexus-sso-account.json"
    });
    if op == "disconnect" {
        *ACTIVE.lock().unwrap() = None;
        if keypath.try_exists()? {
            fs::remove_file(keypath)?;
        }
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
        return Ok(Value::Null);
    }
    let replace = matches!(op, "token" | "authorized");
    if !replace {
        *ACTIVE.lock().unwrap() = None;
    }
    if op == "account" && !keypath.try_exists()? {
        return Ok(Value::Null);
    }
    let key = if replace {
        v["key"].as_str().unwrap_or("").trim().to_string()
    } else {
        stored(root)?
    };
    // A local opt-out must survive even when the network is offline.
    if op == "adult" && v["enabled"] == false {
        save(&path, &json!({"enabled":false}))?;
    }
    let user = get(&key, "v1/users/validate.json")?;
    let uid = id_str(&user["user_id"]);
    let requested = if op == "adult" {
        v["enabled"].as_bool().context("请确认显示选项")?
    } else {
        read::<Value>(&path).is_ok_and(|x| x["account"] == uid && x["enabled"] == true)
    };
    let raw = get(&key, "v3/content-settings").unwrap_or(Value::Null);
    let prefs = &raw["data"];
    let permissions = Access::new(root, prefs, requested);
    let public = profile(&user, prefs, &permissions)?;
    if op == "authorized" {
        crate::sso::check_cancel()?;
    }
    if replace {
        let mut tmp = tempfile::NamedTempFile::new_in(root)?;
        tmp.write_all(&protect(key.as_bytes(), true)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&keypath)?;
    }
    if op == "adult" || replace || prefs["adult"] == false && requested {
        save(&path, &json!({"account":uid,"enabled":permissions.adult}))?;
    }
    *ACTIVE.lock().unwrap() = Some((Instant::now(), permissions));
    Ok(public)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn connection_lifecycle() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mock = |key: &str, endpoint: &str| -> Result<Value> {
            ensure!(key == "test-only", "invalid");
            match endpoint {
                "v1/users/validate.json" => {
                    Ok(json!({"user_id":123,"name":"Player","is_premium?":true}))
                }
                "v3/content-settings" => {
                    Ok(json!({"data":{"adult":true,"blur_adult_images":false}}))
                }
                _ => bail!("unexpected endpoint"),
            }
        };
        let call = |op: &str, v: Value| handle_account(root, op, &v, mock);
        let p = call("token", json!({"key":"test-only"}))?;
        assert_eq!(p["premium"], true);
        assert_eq!(p["adult"], false);
        assert_ne!(fs::read(keypath(root))?, b"test-only");
        assert!(call("token", json!({"key":"rejected"})).is_err());
        call("adult", json!({"enabled":true}))?;
        assert_eq!(call("account", Value::Null)?["adult"], true);
        assert!(
            handle_account(root, "adult", &json!({"enabled":false}), |_, _| bail!(
                "offline"
            ))
            .is_err()
        );
        assert_eq!(call("account", Value::Null)?["adult"], false);
        call("disconnect", Value::Null)?;
        assert!(call("account", Value::Null)?.is_null());
        assert!(!keypath(root).exists());
        Ok(())
    }
    #[test]
    fn permissions_and_identity() -> Result<()> {
        let root = tempfile::tempdir()?;
        let m = json!({"gameId":5329,"adultContent":true,"pictureUrl":"hidden","tags":[{"id":3}],"uploader":{"memberId":4}});
        assert!(!Access::default().visible(&m));
        assert!(!Access::new(root.path(), &Value::Null, true).visible(&m));
        let allowed = json!({"adult":true,"blur_adult_images":true});
        assert!(!Access::new(root.path(), &allowed, false).visible(&m));
        let access = Access::new(root.path(), &allowed, true);
        assert_eq!(access.listing(&m).unwrap()["pictureUrl"], "");
        for data in [
            json!({"adult":true,"blocked_tags":[{"id":"3"}]}),
            json!({"adult":true,"blocked_authors":[{"id":"4"}]}),
        ] {
            assert!(!Access::new(root.path(), &data, true).visible(&m));
        }
        let user = json!({"name":"test","user_id":321,"is_premium":true,"key":"private","email":"private"});
        let p = profile(&user, &allowed, &access)?;
        assert_eq!(p["premium"], true);
        assert!(!p.to_string().contains("private"));
        assert!(account(root.path(), "token", &json!({"key":"bad"})).is_err());
        assert!(!root.path().join("nexus.key").exists());
        Ok(())
    }
}
