//! Nexus SSO v2. The browser sees only the request UUID and public application slug.
use anyhow::{bail, ensure, Context, Result};
use rustls_platform_verifier::BuilderVerifierExt;
use serde_json::{json, Value};
use std::{
    io::ErrorKind,
    net::{TcpStream, ToSocketAddrs},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tungstenite::{client::client_with_config, protocol::WebSocketConfig, Message};

static LOGIN: Mutex<()> = Mutex::new(());
static CANCEL: AtomicBool = AtomicBool::new(false);
pub fn cancel() {
    CANCEL.store(true, Ordering::Release);
}
pub fn check_cancel() -> Result<()> {
    ensure!(!CANCEL.load(Ordering::Acquire), "已取消授权");
    Ok(())
}
fn slug() -> Option<&'static str> {
    option_env!("RINGKIT_NEXUS_SLUG").filter(|x| {
        !x.is_empty()
            && x.len() <= 80
            && x.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    })
}
pub fn mode() -> &'static str {
    if cfg!(feature = "nexus-testing") {
        "testing"
    } else if slug().is_some() {
        "sso"
    } else {
        "local"
    }
}
enum Reply {
    Connected(String),
    Key(String),
}
fn parse(text: &str, started: bool) -> Result<Reply> {
    let msg: Value =
        serde_json::from_str(text).map_err(|_| anyhow::anyhow!("N 网授权响应无效。"))?;
    ensure!(msg["success"] == true, "授权未通过，请重新登录。");
    let data = &msg["data"];
    if let Some(t) = data["connection_token"].as_str().filter(|x| !x.is_empty()) {
        return Ok(Reply::Connected(t.to_owned()));
    }
    if started {
        if let Some(k) = data["api_key"].as_str().filter(|x| !x.is_empty()) {
            return Ok(Reply::Key(k.to_owned()));
        }
    }
    bail!("N 网授权响应无效。")
}
fn connect(
) -> Result<tungstenite::WebSocket<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>> {
    const HOST: &str = "sso.nexusmods.com";
    let config = rustls::ClientConfig::builder_with_provider(
        rustls::crypto::ring::default_provider().into(),
    )
    .with_safe_default_protocol_versions()?
    .with_platform_verifier()?
    .with_no_client_auth();
    let conn = rustls::ClientConnection::new(config.into(), HOST.try_into()?)?;
    let mut socket = None;
    for addr in (HOST, 443).to_socket_addrs()?.take(4) {
        check_cancel()?;
        if let Ok(tcp) = TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
            socket = Some(tcp);
            break;
        }
    }
    let tcp = socket.context("无法连接 N 网授权服务。")?;
    tcp.set_read_timeout(Some(Duration::from_secs(10)))?;
    tcp.set_write_timeout(Some(Duration::from_secs(10)))?;
    let stream = rustls::StreamOwned::new(conn, tcp);
    let mut cfg = WebSocketConfig::default();
    cfg.max_message_size = Some(32 * 1024);
    cfg.max_frame_size = Some(32 * 1024);
    let (mut ws, _) = client_with_config("wss://sso.nexusmods.com/", stream, Some(cfg))
        .map_err(|_| anyhow::anyhow!("SSO 服务不可用。"))?;
    ws.get_mut()
        .sock
        .set_read_timeout(Some(Duration::from_millis(750)))?;
    Ok(ws)
}
pub fn login(root: &Path) -> Result<Value> {
    ensure!(mode() == "sso", "此版本尚未启用 N 网授权。");
    let slug = slug().context("缺少应用标识")?;
    let _lock = LOGIN
        .try_lock()
        .map_err(|_| anyhow::anyhow!("已有登录请求"))?;
    CANCEL.store(false, Ordering::Release);
    let id = uuid::Uuid::new_v4().to_string();
    let mut token: Option<String> = None;
    let until = Instant::now() + Duration::from_secs(180);
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(700));
        }
        check_cancel()?;
        let Ok(mut ws) = connect() else { continue };
        let request = json!({"id":id,"token":token,"protocol":2}).to_string();
        if ws.send(Message::Text(request.into())).is_err() {
            continue;
        }
        loop {
            check_cancel()?;
            ensure!(Instant::now() < until, "授权超时，请重试。");
            match ws.read() {
                Ok(Message::Text(text)) => match parse(text.as_str(), token.is_some())? {
                    Reply::Connected(next) => {
                        check_cancel()?;
                        if token.is_none() {
                            crate::open(&format!(
                                "https://www.nexusmods.com/sso?id={id}&application={slug}"
                            ))?;
                        }
                        token = Some(next);
                    }
                    Reply::Key(key) => {
                        check_cancel()?;
                        let _ = ws.close(None);
                        return crate::nexus::account(root, "authorized", &json!({"key":key}));
                    }
                },
                Ok(Message::Close(_)) => break,
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    continue
                }
                Err(_) => break,
            }
        }
    }
    check_cancel()?;
    bail!("N 网授权连接中断，请重试。")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn response_order_and_redaction() {
        assert!(matches!(
            parse(
                r#"{"success":true,"data":{"connection_token":"session"}}"#,
                false
            ),
            Ok(Reply::Connected(_))
        ));
        let key = r#"{"success":true,"data":{"api_key":"fixture"}}"#;
        assert!(parse(key, false).is_err());
        assert!(matches!(parse(key,true),Ok(Reply::Key(k)) if k=="fixture"));
        assert!(!parse(r#"{"success":false,"error":"sensitive"}"#, true)
            .err()
            .unwrap()
            .to_string()
            .contains("sensitive"));
    }
}
