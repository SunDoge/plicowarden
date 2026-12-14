//! Account workers are replaced on lock. Only PIN-wrapped keys survive the worker.
use bitwarden_crypto::{BitwardenLegacyKeyBytes, EncString, Kdf, PinKey, SymmetricCryptoKey};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use zeroize::Zeroizing;

const UNAVAILABLE: &str = "PIN unlock unavailable. Use your master password.";
const ATTEMPTS: u8 = 5;

struct Entry {
    salt: [u8; 32],
    wrapped: EncString,
    remaining: u8,
}

#[derive(Clone, Default)]
pub struct PinSessions(Arc<Mutex<HashMap<String, Entry>>>);

fn derive(pin: &str, salt: &[u8]) -> Result<PinKey, String> {
    PinKey::derive(pin.as_bytes(), salt, &Kdf::default_argon2()).map_err(|_| UNAVAILABLE.to_owned())
}

impl PinSessions {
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

    pub(crate) fn enroll(&self, id: String, pin: &str, key: &[u8]) -> Result<(), String> {
        if !Self::valid_format(pin) {
            return Err("Use 6–32 digits for your PIN.".into());
        }
        let salt: [u8; 32] = rand::random();
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))
            .map_err(|_| UNAVAILABLE)?;
        let wrapped = derive(pin, &salt)?
            .encrypt_user_key(&key)
            .map_err(|_| UNAVAILABLE)?;
        self.0.lock().map_err(|_| UNAVAILABLE)?.insert(
            id,
            Entry {
                salt,
                wrapped,
                remaining: ATTEMPTS,
            },
        );
        Ok(())
    }

    pub(crate) fn unlock(&self, id: &str, pin: &str) -> Result<Zeroizing<Vec<u8>>, String> {
        let salt = self
            .0
            .lock()
            .map_err(|_| UNAVAILABLE)?
            .get(id)
            .ok_or(UNAVAILABLE)?
            .salt;
        // Keep the expensive KDF off the UI's availability check. Recheck enrollment
        // under the lock so concurrent workers share one attempt budget.
        let derived = derive(pin, &salt)?;
        let mut entries = self.0.lock().map_err(|_| UNAVAILABLE)?;
        let entry = entries
            .get_mut(id)
            .filter(|entry| entry.salt == salt)
            .ok_or(UNAVAILABLE)?;
        match derived.decrypt_user_key(entry.wrapped.clone()) {
            Ok(key) => {
                entry.remaining = ATTEMPTS;
                Ok(Zeroizing::new(key.to_encoded().as_ref().to_vec()))
            }
            Err(_) => {
                entry.remaining -= 1;
                if entry.remaining == 0 {
                    entries.remove(id);
                    return Err(
                        "PIN disabled after 5 incorrect attempts. Use your master password.".into(),
                    );
                }
                Err(format!(
                    "Incorrect PIN. Attempts left: {}.",
                    entry.remaining
                ))
            }
        }
    }
}
