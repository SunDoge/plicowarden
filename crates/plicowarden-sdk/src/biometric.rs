use std::path::Path;
use zeroize::Zeroizing;

pub const SUPPORTED: bool = cfg!(any(target_os = "macos", windows));
pub const NAME: &str = if cfg!(windows) {
    "Windows Hello"
} else {
    "Touch ID"
};

#[derive(Debug, snafu::Snafu)]
pub(crate) enum Error {
    #[snafu(display("Biometric unlock is unavailable on this device."))]
    Unavailable,
    #[snafu(display("Biometric verification did not complete. Use your master password."))]
    Interrupted,
    #[cfg(windows)]
    #[snafu(display("Windows Hello was cancelled."))]
    WindowsCancelled,
    #[cfg(windows)]
    #[snafu(display("Windows Hello could not verify your identity. Use your master password."))]
    WindowsVerification,
    #[cfg(windows)]
    #[snafu(display(
        "The Windows Hello credential is missing. Unlock with your master password, then disable and re-enable Windows Hello."
    ))]
    WindowsCredentialMissing,
    #[cfg(windows)]
    #[snafu(display("Could not save or open the Windows Hello vault key."))]
    WindowsStorage,
    #[cfg(target_os = "macos")]
    #[snafu(display("Could not require the current Touch ID enrollment."))]
    AccessControl,
    #[cfg(target_os = "macos")]
    #[snafu(display(
        "macOS denied Keychain access. Sign Plicowarden.app with your own Apple signing identity and a matching provisioning profile, or use your master password."
    ))]
    MissingEntitlement,
    #[cfg(target_os = "macos")]
    #[snafu(display("Could not enable Touch ID in macOS Keychain ({status})."))]
    Store { status: i32 },
    #[cfg(target_os = "macos")]
    #[snafu(display("Touch ID could not unlock the vault. Use your master password."))]
    Read,
    #[cfg(target_os = "macos")]
    #[snafu(display("The Touch ID vault key is invalid. Use your master password."))]
    InvalidKey,
    #[cfg(target_os = "macos")]
    #[snafu(display("Could not remove the Touch ID key from macOS Keychain ({status})."))]
    Remove { status: i32 },
}

pub(crate) async fn run_native<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let (send, result) = tokio::sync::oneshot::channel();
    // An OS prompt can outlive the requesting vault session. Keep it off the
    // account runtime so locking or timing out can drop the result immediately.
    std::thread::Builder::new()
        .name("plicowarden-biometric".into())
        .spawn(move || {
            let _ = send.send(operation());
        })
        .map_err(|_| Error::Interrupted)?;
    result.await.map_err(|_| Error::Interrupted)?
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use core_foundation::{
        base::{CFType, TCFType},
        boolean::CFBoolean,
        data::CFData,
        dictionary::CFMutableDictionary,
        string::CFString,
    };
    use security_framework::access_control::{ProtectionMode, SecAccessControl};
    use security_framework_sys::{
        access_control::kSecAccessControlBiometryCurrentSet,
        base::errSecItemNotFound as ERR_SEC_ITEM_NOT_FOUND,
        item::*,
        keychain_item::{SecItemAdd, SecItemCopyMatching, SecItemDelete},
    };
    use std::{ptr, sync::Arc};

    const ERR_SEC_MISSING_ENTITLEMENT: i32 = -34018;

    fn item(credential: &str) -> CFMutableDictionary<CFString, CFType> {
        // Security exports process-lifetime constants for these dictionary keys and values.
        unsafe {
            CFMutableDictionary::from_CFType_pairs(&[
                (
                    CFString::wrap_under_get_rule(kSecClass),
                    CFString::wrap_under_get_rule(kSecClassGenericPassword).as_CFType(),
                ),
                (
                    CFString::wrap_under_get_rule(kSecUseDataProtectionKeychain),
                    CFBoolean::true_value().as_CFType(),
                ),
                (
                    CFString::wrap_under_get_rule(kSecAttrSynchronizable),
                    CFBoolean::false_value().as_CFType(),
                ),
                (
                    CFString::wrap_under_get_rule(kSecAttrService),
                    CFString::new("io.github.sundoge.plicowarden.biometric-unlock").as_CFType(),
                ),
                (
                    CFString::wrap_under_get_rule(kSecAttrAccount),
                    CFString::new(credential).as_CFType(),
                ),
            ])
        }
    }

    pub(crate) fn store(credential: &str, key: Zeroizing<Vec<u8>>) -> Result<(), Error> {
        let control = SecAccessControl::create_with_protection(
            Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
            kSecAccessControlBiometryCurrentSet,
        )
        .map_err(|_| Error::AccessControl)?;
        let mut query = item(credential);
        // CFData references the zeroizing buffer until Security has finished with it.
        struct SecretBytes(Zeroizing<Vec<u8>>);
        impl AsRef<[u8]> for SecretBytes {
            fn as_ref(&self) -> &[u8] {
                &self.0
            }
        }
        let data = CFData::from_arc(Arc::new(SecretBytes(key)));
        // SecItemAdd borrows the dictionary, and no result is requested.
        let status = unsafe {
            query.set(
                CFString::wrap_under_get_rule(kSecAttrAccessControl),
                control.as_CFType(),
            );
            query.set(
                CFString::wrap_under_get_rule(kSecValueData),
                data.as_CFType(),
            );
            SecItemAdd(query.as_concrete_TypeRef(), ptr::null_mut())
        };
        match status {
            0 => Ok(()),
            ERR_SEC_MISSING_ENTITLEMENT => Err(Error::MissingEntitlement),
            _ => Err(Error::Store { status }),
        }
    }

    pub(crate) fn read(credential: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
        let mut query = item(credential);
        let mut data = ptr::null();
        // Asking for the data directly lets Keychain enforce the biometric access control.
        let status = unsafe {
            query.set(
                CFString::wrap_under_get_rule(kSecReturnData),
                CFBoolean::true_value().as_CFType(),
            );
            SecItemCopyMatching(query.as_concrete_TypeRef(), &mut data)
        };
        if status == ERR_SEC_MISSING_ENTITLEMENT {
            return Err(Error::MissingEntitlement);
        }
        if status != 0 || data.is_null() {
            return Err(Error::Read);
        }
        // SecItemCopyMatching returns an owned object on success.
        let value = unsafe { CFType::wrap_under_create_rule(data) };
        let value = value.downcast_into::<CFData>().ok_or(Error::InvalidKey)?;
        Ok(Zeroizing::new(value.bytes().to_vec()))
    }

    pub(crate) fn remove(credential: &str) -> Result<(), Error> {
        let query = item(credential);
        // SecItemDelete borrows the query and targets only this app's credential.
        let status = unsafe { SecItemDelete(query.as_concrete_TypeRef()) };
        match status {
            0 | ERR_SEC_ITEM_NOT_FOUND => Ok(()),
            ERR_SEC_MISSING_ENTITLEMENT => Err(Error::MissingEntitlement),
            _ => Err(Error::Remove { status }),
        }
    }
}

#[cfg(windows)]
#[path = "biometric_windows.rs"]
mod windows_backend;

#[cfg(target_os = "macos")]
pub(crate) fn read(_: &Path, credential: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    macos::read(credential)
}

#[cfg(target_os = "macos")]
pub(crate) fn store(_: &Path, credential: &str, key: Zeroizing<Vec<u8>>) -> Result<(), Error> {
    macos::store(credential, key)
}

#[cfg(target_os = "macos")]
pub(crate) fn remove(_: &Path, credential: &str) -> Result<(), Error> {
    macos::remove(credential)
}

#[cfg(windows)]
pub(crate) use windows_backend::{read, remove, store};

#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn read(_: &Path, _: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    Err(Error::Unavailable)
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn store(_: &Path, _: &str, _: Zeroizing<Vec<u8>>) -> Result<(), Error> {
    Err(Error::Unavailable)
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn remove(_: &Path, _: &str) -> Result<(), Error> {
    Err(Error::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::sync::oneshot;

    struct ReturnedCredential(Option<oneshot::Sender<()>>);

    impl Drop for ReturnedCredential {
        fn drop(&mut self) {
            let _ = self.0.take().unwrap().send(());
        }
    }

    #[tokio::test]
    async fn cancelled_request_discards_late_native_credential() {
        let (started, ready) = oneshot::channel();
        let (finish, blocked) = std::sync::mpsc::channel();
        let (discarded, released) = oneshot::channel();
        let request = tokio::spawn(run_native(move || {
            let _ = started.send(());
            blocked.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(ReturnedCredential(Some(discarded)))
        }));
        ready.await.unwrap();
        request.abort();
        assert!(matches!(request.await, Err(error) if error.is_cancelled()));
        finish.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(5), released)
            .await
            .unwrap()
            .unwrap();
    }
}
