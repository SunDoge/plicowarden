use zeroize::Zeroizing;

pub const SUPPORTED: bool = cfg!(target_os = "macos");

#[derive(Debug, snafu::Snafu)]
pub(crate) enum Error {
    #[snafu(display("Touch ID is unavailable on this device."))]
    Unavailable,
    #[cfg(target_os = "macos")]
    #[snafu(display("Could not require the current Touch ID enrollment."))]
    AccessControl,
    #[cfg(target_os = "macos")]
    #[snafu(display("Touch ID requires an app signed with Keychain access."))]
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
            -34018 => Err(Error::MissingEntitlement),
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
            _ => Err(Error::Remove { status }),
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use macos::{read, remove, store};

#[cfg(not(target_os = "macos"))]
pub(crate) fn read(_: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    Err(Error::Unavailable)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn store(_: &str, _: Zeroizing<Vec<u8>>) -> Result<(), Error> {
    Err(Error::Unavailable)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn remove(_: &str) -> Result<(), Error> {
    Err(Error::Unavailable)
}
