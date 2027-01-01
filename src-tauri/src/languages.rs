use crate::{
    library::{read, save},
    online::protect,
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::LazyLock,
    time::Duration,
};

fn key_path(root: &Path, provider: &str) -> Result<PathBuf> {
    ensure!(matches!(provider, "deepl" | "azure"), "翻译接口无效");
    Ok(root.join(format!("translate-{provider}.key")))
}
pub fn config(root: &Path) -> Result<Value> {
    Ok(json!({"deepl":key_path(root,"deepl")?.is_file(),"azure":key_path(root,"azure")?.is_file()}))
}
pub fn configure(root: &Path, provider: &str, key: &str, region: &str) -> Result<Value> {
    let path = key_path(root, provider)?;
    let key = key.trim();
    let region = region.trim().to_ascii_lowercase();
    if key.is_empty() {
        if path.try_exists()? {
            fs::remove_file(path)?
        }
    } else {
        ensure!(
            key.len() <= 256 && key.bytes().all(|c| c.is_ascii_graphic()),
            "请检查密钥格式"
        );
        if provider == "deepl" {
            ensure!(
                key.ends_with(":fx"),
                "请使用以 :fx 结尾的 DeepL API Free 密钥。"
            );
        }
        if provider == "azure" {
            ensure!(
                region.len() < 48
                    && region
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
                "请填写 Azure 区域代码"
            );
        }
        let secret = json!({"key":key,"region":region}).to_string();
        save(&path, &protect(secret.as_bytes(), true)?)?;
    }
    config(root)
}

static CLIENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(9)))
        .timeout_connect(Some(Duration::from_secs(4)))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent(concat!("RingKit/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
});

fn decode(provider: &str, status: u16, data: &Value) -> Result<String> {
    if status == 456
        || data["error"]["code"] == 403001
        || (provider == "memory"
            && (data["quotaFinished"] == true
                || data["responseStatus"] == 429
                || data["responseData"]["translatedText"]
                    .as_str()
                    .is_some_and(|s| {
                        s.trim_start()
                            .to_ascii_uppercase()
                            .starts_with("MYMEMORY WARNING")
                    })))
    {
        bail!("翻译额度已用完")
    }
    if status == 429 {
        bail!("翻译接口限流")
    }
    if matches!(status, 401 | 403) {
        bail!("翻译授权无效")
    }
    ensure!(status == 200, "翻译接口暂不可用");
    let result = match provider {
        "deepl" => &data["translations"][0]["text"],
        "azure" => &data[0]["translations"][0]["text"],
        "memory" if data["responseStatus"] == 200 => &data["responseData"]["translatedText"],
        _ => bail!("未返回译文"),
    };
    Ok(result
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("未返回译文")?
        .to_owned())
}

fn request(root: &Path, provider: &str, text: &str) -> Result<String> {
    let response = if provider == "memory" {
        let mut url = tauri::Url::parse("https://api.mymemory.translated.net/get")?;
        url.query_pairs_mut()
            .append_pair("q", text)
            .append_pair("langpair", "en|zh-CN");
        CLIENT.get(url.as_str()).call()
    } else {
        let encrypted: Vec<u8> = read(&key_path(root, provider)?)?;
        let creds: Value = serde_json::from_slice(&protect(&encrypted, false)?)?;
        let key = creds["key"].as_str().context("翻译授权无效")?;
        if provider == "deepl" {
            CLIENT
                .post("https://api-free.deepl.com/v2/translate")
                .header("Authorization", format!("DeepL-Auth-Key {key}"))
                .header("Content-Type", "application/json")
                .send(json!({"text":[text],"source_lang":"EN","target_lang":"ZH-HANS"}).to_string())
        } else {
            let region = creds["region"].as_str().unwrap_or("");
            let mut builder=CLIENT.post("https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&from=en&to=zh-Hans")
              .header("Ocp-Apim-Subscription-Key",key)
              .header("Content-Type","application/json; charset=UTF-8");
            if !region.is_empty() && region != "global" {
                builder = builder.header("Ocp-Apim-Subscription-Region", region)
            }
            builder.send(json!([{"Text":text}]).to_string())
        }
    };
    let mut response = response.map_err(|_| anyhow::anyhow!("翻译连接失败"))?;
    let status = response.status().as_u16();
    let data: Value =
        serde_json::from_reader(response.body_mut().as_reader().take(500_000)).unwrap_or_default();
    decode(provider, status, &data)
}

// MyMemory's limit is in UTF-8 bytes. Prefer a sentence boundary over a split word.
fn segment(text: &str) -> usize {
    if text.len() <= 480 {
        return text.len();
    }
    let mut end = 480;
    while !text.is_char_boundary(end) {
        end -= 1
    }
    let part = &text[..end];
    part.rmatch_indices(['\n', '.', '!', '?'])
        .find(|(n, _)| *n >= 200 && part[n + 1..].starts_with(char::is_whitespace))
        .map(|(n, _)| n + 1)
        .or_else(|| part.rfind(char::is_whitespace).filter(|n| *n > 100))
        .unwrap_or(end)
}
pub fn translate(root: &Path, provider: &str, text: &str) -> Result<Value> {
    ensure!(
        !text.trim().is_empty() && text.len() <= 5000,
        "翻译内容过长或为空。"
    );
    let mut rest = text.trim();
    let mut result = String::new();
    while !rest.is_empty() {
        let end = if provider == "memory" {
            segment(rest)
        } else {
            rest.len()
        };
        result.push_str(&request(root, provider, rest[..end].trim())?);
        rest = rest[end..].trim_start();
    }
    Ok(json!(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn providers() -> Result<()> {
        for (p, data) in [
            ("azure", json!([{"translations":[{"text":"夏装"}]}])),
            ("deepl", json!({"translations":[{"text":"夏装"}]})),
            (
                "memory",
                json!({"responseStatus":200,"responseData":{"translatedText":"夏装"}}),
            ),
        ] {
            assert_eq!(decode(p, 200, &data)?, "夏装");
            assert!(decode(p, 200, &Value::Null).is_err());
            assert!(decode(p, 429, &Value::Null)
                .unwrap_err()
                .to_string()
                .contains("限流"));
        }
        for (p, status, data) in [
            ("deepl", 456, Value::Null),
            ("azure", 403, json!({"error":{"code":403001}})),
            ("memory", 200, json!({"quotaFinished":true})),
            (
                "memory",
                200,
                json!({"responseStatus":200,"responseData":{"translatedText":"MYMEMORY WARNING: quota exhausted"}}),
            ),
        ] {
            assert!(decode(p, status, &data)
                .unwrap_err()
                .to_string()
                .contains("额度"));
        }
        let d = tempfile::tempdir()?;
        assert!(configure(d.path(), "deepl", "not-a-free-key", "").is_err());
        assert!(configure(d.path(), "other", "test", "").is_err());
        assert_eq!(
            configure(d.path(), "azure", "local-fixture", "global")?,
            json!({"azure":true,"deepl":false})
        );
        assert_eq!(configure(d.path(), "azure", "", "")?["azure"], false);
        Ok(())
    }
}
