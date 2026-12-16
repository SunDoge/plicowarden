//! Session-only bridge for Bitwarden's Chromium native messaging protocol.
//! The browser helper relays framed ciphertext. Only this worker can issue a key.
use super::VaultService;
use crate::Reply;
use std::sync::Arc;
use zeroize::Zeroizing;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod native;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod protocol;

pub const SUPPORTED: bool = cfg!(any(target_os = "linux", target_os = "macos"));
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Browser {
    Chrome,
    Chromium,
    Brave,
    Edge,
}
impl Browser {
    pub fn name(self) -> &'static str {
        match self {
            Self::Chrome => "Chrome",
            Self::Chromium => "Chromium",
            Self::Brave => "Brave",
            Self::Edge => "Edge",
        }
    }
}

pub enum Decision {
    Deny,
    Password(Zeroizing<String>),
    Biometric,
}
#[derive(Clone)]
pub struct Approval {
    pub id: uuid::Uuid,
    pub browser: Browser,
    pub unlock: bool,
    pub server: String,
}

type Notify = Arc<dyn Fn(Reply) + Send + Sync>;

pub(crate) struct Bridge {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    _registration: native::Registration,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    broker: protocol::Broker,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use native::run_if_host;

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl VaultService {
    async fn browser_user(&self) -> Result<uuid::Uuid, String> {
        let session = self.session.as_ref().ok_or_else(super::locked)?;
        session
            .capture
            .0
            .read()
            .await
            .user_id
            .ok_or_else(super::locked)
    }

    pub(crate) async fn start_bridge(
        &self,
        browser: Browser,
        notify: Notify,
        cancel: tokio::sync::watch::Receiver<()>,
    ) -> Result<Bridge, String> {
        let user = self.browser_user().await?;
        let config = self.cache_config.as_ref().ok_or_else(super::locked)?;
        let server = super::login_configuration(config)?.0.api_url;
        let broker = protocol::Broker::new(user, browser, server, notify, cancel);
        let registration =
            native::Registration::start(browser, broker.clone()).map_err(|e| e.to_string())?;
        Ok(Bridge {
            _registration: registration,
            broker,
        })
    }

    async fn verify_browser_request(
        &self,
        decision: Decision,
        unlock: bool,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        let verified = match decision {
            Decision::Deny => return Err("Request denied.".into()),
            Decision::Password(password) => {
                self.verify_master_password(&password).await?;
                if !unlock {
                    return Ok(None);
                }
                None
            }
            Decision::Biometric => {
                let root = self.cache_root.clone().ok_or_else(super::locked)?;
                let config = self.cache_config.as_ref().ok_or_else(super::locked)?;
                let id = crate::cache::account_id(config)?;
                let credential = crate::cache::biometric_credential(&root, &id)?
                    .ok_or("Biometric unlock is disabled.")?;
                let key = crate::biometric::run_native({
                    let root = root.clone();
                    let credential = credential.clone();
                    move || crate::biometric::read(&root, &credential)
                })
                .await
                .map_err(|e| e.to_string())?;
                if crate::cache::biometric_credential(&root, &id)?.as_ref() != Some(&credential) {
                    return Err("Biometric settings changed.".into());
                }
                Some(key)
            }
        };
        let session = self.session.as_ref().ok_or_else(super::locked)?;
        let store = session.client.0.internal.get_key_store();
        let ctx = store.context();
        #[allow(deprecated)]
        let active = ctx
            .dangerous_get_symmetric_key(super::SymmetricKeySlotId::User)
            .map_err(|_| super::locked())?;
        let raw = active.to_encoded();
        if verified
            .as_ref()
            .is_some_and(|key| key.as_slice() != raw.as_ref())
        {
            return Err("The biometric credential does not match this account.".into());
        }
        Ok(unlock.then(|| Zeroizing::new(raw.as_ref().to_vec())))
    }

    pub(crate) async fn browser_decision(
        &mut self,
        bridge: &Bridge,
        id: uuid::Uuid,
        decision: Decision,
    ) -> Result<(), String> {
        let (unlock, pending) = bridge.broker.take(id).ok_or("Browser request expired.")?;
        if matches!(decision, Decision::Deny) {
            return Ok(());
        }
        if self.lock_if_idle() || self.browser_user().await? != bridge.broker.user {
            return Err(super::locked());
        }
        let key = self.verify_browser_request(decision, unlock).await?;
        if self.lock_if_idle() || self.browser_user().await? != bridge.broker.user {
            return Err(super::locked());
        }
        pending
            .send(key)
            .map_err(|_| "Browser request expired.".to_owned())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
impl VaultService {
    pub(crate) async fn start_bridge(
        &self,
        _: Browser,
        _: Notify,
        _: tokio::sync::watch::Receiver<()>,
    ) -> Result<Bridge, String> {
        Err("Browser integration unavailable.".into())
    }
    pub(crate) async fn browser_decision(
        &mut self,
        _: &Bridge,
        _: uuid::Uuid,
        _: Decision,
    ) -> Result<(), String> {
        Err("Browser integration unavailable.".into())
    }
}
