//! Only the worker handles share keys, full links and file bytes.
use super::{LoginRequest, VaultService, locked, touch, transfer::read_limited};
use crate::Reply;
pub use bitwarden_send::SendId;
use bitwarden_send::{
    AuthEdit, AuthType, SendAddRequest, SendAuthType, SendEditRequest, SendFileView, SendListView,
    SendTextView, SendType, SendView, SendViewType,
};
use chrono::{DateTime, TimeDelta, Utc};
use std::path::PathBuf;
use zeroize::{Zeroize, Zeroizing};

pub enum Action {
    List,
    Edit(SendId),
    Save(Box<Draft>, Option<PathBuf>),
    Delete(SendId),
    CopyLink(SendId),
}

pub enum Outcome {
    List(Vec<Summary>),
    Edit(Box<Draft>),
    Saved(Summary),
    Deleted(SendId),
}

pub struct Summary {
    pub id: SendId,
    pub name: String,
    pub kind: &'static str,
    pub auth: &'static str,
    pub editable: bool,
    pub disabled: bool,
    pub count: u32,
    pub limit: Option<u32>,
    pub deletion: DateTime<Utc>,
    pub expiration: Option<DateTime<Utc>>,
}

impl Summary {
    fn from_view(mut v: SendView) -> Result<Self, String> {
        v.key.zeroize();
        if let Some(t) = &mut v.text {
            t.text.zeroize();
        }
        Self::from_list(
            SendListView {
                id: v.id,
                access_id: v.access_id,
                name: v.name,
                r#type: v.r#type,
                disabled: v.disabled,
                revision_date: v.revision_date,
                deletion_date: v.deletion_date,
                expiration_date: v.expiration_date,
                auth_type: v.auth_type,
            },
            v.access_count,
            v.max_access_count,
        )
    }

    fn from_list(v: SendListView, count: u32, limit: Option<u32>) -> Result<Self, String> {
        Ok(Self {
            id: v.id.ok_or("Missing Send ID.")?,
            name: v.name,
            kind: match v.r#type {
                SendType::Text => "Text",
                SendType::File => "File",
                SendType::Item => "Item",
            },
            auth: match v.auth_type {
                AuthType::Email => "Email verification",
                AuthType::Password => "Password",
                AuthType::None => "Anyone with the link",
            },
            editable: v.auth_type != AuthType::Email && v.r#type != SendType::Item,
            disabled: v.disabled,
            count,
            limit,
            deletion: v.deletion_date,
            expiration: v.expiration_date,
        })
    }
    pub fn status(&self) -> &'static str {
        let now = Utc::now();
        if self.deletion <= now {
            "Pending deletion"
        } else if self.disabled {
            "Disabled"
        } else if self.expiration.is_some_and(|d| d <= now) {
            "Expired"
        } else if self.limit.is_some_and(|limit| self.count >= limit) {
            "Limit reached"
        } else {
            "Active"
        }
    }
}

#[derive(Default, Clone)]
pub struct Draft {
    pub id: Option<SendId>,
    pub name: String,
    pub text: Zeroizing<String>,
    pub password: Zeroizing<String>,
    pub file_name: Option<String>,
    pub hidden: bool,
    pub hide_email: bool,
    pub disabled: bool,
    pub limit: Option<u32>,
    // None preserves the original date on edit. Zero clears expiration.
    pub delete_hours: Option<u32>,
    pub expire_hours: Option<u32>,
    revision: Option<DateTime<Utc>>,
}

impl Draft {
    fn from_view(mut v: SendView) -> Result<Self, String> {
        v.key.zeroize();
        if v.auth_type == AuthType::Email || v.r#type == SendType::Item {
            return Err("Edit this Send in the web vault.".into());
        }
        let (text, hidden, file_name) = match v.r#type {
            SendType::Text => {
                let t = v.text.ok_or("Could not read the Send text.")?;
                (
                    t.text.ok_or("Could not decrypt the Send text.")?,
                    t.hidden,
                    None,
                )
            }
            SendType::File => (
                String::new(),
                false,
                Some(v.file.ok_or("Could not read the Send file.")?.file_name),
            ),
            SendType::Item => unreachable!(),
        };
        Ok(Self {
            id: Some(v.id.ok_or("Missing Send ID.")?),
            name: v.name,
            text: Zeroizing::new(text),
            hidden,
            file_name,
            hide_email: v.hide_email,
            disabled: v.disabled,
            limit: v.max_access_count,
            revision: Some(v.revision_date),
            ..Default::default()
        })
    }

    fn request(
        mut self,
        existing: Option<&SendView>,
        file: Option<SendFileView>,
    ) -> Result<SendAddRequest, String> {
        let now = Utc::now();
        let deletion = match self.delete_hours {
            Some(h @ 1..=720) => now + TimeDelta::hours(h.into()),
            None => existing.map_or(now + TimeDelta::days(7), |v| v.deletion_date),
            _ => return Err("Choose a deletion time within 30 days.".into()),
        };
        let expiration = match self.expire_hours {
            None => existing.and_then(|v| v.expiration_date),
            Some(0) => None,
            Some(h) => Some(now + TimeDelta::hours(h.into())),
        };
        if deletion <= now || expiration.is_some_and(|e| e > deletion) {
            return Err("Choose a future deletion time at or after expiration.".into());
        }
        if self.name.trim().is_empty() {
            return Err("Enter a Send name.".into());
        }
        if self.limit.is_some_and(|n| n == 0 || n > i32::MAX as u32) {
            return Err("Enter a positive access limit.".into());
        }
        let view_type = if let Some(file) = file {
            SendViewType::File(file)
        } else {
            if self.text.is_empty() || self.text.len() > 1000 {
                return Err("Enter between 1 and 1,000 bytes of text.".into());
            }
            SendViewType::Text(SendTextView {
                text: Some(std::mem::take(&mut *self.text)),
                hidden: self.hidden,
            })
        };
        Ok(SendAddRequest {
            name: self.name.trim().into(),
            notes: existing.and_then(|v| v.notes.clone()),
            view_type,
            max_access_count: self.limit,
            disabled: self.disabled,
            hide_email: self.hide_email,
            deletion_date: deletion,
            expiration_date: expiration,
            auth: if self.password.is_empty() {
                SendAuthType::None
            } else {
                SendAuthType::from_plaintext_password(std::mem::take(&mut *self.password))
            },
        })
    }
}

fn link(config: &LoginRequest, access: &str, key: &str) -> Result<Zeroizing<String>, String> {
    for value in [access, key] {
        if value.is_empty()
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err("Invalid Send link data.".into());
        }
    }
    let base = match config.region.as_str() {
        "us" => "https://send.bitwarden.com/#".to_owned(),
        "eu" => "https://vault.bitwarden.eu/#/send/".to_owned(),
        "self-hosted" => format!(
            "{}/#/send/",
            config
                .server_config
                .clone()
                .unwrap_or_default()
                .resolve(config.server_url.as_deref())?
                .web_vault
                .ok_or("Configure the web vault URL before copying Send links.")?
        ),
        _ => return Err("Unknown server region.".into()),
    };
    Ok(Zeroizing::new(format!("{base}{access}/{key}")))
}

impl VaultService {
    pub(crate) async fn send_action(&self, action: Action) -> Result<Reply, String> {
        let session = self.session.as_ref().ok_or_else(locked)?;
        touch(session);
        let client = &session.client;
        let sends = client.sends();
        let read_error = "Could not read this Send. Refresh the Send list and try again.";
        Ok(Reply::Send(match action {
            Action::List => {
                let response = client
                    .0
                    .internal
                    .get_api_configurations()
                    .api_client
                    .sends_api()
                    .get_all()
                    .await
                    .map_err(|_| "Could not load Sends. Check your connection and try again.")?;
                let items = response
                    .data
                    .ok_or(read_error)?
                    .into_iter()
                    .map(bitwarden_send::Send::try_from)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| read_error)?;
                // Decrypt names only. Content and share keys stay sealed in the SDK repository.
                let mut counts = std::collections::HashMap::new();
                for item in &items {
                    let id = item.id.ok_or(read_error)?;
                    if counts
                        .insert(id, (item.access_count, item.max_access_count))
                        .is_some()
                    {
                        return Err(read_error.into());
                    }
                }
                let mut rows = sends
                    .decrypt_list(items.clone())
                    .map_err(|_| read_error)?
                    .into_iter()
                    .map(|v| {
                        let (count, limit) =
                            counts.remove(&v.id.ok_or(read_error)?).ok_or(read_error)?;
                        Summary::from_list(v, count, limit)
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                client
                    .send_sync_handler()
                    .on_sync(items)
                    .await
                    .map_err(|_| read_error)?;
                rows.sort_by_key(|r| r.deletion);
                Outcome::List(rows)
            }
            Action::CopyLink(id) => {
                let mut v = sends.get(id).await.map_err(|_| read_error)?;
                let key = Zeroizing::new(v.key.take().ok_or(read_error)?);
                let value = link(
                    self.cache_config.as_ref().ok_or(locked())?,
                    v.access_id.as_deref().ok_or(read_error)?,
                    &key,
                )?;
                if let Some(text) = &mut v.text {
                    text.text.zeroize();
                }
                drop(v);
                self.copy_text(value).await?;
                return Ok(Reply::Copied);
            }
            Action::Delete(id) => {
                sends
                    .delete(id)
                    .await
                    .map_err(|_| "Could not delete the Send. Refresh to check its status.")?;
                Outcome::Deleted(id)
            }
            Action::Edit(id) => {
                let latest = sends.fetch(id).await.map_err(|_| read_error)?;
                if latest.id != Some(id) {
                    return Err(read_error.into());
                }
                let view = sends.decrypt(latest).map_err(|_| read_error)?;
                Outcome::Edit(Box::new(Draft::from_view(view)?))
            }
            Action::Save(draft, path) => {
                let saved = if let Some(id) = draft.id {
                    let mut v = sends.get(id).await.map_err(|_| read_error)?;
                    v.key.zeroize();
                    if let Some(text) = &mut v.text {
                        text.text.zeroize();
                    }
                    if v.r#type == SendType::Item
                        || v.auth_type == AuthType::Email
                        || path.is_some()
                        || (v.r#type == SendType::File && v.file.is_none())
                    {
                        return Err(read_error.into());
                    }
                    let latest = sends.fetch(id).await.map_err(|_| read_error)?;
                    if Some(latest.revision_date) != draft.revision
                        || latest.id != Some(id)
                        || Some(v.revision_date) != draft.revision
                    {
                        return Err("This Send changed. Cancel and refresh before editing.".into());
                    }
                    let r = draft.request(Some(&v), v.file.clone())?;
                    sends
                        .edit(
                            id,
                            SendEditRequest {
                                name: r.name,
                                notes: r.notes,
                                view_type: r.view_type,
                                max_access_count: r.max_access_count,
                                disabled: r.disabled,
                                hide_email: r.hide_email,
                                deletion_date: r.deletion_date,
                                expiration_date: r.expiration_date,
                                auth: match r.auth {
                                    SendAuthType::None => AuthEdit::Preserve,
                                    auth => AuthEdit::Set { auth },
                                },
                            },
                        )
                        .await
                        .map_err(|_| "Could not save changes to this Send.")?
                } else if let Some(path) = path {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .ok_or("Invalid file name.")?;
                    let file = SendFileView {
                        id: None,
                        file_name: name.into(),
                        size: None,
                        size_name: None,
                    };
                    let r = draft.request(None, Some(file))?;
                    let mut data = read_limited(&path, 64 * 1024 * 1024)?;
                    let upload = sends.create_file_send(r, std::mem::take(&mut *data)).await.map_err(|_| {
                        "Could not create file Send. Check your plan, storage and connection."
                    })?;
                    let id = upload.send.id.ok_or(read_error)?;
                    let valid = matches!(
                        upload.file_upload_type,
                        bitwarden_send::FileUploadType::Direct
                    ) || url::Url::parse(&upload.url).is_ok_and(|url| {
                        url.scheme() == "https"
                            && url.username().is_empty()
                            && url.password().is_none()
                    });
                    if !valid
                        || sends
                            .upload_send_file(
                                id,
                                upload.file_id,
                                upload.encrypted_file_name,
                                upload.file_upload_type,
                                upload.url,
                                upload.encrypted_file_buffer,
                            )
                            .await
                            .is_err()
                    {
                        return Err(if sends.delete(id).await.is_ok() {
                            "Upload failed. The incomplete Send was deleted."
                        } else {
                            "Upload failed. Refresh and remove the incomplete Send."
                        }
                        .into());
                    }
                    upload.send
                } else {
                    sends.create(draft.request(None, None)?).await.map_err(
                        |_| "Could not create the Send. Check your settings and connection.",
                    )?
                };
                Outcome::Saved(Summary::from_view(saved)?)
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(region: &str) -> LoginRequest {
        LoginRequest {
            region: region.into(),
            email: "fixture@example.invalid".into(),
            server_url: Some("https://example.invalid/vault/".into()),
            server_config: None,
        }
    }

    #[test]
    fn send_links_keep_keys_in_fragments_and_preserve_server_paths() {
        for (region, base) in [
            ("us", "https://send.bitwarden.com/#"),
            ("eu", "https://vault.bitwarden.eu/#/send/"),
            ("self-hosted", "https://example.invalid/vault/#/send/"),
        ] {
            assert_eq!(
                *link(&account(region), "fixture-id", "k_1").unwrap(),
                format!("{base}fixture-id/k_1")
            );
        }
        assert!(link(&account("us"), "bad/../id", "k").is_err());
        assert!(link(&account("us"), "id", "").is_err());
    }

    fn draft() -> Draft {
        Draft {
            name: "Synthetic note".into(),
            text: "private test data".to_string().into(),
            limit: Some(3),
            expire_hours: Some(24),
            ..Default::default()
        }
    }

    #[test]
    fn invalid_send_limits_are_rejected_before_creation() {
        for invalid in [
            Draft {
                limit: Some(0),
                ..draft()
            },
            Draft {
                delete_hours: Some(1),
                ..draft()
            },
            Draft {
                text: "x".repeat(1001).into(),
                ..draft()
            },
        ] {
            assert!(invalid.request(None, None).is_err());
        }
        let valid = draft().request(None, None).unwrap();
        assert!(valid.expiration_date.unwrap() < valid.deletion_date);
    }

    #[tokio::test]
    async fn locked_vault_rejects_send_operations() {
        let service = VaultService::default();
        let id = SendId::new(uuid::Uuid::new_v4());
        for action in [
            Action::List,
            Action::CopyLink(id),
            Action::Edit(id),
            Action::Save(Box::new(draft()), None),
            Action::Delete(id),
        ] {
            assert!(service.send_action(action).await.is_err());
        }
    }

    #[cfg(debug_assertions)]
    #[tokio::test]
    #[ignore = "requires an isolated local Edgewarden instance seeded with synthetic fixtures"]
    async fn local_send_roundtrip() {
        let mut config = account("self-hosted");
        let port = std::env::var("PLICOWARDEN_SEND_TEST_PORT")
            .unwrap()
            .parse::<u16>()
            .unwrap();
        config.server_url = Some(format!("http://127.0.0.1:{port}"));
        config.email = std::env::var("PLICOWARDEN_SEND_TEST_EMAIL").unwrap();
        let password = Zeroizing::new(std::env::var("PLICOWARDEN_SEND_TEST_PASSWORD").unwrap());
        let root = tempfile::tempdir().unwrap();
        let mut service = VaultService::default().with_account_cache(Some(root.path().into()));
        service.login(config.clone(), password).await.unwrap();
        let file = root.path().join("synthetic.txt");
        std::fs::write(&file, b"Synthetic file content").unwrap();
        for path in [None, Some(file)] {
            let is_file = path.is_some();
            let mut value = draft();
            value.password = "synthetic send password".to_string().into();
            let Reply::Send(Outcome::Saved(row)) = service
                .send_action(Action::Save(Box::new(value), path))
                .await
                .unwrap()
            else {
                panic!()
            };
            assert_eq!(row.auth, "Password");
            let id = row.id;
            let Reply::Send(Outcome::List(rows)) = service.send_action(Action::List).await.unwrap()
            else {
                panic!()
            };
            assert!(rows.iter().any(|r| r.id == id && r.limit == Some(3)));
            let sdk = service.session.as_ref().unwrap().client.sends();
            let view = sdk.get(id).await.unwrap();
            let url = link(
                &config,
                view.access_id.as_deref().unwrap(),
                view.key.as_deref().unwrap(),
            )
            .unwrap();
            let key = url.rsplit('/').next().unwrap();
            use bitwarden_auth::send_access::{
                SendAccessCredentials, SendAccessTokenRequest, SendPasswordCredentials,
            };
            let receiver = bitwarden_send::SendReceiveClient::new(Some(
                super::super::login_configuration(&config).unwrap().0,
            ));
            let credentials = |password: &str| SendAccessTokenRequest {
                send_id: view.access_id.clone().unwrap(),
                send_access_credentials: Some(SendAccessCredentials::Password(
                    SendPasswordCredentials {
                        password_hash_b64: receiver
                            .hash_send_password(key.to_string(), password.to_string())
                            .unwrap(),
                    },
                )),
            };
            assert!(
                receiver
                    .request_send_access_token(credentials("incorrect"))
                    .await
                    .is_err()
            );
            let token = receiver
                .request_send_access_token(credentials("synthetic send password"))
                .await
                .unwrap()
                .token;
            let encrypted = receiver.access_send(token.clone()).await.unwrap();
            let received = receiver
                .decrypt_send_access(key.to_owned(), encrypted)
                .unwrap();
            if is_file {
                let file_id = received.file.unwrap().id.unwrap();
                let download = receiver
                    .get_file_download_data(token, file_id)
                    .await
                    .unwrap()
                    .url
                    .unwrap();
                let base = url::Url::parse(config.server_url.as_ref().unwrap()).unwrap();
                let download = base.join(&download).unwrap();
                assert_eq!(download.origin(), base.origin());
                let bytes = reqwest::Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .build()
                    .unwrap()
                    .get(download)
                    .send()
                    .await
                    .unwrap()
                    .bytes()
                    .await
                    .unwrap();
                assert_eq!(
                    receiver
                        .decrypt_send_access_file(key.to_owned(), &bytes)
                        .unwrap(),
                    b"Synthetic file content"
                );
            } else {
                assert_eq!(
                    received.text.unwrap().text.as_deref(),
                    Some("private test data")
                );
            }
            let Reply::Send(Outcome::List(current)) =
                service.send_action(Action::List).await.unwrap()
            else {
                panic!()
            };
            assert!(current.iter().any(|v| v.id == id && v.count == 1));
            let Reply::Send(Outcome::Edit(mut data)) =
                service.send_action(Action::Edit(id)).await.unwrap()
            else {
                panic!()
            };
            if is_file {
                assert_eq!(data.file_name.as_deref(), Some("synthetic.txt"));
            } else {
                assert_eq!(*data.text, "private test data");
            }
            data.disabled = true;
            data.name = "Updated fixture".into();
            let Reply::Send(Outcome::Saved(saved)) =
                service.send_action(Action::Save(data, None)).await.unwrap()
            else {
                panic!()
            };
            assert!(saved.disabled);
            assert_eq!(saved.auth, "Password");
            assert_eq!(saved.name, "Updated fixture");
            service.send_action(Action::Delete(id)).await.unwrap();
            let Reply::Send(Outcome::List(rows)) = service.send_action(Action::List).await.unwrap()
            else {
                panic!()
            };
            assert!(!rows.iter().any(|r| r.id == id));
        }
    }
}
