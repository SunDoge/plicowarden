use super::*;
use bitwarden_api_api::models::{AttachmentRequestModel, FileUploadType};
use bitwarden_api_base::AuthRequired;
use bitwarden_vault::{AttachmentView, CipherId};
use std::path::Path;

const ATTACHMENT_LIMIT: u64 = 64 * 1024 * 1024;
const DOWNLOAD_LIMIT: u64 = ATTACHMENT_LIMIT + 65_536;

fn attachment_url(input: &str, api_origin: &str) -> Result<url::Url, String> {
    let invalid = "The server supplied an invalid attachment URL.";
    let url = url::Url::parse(input).map_err(|_| invalid)?;
    if !crate::server::allows_transport(&url)
        || !url.username().is_empty()
        || url.password().is_some()
        || (url.scheme() == "http"
            && !url::Url::parse(api_origin).is_ok_and(|api| api.origin() == url.origin()))
    {
        return Err(invalid.into());
    }
    Ok(url)
}

fn storage_client() -> Result<reqwest::Client, String> {
    bitwarden_api_base::new_http_client_builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(75))
        .build()
        .map_err(|_| "Could not open the attachment connection.".into())
}

fn find_attachment(view: &CipherView, attachment: &str) -> Result<AttachmentView, String> {
    view.attachments
        .iter()
        .flatten()
        .find(|entry| entry.id.as_deref() == Some(attachment))
        .cloned()
        .ok_or_else(|| "Attachment not found.".into())
}

fn editable_attachment_item(view: &CipherView) -> Result<(), String> {
    if !view.edit
        || !view.view_password
        || view.organization_id.is_some()
        || view.deleted_date.is_some()
    {
        return Err("Attachment changes require an editable personal vault item.".into());
    }
    Ok(())
}

impl VaultService {
    pub(crate) async fn download_attachment(
        &self,
        id: &str,
        attachment_id: &str,
        path: &Path,
    ) -> Result<TransferResult, String> {
        let session = self.session.as_ref().ok_or_else(locked)?;
        let cipher = self.captured_cipher(id).await?;
        let view = self.decrypt_one(id).await?;
        if !view.view_password {
            return Err("This item does not permit downloading attachments.".into());
        }
        let attachment = find_attachment(&view, attachment_id)?;
        let api = session.client.0.internal.get_api_configurations();
        let result = api
            .api_client
            .ciphers_api()
            .get_attachment_data(cipher.id.ok_or("Missing item ID.")?.into(), attachment_id)
            .await;
        let url = match result {
            Ok(response) => response.url,
            Err(bitwarden_api_api::ApiError::Response(response))
                if response.status == reqwest::StatusCode::NOT_FOUND =>
            {
                attachment.url.clone()
            }
            Err(_) => return Err("Could not get the attachment download link.".into()),
        }
        .ok_or("The server did not provide an attachment download link.")?;
        let url = attachment_url(&url, &api.api_config.base_path)?;
        let mut response = storage_client()?
            .get(url)
            .send()
            .await
            .map_err(|_| "Attachment download failed.")?;
        if !response.status().is_success() {
            return Err("Attachment download failed.".into());
        }
        if response
            .content_length()
            .is_some_and(|len| len > DOWNLOAD_LIMIT)
        {
            return Err("The attachment exceeds the 64 MiB download limit.".into());
        }
        let mut encrypted = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "Attachment download was interrupted.")?
        {
            if (encrypted.len() + chunk.len()) as u64 > DOWNLOAD_LIMIT {
                return Err("The attachment exceeds the 64 MiB download limit.".into());
            }
            encrypted.extend_from_slice(&chunk);
        }
        let contents = Zeroizing::new(
            session
                .client
                .0
                .vault()
                .attachments()
                .decrypt_buffer(cipher, attachment, &encrypted)
                .map_err(|_| "Could not verify and decrypt the attachment.")?,
        );
        if contents.len() as u64 > ATTACHMENT_LIMIT {
            return Err("The attachment exceeds the 64 MiB download limit.".into());
        }
        super::transfer::write_new_private(path, &contents)?;
        Ok(TransferResult {
            message: "Attachment saved.".into(),
            snapshot: None,
        })
    }

    pub(crate) async fn upload_attachment(
        &self,
        id: &str,
        path: &Path,
    ) -> Result<TransferResult, String> {
        let session = self.session.as_ref().ok_or_else(locked)?;
        let cipher = self.captured_cipher(id).await?;
        let view = self.decrypt_one(id).await?;
        editable_attachment_item(&view)?;
        let cipher_id = cipher.id.ok_or("Missing item ID.")?;
        let filename = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .ok_or("Choose a file with a valid name.")?
            .to_owned();
        let contents = super::transfer::read_limited(path, ATTACHMENT_LIMIT)?;
        let encrypted = session
            .client
            .0
            .vault()
            .attachments()
            .encrypt_buffer(
                cipher,
                AttachmentView {
                    id: None,
                    url: None,
                    size: None,
                    size_name: None,
                    file_name: Some(filename),
                    key: None,
                },
                &contents,
            )
            .map_err(|_| "Could not encrypt the attachment.")?;
        drop(contents);
        let api = session.client.0.internal.get_api_configurations();
        // The synced cipher lives in the capture instead of the SDK repository.
        let encrypted_name = encrypted
            .attachment
            .file_name
            .ok_or("Missing encrypted attachment name.")?
            .to_string();
        let request = AttachmentRequestModel {
            key: Some(
                encrypted
                    .attachment
                    .key
                    .ok_or("Missing encrypted attachment key.")?
                    .to_string(),
            ),
            file_name: Some(encrypted_name.clone()),
            file_size: Some(encrypted.contents.len() as i64),
            admin_request: Some(false),
            last_known_revision_date: Some(
                view.revision_date
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            ),
        };
        let ciphers = api.api_client.ciphers_api();
        let slot = ciphers.post_attachment(cipher_id.into(), Some(request)).await
            .map_err(|_| "Could not create the attachment. Check account storage and sync before retrying.")?;
        let attachment_id = slot
            .attachment_id
            .ok_or("The server did not return an attachment ID. Sync before retrying.")?;
        let outcome = upload_bytes(
            &api,
            cipher_id,
            &attachment_id,
            slot.file_upload_type,
            slot.url.as_deref(),
            encrypted_name,
            encrypted.contents,
        )
        .await;
        if outcome.is_err() {
            if !delete_slot(&api, cipher_id, &attachment_id).await {
                return Err("Attachment upload failed and cleanup could not be confirmed. Sync before retrying.".into());
            }
            return Err("Attachment upload failed. The incomplete attachment was removed.".into());
        }
        self.refreshed_attachment("Attachment uploaded.").await
    }

    pub(crate) async fn delete_attachment(
        &self,
        id: &str,
        attachment: &str,
    ) -> Result<TransferResult, String> {
        let session = self.session.as_ref().ok_or_else(locked)?;
        let view = self.decrypt_one(id).await?;
        editable_attachment_item(&view)?;
        find_attachment(&view, attachment)?;
        let api = session.client.0.internal.get_api_configurations();
        if !delete_slot(&api, view.id.ok_or("Missing item ID.")?, attachment).await {
            return Err("Could not delete the attachment. Sync before retrying.".into());
        }
        self.refreshed_attachment("Attachment deleted.").await
    }

    async fn refreshed_attachment(&self, message: &str) -> Result<TransferResult, String> {
        let snapshot = self
            .refresh()
            .await
            .map_err(|error| format!("{message} Refresh failed: {error}. Sync before retrying."))?;
        Ok(TransferResult {
            message: message.into(),
            snapshot: Some(snapshot),
        })
    }
}

fn direct_attachment_url(
    api: &bitwarden_core::client::ApiConfigurations,
    cipher: CipherId,
    attachment: &str,
) -> String {
    format!(
        "{}/ciphers/{cipher}/attachment/{}",
        api.api_config.base_path.trim_end_matches('/'),
        bitwarden_api_base::urlencode(attachment)
    )
}

async fn delete_slot(
    api: &bitwarden_core::client::ApiConfigurations,
    cipher: CipherId,
    attachment: &str,
) -> bool {
    // Official servers can return an updated cipher. Compatible servers can
    // return 204. A fresh sync retrieves the authoritative data in both cases.
    api.api_config
        .client
        .delete(direct_attachment_url(api, cipher, attachment))
        .with_extension(AuthRequired::Bearer)
        .send()
        .await
        .is_ok_and(|response| response.status().is_success())
}

async fn upload_bytes(
    api: &bitwarden_core::client::ApiConfigurations,
    cipher: CipherId,
    attachment: &str,
    upload_type: Option<FileUploadType>,
    presigned_url: Option<&str>,
    encrypted_name: String,
    contents: Vec<u8>,
) -> Result<(), String> {
    let failed = "Attachment upload failed.";
    match upload_type {
        Some(FileUploadType::Azure) => {
            let url = attachment_url(presigned_url.ok_or(failed)?, &api.api_config.base_path)?;
            let response = storage_client()?
                .put(url)
                .header("x-ms-blob-type", "BlockBlob")
                .body(contents)
                .send()
                .await
                .map_err(|_| failed)?;
            if !response.status().is_success() {
                return Err(failed.into());
            }
        }
        Some(FileUploadType::Direct) => {
            let part = reqwest::multipart::Part::bytes(contents)
                .file_name(encrypted_name)
                .mime_str("application/octet-stream")
                .map_err(|_| failed)?;
            let form = reqwest::multipart::Form::new().part("data", part);
            let response = api
                .api_config
                .client
                .post(direct_attachment_url(api, cipher, attachment))
                .with_extension(AuthRequired::Bearer)
                .multipart(form)
                .send()
                .await
                .map_err(|_| failed)?;
            if !response.status().is_success() {
                return Err(failed.into());
            }
        }
        _ => return Err("The server requested an unsupported attachment upload method.".into()),
    }
    Ok(())
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    #[test]
    fn plaintext_attachment_urls_require_a_loopback_api_origin() {
        let local = "http://127.0.0.1:8000/api";
        assert!(attachment_url("http://127.0.0.1:8000/file?signature=example", local).is_ok());
        assert!(attachment_url("http://127.0.0.1:8001/file", local).is_err());
        assert!(attachment_url("http://192.168.1.10/file", "http://192.168.1.10/api").is_err());
        assert!(
            attachment_url("https://storage.example.test/file?signature=example", local).is_ok()
        );
    }

    async fn request_headers(stream: &mut TcpStream) -> String {
        let mut headers = Vec::new();
        while !headers.ends_with(b"\r\n\r\n") {
            headers.push(stream.read_u8().await.unwrap());
            assert!(headers.len() <= 8192);
        }
        String::from_utf8(headers).unwrap()
    }

    #[tokio::test]
    async fn delete_accepts_empty_or_json_success_and_rejects_errors() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = bitwarden_core::Client::new(Some(ClientSettings {
            api_url: format!("http://{}/api", listener.local_addr().unwrap()),
            ..Default::default()
        }));
        let api = client.internal.get_api_configurations();
        let cipher = uuid::Uuid::new_v4()
            .to_string()
            .parse::<CipherId>()
            .unwrap();
        let server = tokio::spawn(async move {
            for response in [
                "HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n",
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
                "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            ] {
                let (mut stream, _) = listener.accept().await.unwrap();
                assert!(request_headers(&mut stream).await.starts_with(&format!(
                    "DELETE /api/ciphers/{cipher}/attachment/fixture-id "
                )));
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        tokio::time::timeout(Duration::from_secs(5), async {
            for expected in [true, true, false] {
                assert_eq!(delete_slot(&api, cipher, "fixture-id").await, expected);
            }
            server.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn attachment_upload_matches_direct_and_azure_transport_formats() {
        let ciphertext = b"synthetic encrypted attachment";
        let filename = "2.fixture|encrypted|name";
        for ty in [FileUploadType::Direct, FileUploadType::Azure] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let api_url = format!("http://{}/api", listener.local_addr().unwrap());
            let client = bitwarden_core::Client::new(Some(ClientSettings {
                api_url: api_url.clone(),
                ..Default::default()
            }));
            let api = client.internal.get_api_configurations();
            let cipher: CipherId = uuid::Uuid::new_v4().to_string().parse().unwrap();
            let azure_url = format!("{api_url}/blob?sig=fixture");
            let server = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let headers = request_headers(&mut stream).await;
                let length = headers
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                    .unwrap()
                    .1
                    .trim()
                    .parse::<usize>()
                    .unwrap();
                assert!(length <= 4096);
                let mut body = vec![0; length];
                stream.read_exact(&mut body).await.unwrap();
                stream
                    .write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 0\r\n\r\n")
                    .await
                    .unwrap();
                (headers.to_ascii_lowercase(), body)
            });
            let (result, request) = tokio::time::timeout(Duration::from_secs(5), async {
                tokio::join!(
                    upload_bytes(
                        &api,
                        cipher,
                        "fixture-id",
                        Some(ty),
                        Some(&azure_url),
                        filename.into(),
                        ciphertext.to_vec(),
                    ),
                    server,
                )
            })
            .await
            .unwrap();
            result.unwrap();
            let (headers, body) = request.unwrap();
            match ty {
                FileUploadType::Direct => {
                    assert!(headers.starts_with(&format!(
                        "post /api/ciphers/{cipher}/attachment/fixture-id "
                    )));
                    assert!(headers.contains("content-type: multipart/form-data"));
                    let body = String::from_utf8(body).unwrap();
                    assert!(body.contains(&format!("name=\"data\"; filename=\"{filename}\"")));
                    assert!(body.contains("Content-Type: application/octet-stream"));
                    assert!(body.contains(std::str::from_utf8(ciphertext).unwrap()));
                }
                FileUploadType::Azure => {
                    assert!(headers.starts_with("put /api/blob?sig=fixture "));
                    assert!(headers.contains("x-ms-blob-type: blockblob"));
                    assert!(!headers.contains("authorization:"));
                    assert_eq!(body, ciphertext);
                }
                _ => unreachable!(),
            }
        }
    }

    #[tokio::test]
    async fn download_authenticates_attachment_bytes_before_writing() {
        use bitwarden_crypto::{Kdf, MasterKey};
        use std::num::NonZeroU32;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let email = "attachment-fixture@example.invalid";
        let client = PasswordManagerClient(bitwarden_core::Client::new(Some(ClientSettings {
            api_url: format!("{origin}/api"),
            ..Default::default()
        })));
        client
            .0
            .internal
            .init_user_id(bitwarden_core::UserId::new(uuid::Uuid::new_v4()))
            .await
            .unwrap();
        let (key, _) = MasterKey::derive(
            "synthetic attachment vault",
            email,
            &Kdf::PBKDF2 {
                iterations: NonZeroU32::new(5_000).unwrap(),
            },
        )
        .unwrap()
        .make_user_key()
        .unwrap();
        #[allow(deprecated)]
        client
            .0
            .internal
            .get_key_store()
            .context_mut()
            .set_symmetric_key(SymmetricKeySlotId::User, key.0)
            .unwrap();
        let mut view = writes::new_login();
        let id = uuid::Uuid::new_v4().to_string();
        view.id = Some(id.parse().unwrap());
        let mut cipher = client.vault().ciphers().encrypt(view).await.unwrap().cipher;
        let content = b"synthetic attachment payload";
        let mut encrypted = client
            .0
            .vault()
            .attachments()
            .encrypt_buffer(
                cipher.clone(),
                AttachmentView {
                    id: None,
                    url: None,
                    size: None,
                    size_name: None,
                    file_name: Some("fixture.txt".into()),
                    key: None,
                },
                content,
            )
            .unwrap();
        encrypted.attachment.id = Some("fixture-id".into());
        cipher.attachments = Some(vec![encrypted.attachment]);
        let service = VaultService {
            session: Some(Session {
                email: email.into(),
                sync: Arc::new(client.sync()),
                client,
                capture: Arc::new(CipherCapture(RwLock::new(CapturedVault {
                    ciphers: vec![cipher],
                    ..Default::default()
                }))),
                last_activity: StdMutex::new(Instant::now()),
                icon_base_url: String::new(),
            }),
            ..Default::default()
        };

        let cipher_route = format!("GET /api/ciphers/{id}/attachment/fixture-id ");
        let mut damaged = encrypted.contents.clone();
        *damaged.last_mut().unwrap() ^= 1;
        let server = tokio::spawn(async move {
            let metadata = serde_json::json!({"url": format!("{origin}/blob")}).to_string();
            for data in [encrypted.contents, damaged] {
                for (route, mime, body) in [
                    (
                        cipher_route.as_str(),
                        "application/json",
                        metadata.as_bytes(),
                    ),
                    ("GET /blob ", "application/octet-stream", data.as_slice()),
                ] {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    assert!(request_headers(&mut stream).await.starts_with(route));
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: {mime}\r\nConnection: close\r\n\r\n",
                        body.len(),
                    );
                    stream.write_all(header.as_bytes()).await.unwrap();
                    stream.write_all(body).await.unwrap();
                }
            }
        });
        let folder = tempfile::tempdir().unwrap();
        let good = folder.path().join("downloaded.txt");
        let bad = folder.path().join("damaged.txt");
        tokio::time::timeout(Duration::from_secs(5), async {
            service
                .download_attachment(&id, "fixture-id", &good)
                .await
                .unwrap();
            assert_eq!(std::fs::read(&good).unwrap(), content);
            assert!(matches!(
                service.download_attachment(&id, "fixture-id", &bad).await,
                Err(message) if message == "Could not verify and decrypt the attachment."
            ));
            assert!(!bad.exists());
            server.await.unwrap();
        })
        .await
        .unwrap();
    }
}
