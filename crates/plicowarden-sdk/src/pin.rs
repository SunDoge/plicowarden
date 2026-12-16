//! Session keys survive worker replacement. Persistent unlock keeps its attempt budget in SQLite.
use bitwarden_crypto::{BitwardenLegacyKeyBytes, EncString, Kdf, PinKey, SymmetricCryptoKey};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::path::Path;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use zeroize::Zeroizing;

const UNAVAILABLE: &str = "PIN unlock unavailable. Use your master password.";
const ATTEMPTS: u8 = 5;

/// Only the matching worker-side authorization makes a permit valid.
/// Closing the dialog drops the only strong reference.
#[derive(Default)]
pub struct PinPermit(Arc<()>);

pub(crate) struct Authorization {
    permit: std::sync::Weak<()>,
    deadline: tokio::time::Instant,
    account: String,
    key: Zeroizing<Vec<u8>>,
}

impl Authorization {
    pub(crate) fn issue(account: String, key: Zeroizing<Vec<u8>>) -> (Self, PinPermit) {
        let permit = PinPermit::default();
        let authorization = Self {
            permit: Arc::downgrade(&permit.0),
            deadline: tokio::time::Instant::now() + std::time::Duration::from_secs(120),
            account,
            key,
        };
        (authorization, permit)
    }

    pub(crate) fn expired(&self) -> bool {
        self.permit.strong_count() == 0 || tokio::time::Instant::now() >= self.deadline
    }

    pub(crate) fn consume(self, account: &str, permit: PinPermit) -> Option<Zeroizing<Vec<u8>>> {
        (!self.expired()
            && self.account == account
            && self.permit.ptr_eq(&Arc::downgrade(&permit.0)))
        .then_some(self.key)
    }
}

pub(crate) struct Entry {
    salt: [u8; 32],
    wrapped: EncString,
    remaining: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PinMode {
    #[default]
    Session,
    Persistent,
}

enum Enrollment {
    Session(Entry),
    Persistent([u8; 32]),
}
impl Enrollment {
    fn salt(&self) -> [u8; 32] {
        match self {
            Self::Session(entry) => entry.salt,
            Self::Persistent(salt) => *salt,
        }
    }
}

#[derive(Clone, Default)]
pub struct PinSessions(Arc<Mutex<HashMap<String, Enrollment>>>);

fn derive(pin: &str, salt: &[u8]) -> Result<PinKey, String> {
    // Schema v3 pins the SDK Argon2id parameters so upgrades can still unlock.
    let kdf = Kdf::Argon2id {
        iterations: 6.try_into().unwrap(),
        memory: 32.try_into().unwrap(),
        parallelism: 4.try_into().unwrap(),
    };
    PinKey::derive(pin.as_bytes(), salt, &kdf).map_err(|_| UNAVAILABLE.to_owned())
}

impl PinSessions {
    /// Only load the enrollment markers at startup. Wrapped keys stay in SQLite.
    pub fn restore(root: &Path) -> Result<Self, String> {
        if !root.join("accounts.sqlite3").is_file() {
            return Ok(Self::default());
        }
        let db = crate::cache::db(root)?;
        let mut query = db.prepare("SELECT account_id, salt FROM pin_unlock WHERE length(salt)=32 AND remaining BETWEEN 1 AND 5").map_err(|_|UNAVAILABLE)?;
        let entries = query
            .query_map([], |row| {
                Ok((row.get(0)?, Enrollment::Persistent(row.get(1)?)))
            })
            .map_err(|_| UNAVAILABLE)?
            .collect::<rusqlite::Result<HashMap<_, _>>>()
            .map_err(|_| UNAVAILABLE)?;
        Ok(Self(Arc::new(Mutex::new(entries))))
    }
    pub fn persistent(&self, id: &str) -> bool {
        self.0
            .lock()
            .is_ok_and(|entries| matches!(entries.get(id), Some(Enrollment::Persistent(_))))
    }

    pub fn valid_format(pin: &str) -> bool {
        (6..=32).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit())
    }

    pub fn enabled(&self, id: &str) -> bool {
        self.0.lock().is_ok_and(|entries| entries.contains_key(id))
    }

    pub(crate) fn remove(&self, id: &str) {
        if let Ok(mut entries) = self.0.lock() {
            entries.remove(id);
        }
    }

    pub(crate) fn prepare(pin: &str, key: &[u8]) -> Result<Entry, String> {
        if !Self::valid_format(pin) {
            return Err("Use 6–32 digits for your PIN.".into());
        }
        let salt: [u8; 32] = rand::random();
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))
            .map_err(|_| UNAVAILABLE)?;
        let wrapped = derive(pin, &salt)?
            .encrypt_user_key(&key)
            .map_err(|_| UNAVAILABLE)?;
        Ok(Entry {
            salt,
            wrapped,
            remaining: ATTEMPTS,
        })
    }

    pub(crate) fn configure(
        &self,
        root: &Path,
        id: String,
        next: Option<(PinMode, Entry)>,
    ) -> Result<(), String> {
        const SAVE_ERROR: &str =
            "Could not update PIN settings. Your previous settings are unchanged.";
        let db = crate::cache::db(root)?;
        let enrollment = match next {
            Some((PinMode::Persistent, entry)) => {
                db.execute("INSERT INTO pin_unlock(account_id,salt,wrapped,remaining) VALUES(?1,?2,?3,?4)
                    ON CONFLICT(account_id) DO UPDATE SET salt=excluded.salt,wrapped=excluded.wrapped,remaining=excluded.remaining",
                    params![id,entry.salt,entry.wrapped.to_string(),entry.remaining]).map_err(|_|SAVE_ERROR)?;
                Some(Enrollment::Persistent(entry.salt))
            }
            other => {
                // Switching back to session-only must revoke any previously stored key.
                db.execute("DELETE FROM pin_unlock WHERE account_id=?1", [&id])
                    .map_err(|_| SAVE_ERROR)?;
                other.map(|(_, entry)| Enrollment::Session(entry))
            }
        };
        let mut entries = self.0.lock().map_err(|_| UNAVAILABLE)?;
        if let Some(value) = enrollment {
            entries.insert(id, value);
        } else {
            entries.remove(&id);
        }
        Ok(())
    }

    pub(crate) fn unlock(
        &self,
        root: &Path,
        id: &str,
        pin: &str,
    ) -> Result<Zeroizing<Vec<u8>>, String> {
        let (salt, persistent) = {
            let entries = self.0.lock().map_err(|_| UNAVAILABLE)?;
            let entry = entries.get(id).ok_or(UNAVAILABLE)?;
            (entry.salt(), matches!(entry, Enrollment::Persistent(_)))
        };
        // Never hold the UI mutex or a database transaction during Argon2.
        let derived = derive(pin, &salt)?;
        if persistent {
            let mut db = crate::cache::db(root)?;
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|_| UNAVAILABLE)?;
            // A concurrent change of PIN invalidates this attempt. Only the current
            // enrollment can consume attempts or reset the counter.
            let row = tx
                .query_row(
                    "SELECT wrapped,remaining FROM pin_unlock WHERE account_id=?1 AND salt=?2",
                    params![id, salt],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, u8>(1)?)),
                )
                .optional()
                .map_err(|_| UNAVAILABLE)?;
            let Some((wrapped, remaining)) = row else {
                self.remove_matching(id, salt);
                return Err(UNAVAILABLE.into());
            };
            let wrapped = wrapped.parse::<EncString>().map_err(|_| UNAVAILABLE)?;
            if !matches!(wrapped, EncString::Aes256Cbc_HmacSha256_B64 { .. })
                || !(1..=ATTEMPTS).contains(&remaining)
            {
                return Err(UNAVAILABLE.into());
            }
            let mut entry = Entry {
                salt,
                wrapped,
                remaining,
            };
            let result = entry.attempt(derived);
            if entry.remaining == 0 {
                tx.execute("DELETE FROM pin_unlock WHERE account_id=?1", [id])
                    .map_err(|_| UNAVAILABLE)?;
            } else {
                tx.execute(
                    "UPDATE pin_unlock SET remaining=?1 WHERE account_id=?2",
                    params![entry.remaining, id],
                )
                .map_err(|_| UNAVAILABLE)?;
            }
            tx.commit().map_err(|_| UNAVAILABLE)?;
            if entry.remaining == 0 {
                self.remove_matching(id, salt);
            }
            return result;
        }
        let mut entries = self.0.lock().map_err(|_| UNAVAILABLE)?;
        let Some(Enrollment::Session(entry)) = entries.get_mut(id).filter(|e| e.salt() == salt)
        else {
            return Err(UNAVAILABLE.into());
        };
        let result = entry.attempt(derived);
        if entry.remaining == 0 {
            entries.remove(id);
        }
        result
    }

    fn remove_matching(&self, id: &str, salt: [u8; 32]) {
        if let Ok(mut entries) = self.0.lock()
            && entries.get(id).is_some_and(|e| e.salt() == salt)
        {
            entries.remove(id);
        }
    }
}
impl Entry {
    fn attempt(&mut self, derived: PinKey) -> Result<Zeroizing<Vec<u8>>, String> {
        match derived.decrypt_user_key(self.wrapped.clone()) {
            Ok(key) => {
                self.remaining = ATTEMPTS;
                Ok(Zeroizing::new(key.to_encoded().as_ref().to_vec()))
            }
            Err(_) => {
                self.remaining -= 1;
                if self.remaining == 0 {
                    return Err(
                        "PIN disabled after 5 incorrect attempts. Use your master password.".into(),
                    );
                }
                Err(format!("Incorrect PIN. Attempts left: {}.", self.remaining))
            }
        }
    }
}
