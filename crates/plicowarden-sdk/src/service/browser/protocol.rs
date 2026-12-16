use super::{Approval, Browser, Notify, Reply};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_crypto::{
    EncString, KeyDecryptable, KeyEncryptable, SymmetricCryptoKey, SymmetricKeyAlgorithm,
};
use rsa::{PublicKey, pkcs8::DecodePublicKey, traits::PublicKeyParts};
use serde_json::{Value, json};
use std::{
    io,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::{oneshot, watch},
};
use uuid::Uuid;
use zeroize::Zeroizing;

struct Pending {
    id: Uuid,
    unlock: bool,
    answer: Option<Answer>,
}
type Answer = oneshot::Sender<Option<Zeroizing<Vec<u8>>>>;
#[derive(Clone)]
pub(super) struct Broker {
    pub user: Uuid,
    browser: Browser,
    server: String,
    notify: Notify,
    pending: Arc<Mutex<Option<Pending>>>,
    cancel: watch::Receiver<()>,
}

const UNLOCK: &str = "unlockWithBiometricsForUser";
const AUTH: &str = "authenticateWithBiometrics";
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn valid_time(m: &Value) -> bool {
    m["timestamp"]
        .as_u64()
        .is_some_and(|ts| now().abs_diff(ts) <= 10_000)
}

impl Broker {
    pub fn new(
        user: Uuid,
        browser: Browser,
        server: String,
        notify: Notify,
        mut cancel: watch::Receiver<()>,
    ) -> Self {
        cancel.mark_unchanged();
        Self {
            user,
            browser,
            server,
            notify,
            cancel,
            pending: Arc::default(),
        }
    }
    pub fn take(&self, id: Uuid) -> Option<(bool, Answer)> {
        let mut guard = self.pending.lock().ok()?;
        guard
            .as_mut()
            .filter(|pending| pending.id == id)
            .and_then(|pending| Some((pending.unlock, pending.answer.take()?)))
    }
    async fn approve(
        &self,
        unlock: bool,
        stream: &mut BufReader<UnixStream>,
    ) -> Option<Option<Zeroizing<Vec<u8>>>> {
        let id = Uuid::new_v4();
        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.pending.lock().ok()?;
            if guard.is_some() {
                return None;
            }
            *guard = Some(Pending {
                id,
                unlock,
                answer: Some(tx),
            });
        }
        (self.notify)(Reply::BrowserApproval(Approval {
            id,
            browser: self.browser,
            server: self.server.clone(),
            unlock,
        }));
        // EOF or a pipelined frame cancels this prompt. Keep any next frame buffered.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(45);
        let answer = tokio::select! {
            biased;
            _ = stream.fill_buf() => None,
            _ = tokio::time::sleep_until(deadline) => None,
            result = rx => result.ok().filter(|key|key.is_some()==unlock && tokio::time::Instant::now()<deadline),
        };
        *self.pending.lock().ok()? = None;
        (self.notify)(Reply::BrowserClosed(id));
        answer
    }

    async fn exchange(
        &self,
        stream: &mut BufReader<UnixStream>,
        session: &mut Option<Channel>,
        msg: Value,
    ) -> Option<Value> {
        let app = msg["appId"].as_str()?;
        Uuid::parse_str(app).ok()?;
        let body = &msg["message"];
        if body["command"] == "setupEncryption" {
            *session = None;
            if !valid_time(body) {
                return None;
            }
            if body["userId"] != self.user.to_string() {
                return Some(
                    json!({"command":"wrongUserId","appId":app,"messageId":body["messageId"]}),
                );
            }
            let der = STANDARD.decode(body["publicKey"].as_str()?).ok()?;
            let public = PublicKey::from_public_key_der(&der).ok()?;
            if public.n().bit_width_vartime() != 2048 || public.e_bytes().as_ref() != [1, 0, 1] {
                return None;
            }
            let secret = SymmetricCryptoKey::make(SymmetricKeyAlgorithm::Aes256CbcHmac);
            // Legacy extension protocol mandates OAEP-SHA1 with SPKI.
            let wrapped = public
                .oaep_encrypt::<sha1::Sha1>(secret.to_encoded().as_ref())
                .ok()?;
            *session = Some(Channel {
                app: app.to_owned(),
                secret,
                seen: Default::default(),
            });
            return Some(
                json!({"command":"setupEncryption","appId":app,"messageId":-1,"sharedSecret":STANDARD.encode(wrapped)}),
            );
        }
        let Some(channel) = session.as_mut() else {
            return Some(json!({"command":"invalidateEncryption","appId":app}));
        };
        if channel.app != app {
            return None;
        }
        let enc = body["encryptedString"]
            .as_str()
            .or_else(|| body.as_str())?
            .parse::<EncString>()
            .ok()?;
        if !matches!(enc, EncString::Aes256Cbc_HmacSha256_B64 { .. }) {
            return None;
        }
        let plain: Zeroizing<Vec<u8>> = Zeroizing::new(enc.decrypt_with_key(&channel.secret).ok()?);
        let m: Value = serde_json::from_slice(&plain).ok()?;
        let id = m["messageId"].as_u64()?;
        if !valid_time(&m)
            || m["userId"] != self.user.to_string()
            || channel.seen.len() >= 4096
            || !channel.seen.insert(id)
        {
            return None;
        }
        let command = m["command"].as_str()?;
        let mut key_b64 = None;
        let response = match command {
            "getBiometricsStatus" | "getBiometricsStatusForUser" => json!(0),
            UNLOCK | AUTH => {
                let result = self.approve(command == UNLOCK, stream).await;
                if command == UNLOCK
                    && let Some(Some(key)) = result.as_ref()
                {
                    key_b64 = Some(Zeroizing::new(STANDARD.encode(key.as_slice())));
                }
                json!(result.is_some())
            }
            _ => return None,
        };
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Response<'a> {
            command: &'a str,
            message_id: u64,
            timestamp: u64,
            response: Value,
            #[serde(skip_serializing_if = "Option::is_none")]
            user_key_b64: Option<&'a str>,
        }
        let plain = Zeroizing::new(
            serde_json::to_string(&Response {
                command,
                message_id: id,
                timestamp: now(),
                response,
                user_key_b64: key_b64.as_deref().map(String::as_str),
            })
            .ok()?,
        );
        let encrypted: EncString = plain.as_str().encrypt_with_key(&channel.secret).ok()?;
        Some(
            json!({"appId":app,"messageId":id,"message":{"encryptedString":encrypted.to_string(),"encryptionType":2}}),
        )
    }

    pub async fn serve(&self, stream: UnixStream) -> io::Result<()> {
        let mut cancel = self.cancel.clone();
        tokio::select! {
            biased;
            _ = cancel.changed() => Ok(()),
            result = self.run(stream) => result,
        }
    }

    async fn run(&self, mut stream: UnixStream) -> io::Result<()> {
        send(&mut stream, &json!({"command":"connected"})).await?;
        let mut stream = BufReader::new(stream);
        let mut session = None;
        loop {
            let mut header = [0; 4];
            stream.read_exact(&mut header).await?;
            let len = u32::from_ne_bytes(header) as usize;
            if !(1..=16384).contains(&len) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut data = vec![0; len];
            stream.read_exact(&mut data).await?;
            let frame = serde_json::from_slice(&data)?;
            let response = self
                .exchange(&mut stream, &mut session, frame)
                .await
                .ok_or(io::ErrorKind::InvalidData)?;
            if self.cancel.has_changed().unwrap_or(true) {
                return Ok(());
            }
            send(stream.get_mut(), &response).await?;
        }
    }
}

struct Channel {
    app: String,
    secret: SymmetricCryptoKey,
    seen: std::collections::HashSet<u64>,
}
async fn send(stream: &mut UnixStream, msg: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(msg)?;
    stream
        .write_all(&(bytes.len() as u32).to_ne_bytes())
        .await?;
    stream.write_all(&bytes).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::pkcs8::EncodePublicKey;
    use tokio::sync::mpsc;
    async fn receive(peer: &mut UnixStream) -> Value {
        let mut header = [0; 4];
        peer.read_exact(&mut header).await.unwrap();
        let n = u32::from_ne_bytes(header);
        let mut data = vec![0; n as usize];
        peer.read_exact(&mut data).await.unwrap();
        serde_json::from_slice(&data).unwrap()
    }
    #[tokio::test]
    async fn reject_stale_replayed_or_misdirected_requests_before_approval() {
        let user = Uuid::new_v4();
        let app = Uuid::new_v4().to_string();
        let (_stop, cancel) = watch::channel(());
        let broker = Broker::new(
            user,
            Browser::Chrome,
            "example.test".into(),
            Arc::new(|_| panic!("unexpected approval")),
            cancel,
        );
        let (_peer, host) = UnixStream::pair().unwrap();
        let mut stream = BufReader::new(host);
        let mut session = Some(Channel {
            app: app.clone(),
            secret: SymmetricCryptoKey::make(SymmetricKeyAlgorithm::Aes256CbcHmac),
            seen: [3].into_iter().collect(),
        });
        for (id, timestamp, account) in [(1, 0, user), (2, now(), Uuid::new_v4()), (3, now(), user)]
        {
            let body =
                json!({"command":UNLOCK,"timestamp":timestamp,"messageId":id,"userId":account});
            let secret = &session.as_ref().unwrap().secret;
            let enc: EncString = body.to_string().as_str().encrypt_with_key(secret).unwrap();
            let frame = json!({"appId":app,"message":{"encryptedString":enc.to_string()}});
            assert!(
                broker
                    .exchange(&mut stream, &mut session, frame)
                    .await
                    .is_none()
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn extension_round_trip() {
        let user = Uuid::new_v4();
        let app = Uuid::new_v4();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (stop, cancel) = watch::channel(());
        let broker = Broker::new(
            user,
            Browser::Chrome,
            "example.test".into(),
            Arc::new(move |reply| tx.send(reply).ok().unwrap()),
            cancel,
        );
        let (mut peer, host) = UnixStream::pair().unwrap();
        let server = broker.clone();
        let task = tokio::spawn(async move { server.serve(host).await });
        assert_eq!(receive(&mut peer).await["command"], "connected");
        let private = rsa::PrivateKey::new(&mut rand::rng(), 2048).unwrap();
        let public = private.to_public_key().to_public_key_der().unwrap();
        let mut setup = json!({"appId":app,"message":{"command":"setupEncryption","timestamp":now(),"userId":Uuid::new_v4(),"messageId":0,"publicKey":STANDARD.encode(public.as_bytes())}});
        send(&mut peer, &setup).await.unwrap();
        assert_eq!(receive(&mut peer).await["command"], "wrongUserId");
        setup["message"]["userId"] = json!(user);
        send(&mut peer, &setup).await.unwrap();
        let wrapped = receive(&mut peer).await;
        let raw = private
            .oaep_decrypt::<sha1::Sha1>(
                &STANDARD
                    .decode(wrapped["sharedSecret"].as_str().unwrap())
                    .unwrap(),
            )
            .unwrap();
        let secret = SymmetricCryptoKey::try_from(STANDARD.encode(raw)).unwrap();
        let request = |id, command: &str| {
            let body = json!({"messageId":id,"command":command,"timestamp":now(),"userId":user});
            let enc: EncString = body.to_string().as_str().encrypt_with_key(&secret).unwrap();
            json!({"appId":app,"message":{"encryptedString":enc.to_string(),"encryptionType":2}})
        };
        let decrypt = |frame: Value| {
            let enc: EncString = frame["message"]["encryptedString"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap();
            let data: Vec<u8> = enc.decrypt_with_key(&secret).unwrap();
            serde_json::from_slice::<Value>(&data).unwrap()
        };
        send(&mut peer, &request(1, "getBiometricsStatus"))
            .await
            .unwrap();
        assert_eq!(decrypt(receive(&mut peer).await)["response"], 0);
        for id in 2..=6 {
            send(&mut peer, &request(id, if id == 3 { AUTH } else { UNLOCK }))
                .await
                .unwrap();
            let Some(Reply::BrowserApproval(a)) = rx.recv().await else {
                panic!()
            };
            assert_eq!(a.unlock, id != 3);
            assert!(broker.take(Uuid::new_v4()).is_none());
            match id {
                2 => drop(broker.take(a.id).unwrap()),
                3 | 4 => {
                    let (unlock, tx) = broker.take(a.id).unwrap();
                    assert_eq!(unlock, id == 4);
                    tx.send(unlock.then(|| Zeroizing::new(vec![42; 64])))
                        .unwrap();
                }
                5 => tokio::time::advance(Duration::from_secs(46)).await,
                _ => {
                    stop.send_replace(());
                    break;
                }
            }
            let frame = receive(&mut peer).await;
            assert!(!frame.to_string().contains(&STANDARD.encode([42; 64])));
            let reply = decrypt(frame);
            assert_eq!(reply["response"], matches!(id, 3 | 4));
            assert_eq!(reply["messageId"], id);
            if id == 4 {
                assert_eq!(reply["userKeyB64"], STANDARD.encode([42; 64]));
            } else {
                assert!(reply.get("userKeyB64").is_none());
            }
            assert!(matches!(rx.recv().await,Some(Reply::BrowserClosed(k)) if k==a.id));
            assert!(broker.take(a.id).is_none());
        }
        task.await.unwrap().unwrap();
        assert_eq!(peer.read(&mut [0]).await.unwrap(), 0);
    }
}
