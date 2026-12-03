use super::*;
use bitwarden_api_api::models::{
    CipherRequestModel, FolderWithIdRequestModel, ImportCiphersRequestModel, Int32Int32KeyValuePair,
};
use bitwarden_crypto::{CompositeEncryptable, EncString, IdentifyKey, Kdf, KeyDecryptable, PinKey};
use bitwarden_vault::{Fido2CredentialFullView, FolderView, PasswordHistoryView};
use std::{num::NonZeroU32, path::Path};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupEnvelope {
    encrypted: bool,
    password_protected: bool,
    salt: String,
    kdf_type: u32,
    kdf_iterations: NonZeroU32,
    kdf_memory: Option<NonZeroU32>,
    kdf_parallelism: Option<NonZeroU32>,
    #[serde(rename = "encKeyValidation_DO_NOT_EDIT")]
    check: EncString,
    data: EncString,
}

#[derive(Deserialize)]
struct PersonalBackup {
    encrypted: bool,
    folders: Vec<BackupFolder>,
    items: Vec<BackupItem>,
}

#[derive(Deserialize)]
struct BackupFolder {
    id: Uuid,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupItem {
    folder_id: Option<Uuid>,
    organization_id: Option<Uuid>,
    name: String,
    notes: Option<String>,
    r#type: CipherType,
    login: Option<serde_json::Value>,
    identity: Option<bitwarden_vault::IdentityView>,
    card: Option<bitwarden_vault::CardView>,
    secure_note: Option<bitwarden_vault::SecureNoteView>,
    ssh_key: Option<bitwarden_vault::SshKeyView>,
    #[serde(default)]
    favorite: bool,
    reprompt: Option<CipherRepromptType>,
    fields: Option<Vec<bitwarden_vault::FieldView>>,
    password_history: Option<Vec<PasswordHistoryView>>,
    creation_date: Option<chrono::DateTime<Utc>>,
    revision_date: Option<chrono::DateTime<Utc>>,
    deleted_date: Option<chrono::DateTime<Utc>>,
    archived_date: Option<chrono::DateTime<Utc>>,
}

fn decode_backup(bytes: &[u8], password: &str) -> Result<PersonalBackup, String> {
    let envelope: BackupEnvelope = serde_json::from_slice(bytes)
        .map_err(|_| "Choose a Bitwarden password-protected JSON backup.")?;
    if !envelope.encrypted || !envelope.password_protected || envelope.salt.len() > 128 {
        return Err("Choose a Bitwarden password-protected JSON backup.".into());
    }
    let iterations = envelope.kdf_iterations;
    let kdf = match envelope.kdf_type {
        0 if iterations.get() <= 5_000_000 => Kdf::PBKDF2 { iterations },
        1 if iterations.get() <= 16 => {
            let memory = envelope
                .kdf_memory
                .filter(|value| value.get() <= 256)
                .ok_or("Backup Argon2 memory is outside the supported range.")?;
            let parallelism = envelope
                .kdf_parallelism
                .filter(|value| value.get() <= 16)
                .ok_or("Backup Argon2 parallelism is outside the supported range.")?;
            Kdf::Argon2id {
                iterations,
                memory,
                parallelism,
            }
        }
        _ => return Err("The backup uses unsupported key derivation settings.".into()),
    };
    for enc in [&envelope.check, &envelope.data] {
        if !matches!(enc, EncString::Aes256Cbc_HmacSha256_B64 { .. }) {
            return Err("The backup uses an unsupported encryption format.".into());
        }
    }
    let key = PinKey::derive(password.as_bytes(), envelope.salt.as_bytes(), &kdf)
        .map_err(|_| "Could not derive the backup encryption key.")?;
    let validation = Zeroizing::new(
        envelope
            .check
            .decrypt_with_key(&key)
            .map_err(|_| "Incorrect backup password or damaged backup.")?,
    );
    if Uuid::parse_str(&validation).is_err() {
        return Err("Backup encryption key validation failed.".into());
    }
    let plaintext = Zeroizing::new(
        envelope
            .data
            .decrypt_with_key(&key)
            .map_err(|_| "Backup integrity verification failed.")?,
    );
    let backup: PersonalBackup = serde_json::from_str(&plaintext)
        .map_err(|_| "The encrypted backup contains invalid vault data.")?;
    if backup.encrypted || (backup.items.is_empty() && backup.folders.is_empty()) {
        return Err("The backup does not contain any restorable vault data.".into());
    }
    Ok(backup)
}

impl BackupItem {
    fn into_view(self) -> Result<(CipherView, Vec<Fido2CredentialFullView>), String> {
        if self.organization_id.is_some()
            || self.deleted_date.is_some()
            || self.name.trim().is_empty()
        {
            return Err("The backup contains organization, deleted, or unnamed items.".into());
        }
        let mut view = super::writes::new_login();
        let mut passkeys = Vec::new();
        view.name = self.name;
        view.notes = self.notes;
        view.favorite = self.favorite;
        view.reprompt = self.reprompt.unwrap_or(CipherRepromptType::None);
        view.r#type = self.r#type;
        view.fields = self.fields;
        view.password_history = self.password_history;
        view.archived_date = self.archived_date;
        if let Some(date) = self.creation_date {
            view.creation_date = date;
        }
        if let Some(date) = self.revision_date {
            view.revision_date = date;
        }
        let missing = "A backup item is missing its type-specific fields.";
        match self.r#type {
            CipherType::Login => {
                let mut login = self.login.ok_or(missing)?;
                let fields = login.as_object_mut().ok_or(missing)?;
                if let Some(keys) = fields.remove("fido2Credentials") {
                    passkeys = serde_json::from_value::<Option<_>>(keys)
                        .map_err(|_| "The backup contains invalid passkey data.")?
                        .unwrap_or_default();
                }
                let mut login: bitwarden_vault::LoginView = serde_json::from_value(login)
                    .map_err(|_| "The backup contains invalid login data.")?;
                login.generate_checksums();
                view.login = Some(login);
            }
            CipherType::Identity => view.identity = Some(self.identity.ok_or(missing)?),
            CipherType::Card => view.card = Some(self.card.ok_or(missing)?),
            CipherType::SecureNote => view.secure_note = Some(self.secure_note.ok_or(missing)?),
            CipherType::SshKey => view.ssh_key = Some(self.ssh_key.ok_or(missing)?),
            _ => {
                return Err(
                    "The backup contains an unsupported item type. No items were imported.".into(),
                );
            }
        }
        Ok((view, passkeys))
    }
}

impl PersonalBackup {
    async fn encrypt_for(
        self,
        client: &PasswordManagerClient,
    ) -> Result<ImportCiphersRequestModel, String> {
        let folder_count = self.folders.len();
        let item_count = self.items.len();
        let mut folder_ids = HashMap::new();
        let mut folders = Vec::with_capacity(folder_count);
        {
            let keys = client.0.internal.get_key_store();
            let mut context = keys.context();
            for folder in self.folders {
                let index = i32::try_from(folders.len()).map_err(|_| "Too many backup folders.")?;
                if folder_ids.insert(folder.id, index).is_some() || folder.name.trim().is_empty() {
                    return Err(
                        "The backup contains duplicate folder IDs or empty folder names.".into(),
                    );
                }
                let view = FolderView {
                    id: None,
                    name: folder.name,
                    revision_date: Utc::now(),
                };
                let folder: bitwarden_vault::Folder = view
                    .encrypt_composite(&mut context, view.key_identifier())
                    .map_err(|_| "Could not encrypt a backup folder.")?;
                folders.push(FolderWithIdRequestModel::from(&folder));
            }
        }
        let mut ciphers = Vec::with_capacity(item_count);
        let mut relationships = Vec::new();
        for backup_item in self.items {
            if let Some(folder) = backup_item.folder_id {
                let folder_index = *folder_ids
                    .get(&folder)
                    .ok_or("A backup item references a missing folder.")?;
                relationships.push(Int32Int32KeyValuePair {
                    key: Some(i32::try_from(ciphers.len()).map_err(|_| "Too many backup items.")?),
                    value: Some(folder_index),
                });
            }
            let (mut view, passkeys) = backup_item.into_view()?;
            if !passkeys.is_empty() {
                let keys = client.0.internal.get_key_store();
                view.set_new_fido2_credentials(&mut keys.context(), passkeys)
                    .map_err(|_| "Could not encrypt backup passkeys.")?;
            }
            let encrypted = client
                .vault()
                .ciphers()
                .encrypt(view)
                .await
                .map_err(|_| "Could not encrypt a backup item.")?;
            let mut model: CipherRequestModel = encrypted
                .cipher
                .try_into()
                .map_err(|_| "Could not encode a backup item.")?;
            model.encrypted_for = Some(encrypted.encrypted_for.into());
            model.last_known_revision_date = None;
            ciphers.push(model);
        }
        Ok(ImportCiphersRequestModel {
            folders: Some(folders),
            ciphers: Some(ciphers),
            folder_relationships: Some(relationships),
        })
    }
}

impl VaultService {
    pub async fn import_backup_file(
        &self,
        path: &Path,
        password: Zeroizing<String>,
    ) -> Result<TransferResult, String> {
        let session = self.session.as_ref().ok_or_else(locked)?;
        touch(session);
        let bytes = super::transfer::read_limited(path, 10 * 1024 * 1024)?;
        let backup = decode_backup(&bytes, &password)?;
        drop(password);
        let folder_count = backup.folders.len();
        let item_count = backup.items.len();
        let request = backup.encrypt_for(&session.client).await?;
        session.client.0.internal.get_api_configurations().api_client.import_ciphers_api()
            .post_import(Some(request)).await
            .map_err(|_| "Backup import did not finish successfully. Sync before retrying to avoid duplicates.")?;
        let snapshot = self.refresh().await.map_err(|error| {
            format!("Imported {item_count} items but refresh failed: {error}. Sync before importing again.")
        })?;
        Ok(TransferResult {
            message: format!("Restored {item_count} items and {folder_count} folders from backup."),
            snapshot: Some(snapshot),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitwarden_core::client::{
        login_method::UserLoginMethod, persisted_state::USER_LOGIN_METHOD,
    };
    use bitwarden_crypto::MasterKey;
    use bitwarden_exporters::{ExportFormat, ExporterClientExt};
    use bitwarden_state::registry::StateRegistry;

    async fn account() -> PasswordManagerClient {
        let registry = StateRegistry::new_with_memory_db();
        let kdf = Kdf::PBKDF2 {
            iterations: NonZeroU32::new(5_000).unwrap(),
        };
        let email = "backup-fixture@example.invalid";
        registry
            .setting(USER_LOGIN_METHOD)
            .unwrap()
            .update(UserLoginMethod::Username {
                email: email.into(),
                client_id: "desktop".into(),
                kdf: kdf.clone(),
            })
            .await
            .unwrap();
        let client = diagnostics::client_with_state(ClientSettings::default(), registry);
        client
            .0
            .internal
            .init_user_id(bitwarden_core::UserId::new(Uuid::new_v4()))
            .await
            .unwrap();
        let (key, _) = MasterKey::derive("synthetic-master", email, &kdf)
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
        client
    }

    #[tokio::test]
    async fn exporter_backup_restores_for_another_account_and_keeps_folder_and_custom_fields() {
        let source = account().await;
        let destination = account().await;
        let folder_id = Uuid::new_v4().to_string().parse().unwrap();
        let folder = FolderView {
            id: Some(folder_id),
            name: "Synthetic folder".into(),
            revision_date: Utc::now(),
        };
        let wire_folder: bitwarden_vault::Folder = folder
            .encrypt_composite(
                &mut source.0.internal.get_key_store().context(),
                folder.key_identifier(),
            )
            .unwrap();
        let mut view = super::super::writes::new_login();
        view.id = Some(Uuid::new_v4().to_string().parse().unwrap());
        view.folder_id = Some(folder_id);
        view.name = "Synthetic login".into();
        view.reprompt = CipherRepromptType::Password;
        view.login = Some(
            serde_json::from_value(serde_json::json!({
                "username": "fixture", "password": "synthetic-field-password",
                "uris": [{ "uri": "https://example.invalid", "match": 3 }]
            }))
            .unwrap(),
        );
        view.fields = Some(
            serde_json::from_value(serde_json::json!([
                { "name": "Synthetic custom", "value": "Fixture value", "type": 0 }
            ]))
            .unwrap(),
        );
        let cipher = source.vault().ciphers().encrypt(view).await.unwrap().cipher;
        let password = "synthetic backup recovery";
        let export = source
            .0
            .exporters()
            .export_vault(
                vec![wire_folder],
                vec![cipher],
                ExportFormat::EncryptedJson {
                    password: password.into(),
                },
            )
            .await
            .unwrap();
        assert!(decode_backup(export.as_bytes(), "wrong backup password").is_err());
        let backup = decode_backup(export.as_bytes(), password).unwrap();
        assert_eq!(backup.folders[0].name, "Synthetic folder");
        assert_eq!(
            backup.items[0].fields.as_ref().unwrap()[0].value.as_deref(),
            Some("Fixture value")
        );
        assert_eq!(backup.items[0].reprompt, Some(CipherRepromptType::Password));
        let request = backup.encrypt_for(&destination).await.unwrap();
        assert_eq!(
            request.folder_relationships.unwrap(),
            vec![Int32Int32KeyValuePair {
                key: Some(0),
                value: Some(0)
            }]
        );
        let wire = request.ciphers.unwrap();
        assert_eq!(
            wire[0].encrypted_for,
            destination.0.internal.get_user_id().map(Into::into)
        );
        assert_eq!(
            wire[0].reprompt,
            Some(bitwarden_api_api::models::CipherRepromptType::Password)
        );
        let wire = serde_json::to_string(&wire).unwrap();
        assert!(!wire.contains("Fixture value") && !wire.contains("synthetic-field-password"));
    }
}
