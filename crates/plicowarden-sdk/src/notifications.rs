//! Authenticated Bitwarden SignalR wakeups. Payloads never replace API reads.
use crate::cache;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::header},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Signal {
    Connected,
    AuthRequest,
    VaultChanged,
}

pub(crate) struct Task {
    pub(crate) receiver: mpsc::Receiver<Signal>,
    handle: tokio::task::JoinHandle<()>,
}
impl Drop for Task {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

pub(crate) fn spawn(url: String, state: Arc<cache::State>) -> Task {
    let (sender, receiver) = mpsc::channel(8);
    let handle = tokio::spawn(async move {
        let mut retry = std::time::Duration::from_secs(5);
        loop {
            let Some(token) = state.access_token().await else {
                tokio::time::sleep(retry).await;
                retry = (retry * 2).min(std::time::Duration::from_secs(60));
                continue;
            };
            if run_connection(&url, token, &sender).await.is_ok() {
                retry = std::time::Duration::from_secs(5);
            }
            tokio::time::sleep(retry).await;
            retry = (retry * 2).min(std::time::Duration::from_secs(60));
        }
    });
    Task { receiver, handle }
}

async fn run_connection(
    url: &str,
    token: Zeroizing<String>,
    sender: &mpsc::Sender<Signal>,
) -> Result<(), ()> {
    let websocket_url = websocket_url(url)?;
    let mut request = websocket_url.into_client_request().map_err(|_| ())?;
    let authorization = Zeroizing::new(format!("Bearer {}", token.as_str()));
    request.headers_mut().insert(
        header::AUTHORIZATION,
        authorization.as_str().parse().map_err(|_| ())?,
    );
    drop(token);
    let (mut socket, _) = connect_async(request).await.map_err(|_| ())?;
    socket
        .send(Message::Text(
            "{\"protocol\":\"messagepack\",\"version\":1}\u{1e}".into(),
        ))
        .await
        .map_err(|_| ())?;
    let Ok(Some(handshake)) = tokio::time::timeout(Duration::from_secs(15), socket.next()).await
    else {
        return Err(());
    };
    match handshake.map_err(|_| ())? {
        Message::Text(value) if value.trim_end_matches('\u{1e}') == "{}" => {}
        Message::Binary(value) if value.as_ref() == b"{}\x1e" => {}
        _ => return Err(()),
    }
    sender.send(Signal::Connected).await.map_err(|_| ())?;
    // A SignalR ping is a length-prefixed MessagePack [6].
    let mut ping = tokio::time::interval(Duration::from_secs(15));
    ping.tick().await;
    let mut deadline = tokio::time::Instant::now() + Duration::from_secs(90);
    loop {
        let message = tokio::select! {
            _ = tokio::time::sleep_until(deadline) => return Ok(()),
            _ = ping.tick() => {
                socket.send(Message::Binary(vec![2,0x91,6].into())).await.map_err(|_| ())?;
                continue;
            }
            message = socket.next() => message,
        };
        let Some(message) = message else {
            return Ok(());
        };
        deadline = tokio::time::Instant::now() + Duration::from_secs(90);
        match message.map_err(|_| ())? {
            Message::Binary(bytes) => {
                let events = signals(&bytes);
                if events.vault {
                    sender.send(Signal::VaultChanged).await.map_err(|_| ())?;
                }
                if events.auth {
                    sender.send(Signal::AuthRequest).await.map_err(|_| ())?;
                }
            }
            Message::Ping(bytes) => socket.send(Message::Pong(bytes)).await.map_err(|_| ())?,
            Message::Close(_) => return Ok(()),
            _ => {}
        }
    }
}

fn websocket_url(url: &str) -> Result<String, ()> {
    let mut url = url::Url::parse(url).map_err(|_| ())?;
    let scheme = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        "wss" | "ws" => return Ok(url.into()),
        _ => return Err(()),
    };
    url.set_scheme(scheme).map_err(|_| ())?;
    Ok(url.into())
}

#[derive(Default, Debug, PartialEq)]
struct Signals {
    vault: bool,
    auth: bool,
}

fn signals(mut bytes: &[u8]) -> Signals {
    let mut events = Signals::default();
    while !bytes.is_empty() {
        let Some((length, prefix)) = frame_length(bytes) else {
            break;
        };
        let Some(frame) = bytes.get(prefix..prefix.saturating_add(length)) else {
            break;
        };
        // Bitwarden PushType: vault/folder, organization and policy changes.
        match push_type(frame) {
            Some(0..=10 | 17..=19 | 25) => events.vault = true,
            Some(15) => events.auth = true,
            _ => {}
        }
        bytes = &bytes[prefix + length..];
    }
    events
}

fn frame_length(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut value = 0usize;
    for (index, byte) in bytes.iter().copied().take(5).enumerate() {
        value |= usize::from(byte & 0x7f) << (index * 7);
        if byte & 0x80 == 0 {
            return Some((value, index + 1));
        }
    }
    None
}

fn push_type(frame: &[u8]) -> Option<u64> {
    let Ok(Value::Array(message)) = rmp_serde::from_slice::<Value>(frame) else {
        return None;
    };
    if message.first().and_then(Value::as_u64) != Some(1)
        || message.get(3).and_then(Value::as_str) != Some("ReceiveMessage")
    {
        return None;
    }
    message
        .get(4)
        .and_then(Value::as_array)
        .and_then(|arguments| arguments.first())
        .and_then(Value::as_object)
        .and_then(|notification| {
            notification
                .get("type")
                .or_else(|| notification.get("Type"))
        })
        .and_then(Value::as_u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(value: Value) -> Vec<u8> {
        let payload = rmp_serde::to_vec(&value).unwrap();
        let mut length = payload.len();
        let mut result = Vec::new();
        loop {
            let mut byte = (length & 0x7f) as u8;
            length >>= 7;
            if length > 0 {
                byte |= 0x80;
            }
            result.push(byte);
            if length == 0 {
                break;
            }
        }
        result.extend(payload);
        result
    }

    #[test]
    fn signalr_coalesces_vault_changes_without_losing_auth_requests() {
        let ping = frame(serde_json::json!([6]));
        let sync = frame(serde_json::json!([1, {}, null, "ReceiveMessage", [{"type": 0}]]));
        let auth = frame(serde_json::json!([1, {}, null, "ReceiveMessage", [{"Type": 15}]]));
        assert_eq!(signals(&ping), Signals::default());
        assert_eq!(
            signals(&sync),
            Signals {
                vault: true,
                auth: false
            }
        );
        assert_eq!(
            signals(&auth),
            Signals {
                vault: false,
                auth: true
            }
        );
        assert_eq!(
            signals(&[ping, sync.clone(), auth, sync].concat()),
            Signals {
                vault: true,
                auth: true
            }
        );
        assert_eq!(signals(&[0x81]), Signals::default());
        assert_eq!(
            signals(&frame(
                serde_json::json!([1, {}, null, "ReceiveMessage", [{"Type": 12}]])
            )),
            Signals::default()
        );
    }

    #[test]
    fn notification_http_urls_are_upgraded_to_websocket_urls() {
        assert_eq!(
            websocket_url("https://notifications.example.test/hub").unwrap(),
            "wss://notifications.example.test/hub"
        );
        assert_eq!(
            websocket_url("ws://localhost:8080/hub").unwrap(),
            "ws://localhost:8080/hub"
        );
        assert!(websocket_url("file:///tmp/hub").is_err());
    }

    #[tokio::test]
    async fn websocket_handshake_emits_connected_and_auth_request_signals() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            assert!(matches!(socket.next().await, Some(Ok(Message::Text(text)))
                if text == "{\"protocol\":\"messagepack\",\"version\":1}\u{1e}"));
            socket.send(Message::Text("{}\u{1e}".into())).await.unwrap();
            socket
                .send(Message::Binary(
                    frame(serde_json::json!([
                        1,
                        {},
                        null,
                        "ReceiveMessage",
                        [{"type": 15}]
                    ]))
                    .into(),
                ))
                .await
                .unwrap();
            socket
                .send(Message::Binary(
                    frame(serde_json::json!([1, {}, null, "ReceiveMessage", [{"Type": 5}]])).into(),
                ))
                .await
                .unwrap();
            socket.close(None).await.unwrap();
        });
        let (sender, mut receiver) = mpsc::channel(3);
        run_connection(
            &format!("ws://{address}/hub"),
            Zeroizing::new("synthetic-access-token".into()),
            &sender,
        )
        .await
        .unwrap();
        assert_eq!(receiver.recv().await, Some(Signal::Connected));
        assert_eq!(receiver.recv().await, Some(Signal::AuthRequest));
        assert_eq!(receiver.recv().await, Some(Signal::VaultChanged));
        server.await.unwrap();
    }
}
