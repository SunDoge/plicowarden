//! Per-account encrypted offline snapshots. Master passwords never reach disk.
use crate::service::LoginRequest;
use bitwarden_api_api::models::SyncResponseModel;
use bitwarden_core::{
    client::{
        login_method::UserLoginMethod,
        persisted_state::{AUTHENTICATION_TOKENS, AuthenticationTokens, USER_LOGIN_METHOD},
    },
    key_management::{KeySlotIds, MasterPasswordUnlockData, SymmetricKeySlotId},
};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, Decryptable, EncString, KeyStore, KeyStoreContext,
    PrimitiveEncryptable, SymmetricCryptoKey,
};
use bitwarden_crypto_sync_handler::CryptoSyncData;
use bitwarden_state::{persisted_value::PersistedValue, registry::StateRegistry};
use rusqlite::{OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedAccount {
    pub id: String,
    pub config: LoginRequest,
    pub cached_at: i64,
    #[serde(skip)]
    pub biometric_unlock: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    account: SavedAccount,
    unlock: MasterPasswordUnlockData,
    payload: EncString,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Payload {
    pub account: SavedAccount,
    pub sync: SyncResponseModel,
    pub tokens: AuthenticationTokens,
    pub method: UserLoginMethod,
}
impl Drop for Payload {
    fn drop(&mut self) {
        self.tokens.access_token.zeroize();
        if let Some(token) = &mut self.tokens.refresh_token {
            token.zeroize();
        }
        if let UserLoginMethod::ApiKey { client_secret, .. } = &mut self.method {
            client_secret.zeroize();
        }
    }
}
pub(crate) struct State {
    tokens: PersistedValue<AUTHENTICATION_TOKENS>,
    method: PersistedValue<USER_LOGIN_METHOD>,
}
impl State {
    pub(crate) fn new(registry: &StateRegistry) -> Self {
        Self {
            tokens: registry.value::<AUTHENTICATION_TOKENS>(),
            method: registry.value::<USER_LOGIN_METHOD>(),
        }
    }
    pub(crate) async fn restore(&self, payload: &Payload) -> Result<(), String> {
        self.install_session(payload.tokens.clone(), payload.method.clone())
            .await
    }
    pub(crate) async fn install_session(
        &self,
        tokens: AuthenticationTokens,
        method: UserLoginMethod,
    ) -> Result<(), String> {
        self.tokens
            .set(tokens)
            .await
            .map_err(|_| "Could not store vault session")?;
        self.method
            .set(method)
            .await
            .map_err(|_| "Could not store vault login method")?;
        Ok(())
    }
    pub(crate) async fn access_token(&self) -> Option<Zeroizing<String>> {
        let mut tokens = self.tokens.get().await.ok()?;
        let access_token = Zeroizing::new(std::mem::take(&mut tokens.access_token));
        if let Some(refresh_token) = &mut tokens.refresh_token {
            refresh_token.zeroize();
        }
        Some(access_token)
    }
}
pub fn directory() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Plicowarden")
        .map(|d| d.data_local_dir().join("accounts-v1"))
}
pub fn account_id(config: &LoginRequest) -> Result<String, String> {
    let (environment, _) = crate::service::login_configuration(config)?;
    // Include identity/API endpoints so the same email on different servers is isolated.
    let identity = format!(
        "{}\n{}\n{}",
        config.email.trim().to_lowercase(),
        environment.api_url,
        environment.identity_url
    );
    Ok(format!("{:x}", Sha256::digest(identity.as_bytes())))
}
pub(crate) fn db(root: &Path) -> Result<rusqlite::Connection, String> {
    std::fs::create_dir_all(root).map_err(|_| "Could not create account database directory")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| "Could not protect account database directory")?;
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(root.join("accounts.sqlite3"))
            .map_err(|_| "Could not create private account database")?;
    }
    let db = rusqlite::Connection::open(root.join("accounts.sqlite3"))
        .map_err(|_| "Could not open account database")?;
    db.busy_timeout(std::time::Duration::from_secs(2))
        .map_err(|_| "Could not configure account database")?;
    let version: i64 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|_| "Could not inspect account database version")?;
    if version > 3 {
        return Err("Account database was written by a newer application version".into());
    }
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
        .map_err(|_| "Could not configure account database")?;
    if version < 3 {
        db.execute_batch(
            "BEGIN IMMEDIATE;
             CREATE TABLE IF NOT EXISTS accounts(id TEXT PRIMARY KEY, metadata TEXT NOT NULL, updated INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS vault_snapshots(account_id TEXT PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE, envelope TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS biometric_unlock(
                 account_id TEXT PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
                 credential TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS pin_unlock(
                 account_id TEXT PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
                 salt BLOB NOT NULL CHECK(length(salt)=32),
                 wrapped TEXT NOT NULL,
                 remaining INTEGER NOT NULL CHECK(remaining BETWEEN 1 AND 5)
             );
             PRAGMA user_version=3;
             COMMIT;",
        )
        .map_err(|_| "Could not initialize account database")?;
    }
    Ok(db)
}
pub(crate) fn installation_device_id(root: &Path) -> Result<uuid::Uuid, String> {
    let db = db(root)?;
    let error = |_| "Could not persist this installation's device identifier.";
    // An additive table leaves the existing cache readable by older clients.
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS installation_device (
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            identifier TEXT NOT NULL
        );",
    )
    .map_err(error)?;
    db.execute(
        "INSERT INTO installation_device (singleton, identifier) VALUES (1, ?1)
         ON CONFLICT(singleton) DO NOTHING",
        [uuid::Uuid::new_v4().to_string()],
    )
    .map_err(error)?;
    let identifier: String = db
        .query_row(
            "SELECT identifier FROM installation_device WHERE singleton = 1",
            [],
            |row| row.get(0),
        )
        .map_err(error)?;
    uuid::Uuid::parse_str(&identifier)
        .map_err(|_| "The saved installation device identifier is invalid.".into())
}

pub fn accounts(root: &Path) -> Result<Vec<SavedAccount>, String> {
    if !root.join("accounts.sqlite3").is_file() {
        return Ok(Vec::new());
    }
    let db = db(root)?;
    let mut stmt = db
        .prepare(
            "SELECT metadata, biometric_unlock.account_id IS NOT NULL FROM accounts
                  LEFT JOIN biometric_unlock ON accounts.id = biometric_unlock.account_id
                  ORDER BY updated DESC",
        )
        .map_err(|_| "Could not list accounts")?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
        })
        .map_err(|_| "Could not list accounts")?;
    let mut result = Vec::new();
    for row in rows {
        let (value, biometric_unlock) = row.map_err(|_| "Could not read account metadata")?;
        let mut account: SavedAccount =
            serde_json::from_str(&value).map_err(|_| "Saved account metadata is damaged")?;
        if account_id(&account.config)? != account.id {
            return Err("Saved account identity is damaged".into());
        }
        account.biometric_unlock = biometric_unlock && crate::biometric::SUPPORTED;
        result.push(account);
    }
    Ok(result)
}
pub fn forget(root: &Path, id: &str) -> Result<(), String> {
    let mut db = db(root)?;
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "Could not start account removal")?;
    remove_biometric_credential(root, &transaction, id)?;
    transaction
        .execute("DELETE FROM accounts WHERE id=?1", [id])
        .map_err(|_| "Could not remove saved account")?;
    transaction
        .commit()
        .map_err(|_| "Could not commit account removal".into())
}

fn credential(db: &rusqlite::Connection, id: &str) -> Result<Option<String>, String> {
    db.query_row(
        "SELECT credential FROM biometric_unlock WHERE account_id=?1",
        [id],
        |row| row.get(0),
    )
    .optional()
    .map_err(|_| "Could not read biometric settings".into())
}

pub(crate) fn biometric_credential(root: &Path, id: &str) -> Result<Option<String>, String> {
    credential(&db(root)?, id)
}

fn remove_biometric_credential(
    root: &Path,
    db: &rusqlite::Connection,
    id: &str,
) -> Result<(), String> {
    if crate::biometric::SUPPORTED
        && let Some(credential) = credential(db, id)?
    {
        crate::biometric::remove(root, &credential).map_err(|error| error.to_string())?;
    }
    Ok(())
}

struct PendingBiometricEnrollment {
    root: PathBuf,
    credential: String,
    persisted: bool,
}

impl Drop for PendingBiometricEnrollment {
    fn drop(&mut self) {
        if !self.persisted {
            // This also runs if the OS finishes after the account worker has
            // locked, timed out or closed its response channel.
            let _ = crate::biometric::remove(&self.root, &self.credential);
        }
    }
}

pub(crate) async fn configure_biometric(
    root: &Path,
    id: &str,
    key: Option<Zeroizing<Vec<u8>>>,
) -> Result<(), String> {
    if let Some(key) = key {
        if biometric_credential(root, id)?.is_some() {
            return Err(format!(
                "Disable {} before enabling it again.",
                crate::biometric::NAME
            ));
        }
        let native_root = root.to_owned();
        let mut native = crate::biometric::run_native(move || {
            let credential = uuid::Uuid::new_v4().simple().to_string();
            crate::biometric::store(&native_root, &credential, key)?;
            Ok(PendingBiometricEnrollment {
                root: native_root,
                credential,
                persisted: false,
            })
        })
        .await
        .map_err(|error| error.to_string())?;
        db(root)?
            .execute(
                "INSERT INTO biometric_unlock(account_id,credential) VALUES(?1,?2)",
                [id, &native.credential],
            )
            .map_err(|_| "Could not commit biometric settings")?;
        native.persisted = true;
    } else {
        let mut db = db(root)?;
        let transaction = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| "Could not start biometric settings update")?;
        remove_biometric_credential(root, &transaction, id)?;
        transaction
            .execute("DELETE FROM biometric_unlock WHERE account_id=?1", [id])
            .map_err(|_| "Could not clear biometric settings")?;
        transaction
            .commit()
            .map_err(|_| "Could not commit biometric settings")?;
    }
    Ok(())
}

pub(crate) fn load(
    root: &Path,
    config: &LoginRequest,
    password: &str,
) -> Result<Option<(Payload, MasterPasswordUnlockData)>, String> {
    load_with_key(root, config, |unlock, context| {
        unlock
            .unwrap_to_context(password, context)
            .map_err(|_| "Could not unlock local vault: wrong master password or damaged cache")
    })
}

pub(crate) fn verified_vault_key(
    root: &Path,
    config: &LoginRequest,
    password: &str,
) -> Result<Zeroizing<Vec<u8>>, String> {
    let mut key = None;
    load_with_key(root, config, |unlock, context| {
        let slot = unlock
            .unwrap_to_context(password, context)
            .map_err(|_| "Enter the master password for this cached vault.")?;
        // The SDK uses this same export for biometric unlock.
        #[allow(deprecated)]
        let user_key = context
            .dangerous_get_symmetric_key(slot)
            .map_err(|_| "Could not read the local vault key")?;
        key = Some(Zeroizing::new(user_key.to_encoded().as_ref().to_vec()));
        Ok(slot)
    })?;
    key.ok_or_else(|| "Sync the vault before enabling quick unlock.".to_owned())
}

pub(crate) fn load_with_vault_key(
    root: &Path,
    config: &LoginRequest,
    key: &[u8],
) -> Result<Option<(Payload, MasterPasswordUnlockData)>, String> {
    load_with_key(root, config, |_, context| {
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))
            .map_err(|_| "The local vault key is invalid. Use your master password.")?;
        Ok(context.add_local_symmetric_key(key))
    })
}

fn load_with_key(
    root: &Path,
    config: &LoginRequest,
    get_key: impl FnOnce(
        &MasterPasswordUnlockData,
        &mut KeyStoreContext<KeySlotIds>,
    ) -> Result<SymmetricKeySlotId, &'static str>,
) -> Result<Option<(Payload, MasterPasswordUnlockData)>, String> {
    let id = account_id(config)?;
    if !root.join("accounts.sqlite3").is_file() {
        return Ok(None);
    }
    let encoded: Option<String> = db(root)?
        .query_row(
            "SELECT envelope FROM vault_snapshots WHERE account_id=?1",
            [&id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| "Could not read cached vault")?;
    let Some(encoded) = encoded else {
        return Ok(None);
    };
    if encoded.len() > 128 * 1024 * 1024 {
        return Err("Cached vault is too large".into());
    }
    let envelope: Envelope = serde_json::from_str(&encoded)
        .map_err(|_| "Cached vault is damaged; connect to the server again")?;
    if envelope.version != 1
        || envelope.account.id != id
        || account_id(&envelope.account.config)? != id
    {
        return Err("Cached account does not match this server".into());
    }
    let store = KeyStore::<KeySlotIds>::default();
    let plaintext: Zeroizing<String> = {
        let mut context = store.context();
        let key = get_key(&envelope.unlock, &mut context)?;
        Zeroizing::new(
            envelope
                .payload
                .decrypt(&mut context, key)
                .map_err(|_| "Cached vault failed integrity verification")?,
        )
    };
    let payload: Payload =
        serde_json::from_str(&plaintext).map_err(|_| "Cached vault payload is damaged")?;
    if payload.account.id != id
        || account_id(&payload.account.config)? != id
        || payload.account != envelope.account
    {
        return Err("Cached account identity failed verification".into());
    }
    Ok(Some((payload, envelope.unlock)))
}
pub(crate) async fn save(
    root: &Path,
    config: &LoginRequest,
    client: &bitwarden_pm::PasswordManagerClient,
    state: &State,
    response: &SyncResponseModel,
) -> Result<(), String> {
    let data =
        CryptoSyncData::try_from(response).map_err(|_| "Could not read offline unlock material")?;
    let Some(unlock) = data.user_decryption.and_then(|d| d.master_password_unlock) else {
        return Err("This account does not provide offline master-password unlock material".into());
    };
    let account = SavedAccount {
        id: account_id(config)?,
        config: config.clone(),
        cached_at: chrono::Utc::now().timestamp(),
        biometric_unlock: false,
    };
    let payload = Payload {
        account: account.clone(),
        sync: response.clone(),
        tokens: state
            .tokens
            .get()
            .await
            .map_err(|_| "Could not read session tokens")?,
        method: state
            .method
            .get()
            .await
            .map_err(|_| "Could not read login method")?,
    };
    let plaintext = Zeroizing::new(
        serde_json::to_string(&payload).map_err(|_| "Could not encode cached vault")?,
    );
    let encrypted = plaintext
        .as_str()
        .encrypt(
            &mut client.0.internal.get_key_store().context(),
            SymmetricKeySlotId::User,
        )
        .map_err(|_| "Could not encrypt cached vault")?;
    let envelope = Envelope {
        version: 1,
        account: account.clone(),
        unlock,
        payload: encrypted,
    };
    store(root, &envelope)
}
fn store(root: &Path, envelope: &Envelope) -> Result<(), String> {
    let account = &envelope.account;
    let encoded = serde_json::to_string(envelope).map_err(|_| "Could not encode cache envelope")?;
    if encoded.len() > 128 * 1024 * 1024 {
        return Err("Encrypted cache exceeds the supported size".into());
    }
    let mut db = db(root)?;
    let transaction = db
        .transaction()
        .map_err(|_| "Could not start cache transaction")?;
    transaction.execute("INSERT INTO accounts(id,metadata,updated) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET metadata=excluded.metadata,updated=excluded.updated",rusqlite::params![account.id,serde_json::to_string(&account).map_err(|_|"Could not encode account metadata")?,account.cached_at]).map_err(|_|"Could not update saved account")?;
    transaction.execute("INSERT INTO vault_snapshots(account_id,envelope) VALUES(?1,?2) ON CONFLICT(account_id) DO UPDATE SET envelope=excluded.envelope",rusqlite::params![account.id,encoded]).map_err(|_|"Could not update encrypted vault")?;
    transaction
        .commit()
        .map_err(|_| "Could not commit encrypted vault cache")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitwarden_crypto::{Kdf, KeyEncryptable, MasterKey};
    fn config(server: &str) -> LoginRequest {
        LoginRequest {
            region: "self-hosted".into(),
            server_url: Some(server.into()),
            server_config: None,
            email: "fixture@example.invalid".into(),
        }
    }
    fn fixture(config: LoginRequest) -> Envelope {
        fixture_with_sync(config, |_| {
            serde_json::from_value(serde_json::json!({"profile":{"name":"private-cached-marker"}}))
                .unwrap()
        })
    }

    fn fixture_with_sync(
        config: LoginRequest,
        build_sync: impl FnOnce(&bitwarden_crypto::UserKey) -> SyncResponseModel,
    ) -> Envelope {
        let kdf = Kdf::default_pbkdf2();
        let master = MasterKey::derive("synthetic-cache-password", &config.email, &kdf).unwrap();
        let (user, wrapped) = master.make_user_key().unwrap();
        let account = SavedAccount {
            id: account_id(&config).unwrap(),
            config: config.clone(),
            cached_at: 123,
            biometric_unlock: false,
        };
        let payload = Payload {
            account: account.clone(),
            sync: build_sync(&user),
            tokens: AuthenticationTokens {
                access_token: "private-access-token-marker".into(),
                refresh_token: Some("private-refresh-marker".into()),
                expires_on: 123,
            },
            method: UserLoginMethod::Username {
                client_id: "desktop".into(),
                email: config.email.clone(),
                kdf: kdf.clone(),
            },
        };
        let plaintext = Zeroizing::new(serde_json::to_string(&payload).unwrap());
        Envelope {
            version: 1,
            account,
            unlock: MasterPasswordUnlockData {
                kdf,
                salt: config.email,
                master_key_wrapped_user_key: wrapped,
                contained_key_id: None,
            },
            payload: plaintext.as_str().encrypt_with_key(&user.0).unwrap(),
        }
    }
    #[test]
    fn cache_written_before_the_sdk_added_a_key_id_still_unlocks() {
        let root = tempfile::tempdir().unwrap();
        let config = config("https://old-cache.example.invalid");
        let envelope = fixture(config.clone());
        store(root.path(), &envelope).unwrap();

        let mut old = serde_json::to_value(&envelope).unwrap();
        let unlock = old["unlock"].as_object_mut().unwrap();
        assert!(unlock.remove("containedKeyId").is_some());
        db(root.path())
            .unwrap()
            .execute(
                "UPDATE vault_snapshots SET envelope=?1 WHERE account_id=?2",
                [old.to_string(), envelope.account.id],
            )
            .unwrap();

        let (payload, _) = load(root.path(), &config, "synthetic-cache-password")
            .unwrap()
            .unwrap();
        assert_eq!(payload.tokens.access_token, "private-access-token-marker");
    }
    #[test]
    fn database_roundtrip_is_account_isolated_authenticated_and_contains_no_plaintext_tokens() {
        let root = tempfile::tempdir().unwrap();
        let a = config("https://one.example.invalid");
        let b = config("https://two.example.invalid");
        let first = fixture(a.clone());
        let second = fixture(b.clone());
        assert_ne!(first.account.id, second.account.id);
        store(root.path(), &first).unwrap();
        store(root.path(), &second).unwrap();
        assert_eq!(accounts(root.path()).unwrap().len(), 2);
        let conn = db(root.path()).unwrap();
        conn.execute_batch("CREATE TRIGGER fail_snapshot BEFORE INSERT ON vault_snapshots BEGIN SELECT RAISE(ABORT,'synthetic transaction failure'); END;").unwrap();
        let mut interrupted = fixture(a.clone());
        interrupted.account.cached_at = 999;
        assert!(store(root.path(), &interrupted).is_err());
        assert_eq!(
            accounts(root.path())
                .unwrap()
                .iter()
                .find(|account| account.id == first.account.id)
                .unwrap()
                .cached_at,
            123
        );
        conn.execute_batch("DROP TRIGGER fail_snapshot;").unwrap();
        drop(conn);

        assert!(load(root.path(), &a, "wrong-password").is_err());
        let (payload, _) = load(root.path(), &a, "synthetic-cache-password")
            .unwrap()
            .unwrap();
        assert_eq!(payload.tokens.access_token, "private-access-token-marker");
        assert!(
            load(
                root.path(),
                &config("https://missing.example.invalid"),
                "synthetic-cache-password"
            )
            .unwrap()
            .is_none()
        );
        // The main database and sidecars must not contain vault/profile/token plaintext.
        for file in std::fs::read_dir(root.path()).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            for secret in [
                "private-cached-marker",
                "private-access-token-marker",
                "private-refresh-marker",
                "synthetic-cache-password",
            ] {
                assert!(
                    !bytes
                        .windows(secret.len())
                        .any(|window| window == secret.as_bytes())
                );
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(root.path().join("accounts.sqlite3"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        let mut tampered = fixture(a.clone());
        tampered.account.cached_at = 456;
        store(root.path(), &tampered).unwrap();
        assert!(load(root.path(), &a, "synthetic-cache-password").is_err());
        forget(root.path(), &first.account.id).unwrap();
        assert_eq!(accounts(root.path()).unwrap().len(), 1);
        assert!(
            load(root.path(), &a, "synthetic-cache-password")
                .unwrap()
                .is_none()
        );
        assert!(
            load(root.path(), &b, "synthetic-cache-password")
                .unwrap()
                .is_some()
        );
        let conn = db(root.path()).unwrap();
        conn.pragma_update(None, "user_version", 4).unwrap();
        drop(conn);
        assert!(accounts(root.path()).is_err());
        let conn = rusqlite::Connection::open(root.path().join("accounts.sqlite3")).unwrap();
        assert_eq!(
            conn.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                .unwrap(),
            4
        );
    }

    #[test]
    fn biometric_key_opens_only_its_own_authenticated_snapshot_after_migration() {
        let root = tempfile::tempdir().unwrap();
        let a = config("https://one.example.invalid");
        let b = config("https://two.example.invalid");
        store(root.path(), &fixture(a.clone())).unwrap();
        store(root.path(), &fixture(b.clone())).unwrap();
        // Recreate the v1 schema around pre-existing encrypted snapshots.
        db(root.path())
            .unwrap()
            .execute_batch("DROP TABLE biometric_unlock; PRAGMA user_version=1;")
            .unwrap();
        assert!(
            accounts(root.path())
                .unwrap()
                .iter()
                .all(|a| !a.biometric_unlock)
        );
        assert!(verified_vault_key(root.path(), &a, "wrong-password").is_err());
        let key = verified_vault_key(root.path(), &a, "synthetic-cache-password").unwrap();
        let (payload, _) = load_with_vault_key(root.path(), &a, &key).unwrap().unwrap();
        assert!(payload.account.config == a);
        assert!(load_with_vault_key(root.path(), &b, &key).is_err());
        assert!(load_with_vault_key(root.path(), &a, &[0; 64]).is_err());
        let key_bytes = key.as_slice();
        for file in std::fs::read_dir(root.path()).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            assert!(
                !bytes
                    .windows(key_bytes.len())
                    .any(|window| window == key_bytes)
            );
        }
    }

    #[test]
    fn installation_device_id_survives_reopening_an_existing_account_cache() {
        let root = tempfile::tempdir().unwrap();
        let different_installation = tempfile::tempdir().unwrap();
        let account = fixture(config("https://one.example.invalid"));
        store(root.path(), &account).unwrap();

        let id = installation_device_id(root.path()).unwrap();
        assert_eq!(installation_device_id(root.path()).unwrap(), id);
        assert_ne!(
            installation_device_id(different_installation.path()).unwrap(),
            id
        );
        assert_eq!(accounts(root.path()).unwrap()[0].id, account.account.id);
    }

    #[tokio::test]
    async fn offline_session_checks_master_password_for_plaintext_export() {
        use crate::service::{ExportAuthorization, LoginOutcome, VaultService};

        let root = tempfile::tempdir().unwrap();
        let config = config("https://one.example.invalid");
        store(root.path(), &biometric_fixture(config.clone())).unwrap();
        let mut service = VaultService::default().with_account_cache(Some(root.path().to_owned()));
        let password = || Zeroizing::new("synthetic-cache-password".into());
        let LoginOutcome::Authenticated { snapshot } =
            service.login(config, password()).await.unwrap()
        else {
            panic!("expected cached login");
        };
        assert!(snapshot.offline);
        let permit = service
            .authorize_plaintext_export(password())
            .await
            .unwrap();
        let incorrect = service
            .authorize_plaintext_export(Zeroizing::new("wrong-password".into()))
            .await;
        assert!(matches!(incorrect, Err(message) if message == "Incorrect master password."));
        let export_path = root.path().join("plaintext.json");
        let denied = service
            .export_file(&export_path, ExportAuthorization::Plaintext(permit))
            .await;
        assert!(
            matches!(denied, Err(message) if message.contains("Confirm your master password again"))
        );
        assert!(!export_path.exists());
        let permit = service
            .authorize_plaintext_export(password())
            .await
            .unwrap();
        service.lock();
        assert!(
            service
                .export_file(&export_path, ExportAuthorization::Plaintext(permit))
                .await
                .is_err()
        );
        assert!(!export_path.exists());
    }

    const BIOMETRIC_FIXTURE_FOLDER: &str = "Synthetic biometric folder";

    fn biometric_fixture(config: LoginRequest) -> Envelope {
        fixture_with_sync(config, |user| {
            let pair = user.make_key_pair().unwrap();
            serde_json::from_value(serde_json::json!({
                "profile": {
                    "id": uuid::Uuid::new_v4(),
                    "accountKeys": {
                        "publicKeyEncryptionKeyPair": {
                            "wrappedPrivateKey": pair.private.to_string(),
                            "publicKey": pair.public.to_string()
                        }
                    }
                },
                "folders": [{
                    "id": uuid::Uuid::new_v4(),
                    "name": BIOMETRIC_FIXTURE_FOLDER.encrypt_with_key(&user.0).unwrap().to_string(),
                    "revisionDate": "2026-01-01T00:00:00Z"
                }]
            }))
            .unwrap()
        })
    }

    #[tokio::test]
    async fn persistent_pin_survives_restart_and_counts_failures_across_workers() {
        use crate::{PinMode, PinSessions, service::VaultService};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let account = config("https://one.example.invalid");
        let other = config("https://other.example.invalid");
        let id = account_id(&account).unwrap();
        store(root, &biometric_fixture(account.clone())).unwrap();
        store(root, &biometric_fixture(other.clone())).unwrap();
        // Upgrade an existing v2 cache without losing either account.
        db(root)
            .unwrap()
            .execute_batch("DROP TABLE pin_unlock; PRAGMA user_version=2;")
            .unwrap();
        let restart = || {
            let mut service = VaultService::default().with_account_cache(Some(root.to_owned()));
            service.pins = PinSessions::restore(root).unwrap();
            service
        };
        let password = || Zeroizing::new("synthetic-cache-password".into());
        let pin = || Zeroizing::new("0123456789012345".into());
        let wrong = || Zeroizing::new("111111".into());
        let mut service = restart();
        service.login(account.clone(), password()).await.unwrap();
        let permit = service.authorize_pin(password()).await.unwrap();
        service
            .configure_pin(Some((permit, pin(), PinMode::Persistent)))
            .await
            .unwrap();
        drop(service);
        for file in std::fs::read_dir(root).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            assert!(!bytes.windows(pin().len()).any(|w| w == b"0123456789012345"));
        }
        let mut fresh = restart();
        assert!(fresh.pins.persistent(&id));
        assert!(!fresh.pins.enabled(&account_id(&other).unwrap()));
        assert!(fresh.unlock_pin(other, pin()).await.is_err());
        assert!(fresh.unlock_pin(account.clone(), wrong()).await.is_err());
        let mut unlocked = restart();
        unlocked.unlock_pin(account.clone(), pin()).await.unwrap();
        assert!(unlocked.authorize_plaintext_export(pin()).await.is_err());
        for attempt in 1..=5 {
            let mut next = restart();
            assert!(next.unlock_pin(account.clone(), wrong()).await.is_err());
            assert!(next.is_locked());
            assert_eq!(next.pins.enabled(&id), attempt < 5);
            assert_eq!(restart().pins.enabled(&id), attempt < 5);
        }
        // Even a worker with an old enrollment cannot bypass the committed lockout.
        assert!(fresh.unlock_pin(account, pin()).await.is_err());
        assert!(!fresh.pins.enabled(&id));
    }

    #[tokio::test]
    async fn changing_disabling_or_forgetting_pin_revokes_the_stored_key() {
        use crate::{PinMode, PinSessions, service::VaultService};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let account = config("https://one.example.invalid");
        let id = account_id(&account).unwrap();
        store(root, &biometric_fixture(account.clone())).unwrap();
        let password = || Zeroizing::new("synthetic-cache-password".into());
        let pin = || Zeroizing::new("0123456789012345".into());
        let mut service = VaultService::default().with_account_cache(Some(root.to_owned()));
        service.login(account.clone(), password()).await.unwrap();
        for mode in [PinMode::Session, PinMode::Persistent] {
            let permit = service.authorize_pin(password()).await.unwrap();
            service
                .configure_pin(Some((permit, pin(), PinMode::Persistent)))
                .await
                .unwrap();
            let stale = PinSessions::restore(root).unwrap();
            let permit = service.authorize_pin(password()).await.unwrap();
            service
                .configure_pin(Some((permit, Zeroizing::new("999999".into()), mode)))
                .await
                .unwrap();
            assert!(stale.unlock(root, &id, &pin()).is_err());
            assert_eq!(
                PinSessions::restore(root).unwrap().enabled(&id),
                mode == PinMode::Persistent
            );
            assert!(service.pins.unlock(root, &id, "999999").is_ok());
            service.configure_pin(None).await.unwrap();
            assert!(!PinSessions::restore(root).unwrap().enabled(&id));
        }
        let permit = service.authorize_pin(password()).await.unwrap();
        service
            .configure_pin(Some((permit, pin(), PinMode::Persistent)))
            .await
            .unwrap();
        forget(root, &id).unwrap();
        assert!(!PinSessions::restore(root).unwrap().enabled(&id));
        assert!(service.unlock_pin(account, pin()).await.is_err());
    }

    #[tokio::test]
    async fn pin_authorization_is_bound_to_the_dialog_and_unlocked_session() {
        let root = tempfile::tempdir().unwrap();
        let account = config("https://one.example.invalid");
        store(root.path(), &biometric_fixture(account.clone())).unwrap();
        let password = || Zeroizing::new("synthetic-cache-password".into());
        let pin = || Zeroizing::new("012345".into());
        let mut service = crate::service::VaultService::default()
            .with_account_cache(Some(root.path().to_owned()));
        service.login(account.clone(), password()).await.unwrap();
        let old = service.authorize_pin(password()).await.unwrap();
        let current = service.authorize_pin(password()).await.unwrap();
        assert!(
            service
                .configure_pin(Some((old, pin(), crate::PinMode::Session)))
                .await
                .is_err()
        );
        assert!(
            service
                .configure_pin(Some((current, pin(), crate::PinMode::Session)))
                .await
                .is_err()
        );
        let permit = service.authorize_pin(password()).await.unwrap();
        service.lock();
        service.login(account, password()).await.unwrap();
        assert!(
            service
                .configure_pin(Some((permit, pin(), crate::PinMode::Session)))
                .await
                .is_err()
        );
        let permit = service.authorize_pin(password()).await.unwrap();
        tokio::time::pause();
        tokio::time::advance(std::time::Duration::from_secs(121)).await;
        assert!(
            service
                .configure_pin(Some((permit, pin(), crate::PinMode::Session)))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn timed_out_pin_setup_cannot_enable_pin_after_worker_exit() {
        let root = tempfile::tempdir().unwrap();
        let account = config("https://one.example.invalid");
        let id = account_id(&account).unwrap();
        store(root.path(), &biometric_fixture(account.clone())).unwrap();
        let password = || Zeroizing::new("synthetic-cache-password".into());
        let mut service = crate::service::VaultService::default()
            .with_account_cache(Some(root.path().to_owned()));
        service.login(account, password()).await.unwrap();
        let sessions = service.pins.clone();
        let permit = service.authorize_pin(password()).await.unwrap();
        tokio::time::pause();
        let result = {
            let save = service.configure_pin(Some((
                permit,
                Zeroizing::new("012345".into()),
                crate::PinMode::Persistent,
            )));
            tokio::pin!(save);
            tokio::select! {
                biased;
                _ = &mut save => panic!("PIN derivation blocked the account runtime"),
                _ = std::future::ready(()) => {}
            }
            tokio::time::advance(std::time::Duration::from_secs(16)).await;
            save.await
        };
        assert!(result.unwrap_err().contains("timed out"));
        drop(service);
        assert!(!sessions.enabled(&id));
        assert!(
            !crate::PinSessions::restore(root.path())
                .unwrap()
                .enabled(&id)
        );
    }

    #[tokio::test]
    async fn pin_unlock_survives_worker_replacement_but_not_restart_or_five_failures() {
        use crate::service::{LoginOutcome, VaultService};
        let root = tempfile::tempdir().unwrap();
        let account = config("https://one.example.invalid");
        let id = account_id(&account).unwrap();
        store(root.path(), &biometric_fixture(account.clone())).unwrap();
        let worker = || VaultService::default().with_account_cache(Some(root.path().to_owned()));
        let password = || Zeroizing::new("synthetic-cache-password".into());
        let pin = || Zeroizing::new("012345".into());
        let wrong = || Zeroizing::new("000000".into());
        let mut service = worker();
        assert!(service.authorize_pin(password()).await.is_err());
        service.login(account.clone(), password()).await.unwrap();
        assert!(service.authorize_pin(wrong()).await.is_err());
        assert!(
            service
                .configure_pin(Some((Default::default(), pin(), crate::PinMode::Session)))
                .await
                .is_err()
        );
        let permit = service.authorize_pin(password()).await.unwrap();
        assert!(
            service
                .configure_pin(Some((
                    permit,
                    Zeroizing::new("12345a".into()),
                    crate::PinMode::Session
                )))
                .await
                .is_err()
        );
        let permit = service.authorize_pin(password()).await.unwrap();
        service
            .configure_pin(Some((permit, pin(), crate::PinMode::Session)))
            .await
            .unwrap();
        let sessions = service.pins.clone();
        drop(service);
        let mut next = worker();
        assert!(next.unlock_pin(account.clone(), pin()).await.is_err());
        next.pins = sessions.clone();
        assert!(
            next.unlock_pin(config("https://other.example.invalid"), pin())
                .await
                .is_err()
        );
        assert!(next.unlock_pin(account.clone(), wrong()).await.is_err());
        let LoginOutcome::Authenticated { snapshot } =
            next.unlock_pin(account.clone(), pin()).await.unwrap()
        else {
            panic!("expected offline unlock")
        };
        assert!(snapshot.offline);
        assert_eq!(snapshot.folders[0].name, BIOMETRIC_FIXTURE_FOLDER);
        assert!(next.authorize_plaintext_export(pin()).await.is_err());
        next.configure_pin(None).await.unwrap();
        assert!(!sessions.enabled(&id));
        let permit = next.authorize_pin(password()).await.unwrap();
        next.configure_pin(Some((permit, pin(), crate::PinMode::Session)))
            .await
            .unwrap();
        for attempt in 1..=5 {
            let mut retry = worker();
            retry.pins = sessions.clone();
            assert!(retry.unlock_pin(account.clone(), wrong()).await.is_err());
            assert!(retry.is_locked());
            assert_eq!(sessions.enabled(&id), attempt < 5);
        }
        assert!(next.unlock_pin(account, pin()).await.is_err());
    }

    #[tokio::test]
    async fn biometric_key_restores_an_offline_session_without_a_reauthentication_password() {
        use crate::service::{LoginOutcome, VaultService};

        let root = tempfile::tempdir().unwrap();
        let config = config("https://one.example.invalid");
        let envelope = biometric_fixture(config.clone());
        store(root.path(), &envelope).unwrap();
        let key = verified_vault_key(root.path(), &config, "synthetic-cache-password").unwrap();
        let mut service = VaultService::default().with_account_cache(Some(root.path().to_owned()));
        let LoginOutcome::Authenticated { snapshot } = service
            .restore_with_vault_key(config.clone(), key)
            .await
            .unwrap()
        else {
            panic!("A local key must restore the account without requesting a second factor");
        };
        assert_eq!(
            snapshot.account_id.as_deref(),
            Some(envelope.account.id.as_str())
        );
        assert!(snapshot.offline);
        assert_eq!(snapshot.folders[0].name, BIOMETRIC_FIXTURE_FOLDER);
        assert!(
            service
                .reauthenticate_cached(|_| {})
                .await
                .unwrap()
                .is_none()
        );
        service.lock();
        assert!(service.is_locked());
        assert!(service.snapshot().await.is_err());
    }

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "requires an interactive Windows session with Hello configured"]
    async fn windows_hello_enrollment_unlock_cancellation_and_disable() {
        use crate::service::{LoginOutcome, VaultService};

        let root = tempfile::tempdir().unwrap();
        let config = config("https://one.example.invalid");
        store(root.path(), &biometric_fixture(config.clone())).unwrap();
        let mut service = VaultService::default().with_account_cache(Some(root.path().to_owned()));
        service
            .login(
                config.clone(),
                Zeroizing::new("synthetic-cache-password".into()),
            )
            .await
            .unwrap();
        assert!(
            service
                .configure_biometric(Some(Zeroizing::new("wrong password".into())))
                .await
                .is_err()
        );
        assert!(!accounts(root.path()).unwrap()[0].biometric_unlock);
        println!("Confirm Windows Hello enrollment and signing.");
        service
            .configure_biometric(Some(Zeroizing::new("synthetic-cache-password".into())))
            .await
            .unwrap();
        assert!(accounts(root.path()).unwrap()[0].biometric_unlock);
        drop(service);
        let mut service = VaultService::default().with_account_cache(Some(root.path().to_owned()));
        println!("Cancel the next Windows Hello unlock prompt.");
        assert!(service.unlock_biometric(config.clone()).await.is_err());
        assert!(service.is_locked());
        assert!(accounts(root.path()).unwrap()[0].biometric_unlock);
        let LoginOutcome::Authenticated { snapshot } = service
            .login(
                config.clone(),
                Zeroizing::new("synthetic-cache-password".into()),
            )
            .await
            .unwrap()
        else {
            panic!("Master password fallback requested online authentication");
        };
        assert!(snapshot.offline);
        service.lock();
        println!("Confirm the next Windows Hello unlock prompt.");
        let LoginOutcome::Authenticated { snapshot } =
            service.unlock_biometric(config.clone()).await.unwrap()
        else {
            panic!("Windows Hello requested online authentication");
        };
        assert!(snapshot.offline);
        assert_eq!(snapshot.folders[0].name, BIOMETRIC_FIXTURE_FOLDER);
        service.configure_biometric(None).await.unwrap();
        assert!(!accounts(root.path()).unwrap()[0].biometric_unlock);
        service.lock();
        assert!(service.unlock_biometric(config).await.is_err());
        assert!(service.is_locked());
    }
}
