use super::{Error, Path, Zeroizing};
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use rand::{TryRng, rngs::SysRng};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    sync::OnceLock,
};
use windows::{
    Security::{
        Credentials::{
            KeyCredential, KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus,
        },
        Cryptography::CryptographicBuffer,
    },
    Win32::System::{
        Com::CoIncrementMTAUsage,
        WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    },
    core::{Array, HSTRING},
};
use zeroize::Zeroize;

const VERSION: u8 = 1;
const CHALLENGE_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const HEADER_LEN: usize = 1 + CHALLENGE_LEN + NONCE_LEN;
const MAX_FILE_LEN: u64 = 4096;

struct Apartment;
impl Apartment {
    fn enter() -> Result<Self, Error> {
        static MTA_ACTIVE: OnceLock<bool> = OnceLock::new();
        // The WinRT bindings cache the credential factory for the process.
        // Keep its MTA alive for the same lifetime, including between prompts.
        // SAFETY: One increment per process, outside DLL initialization and shutdown.
        if !MTA_ACTIVE.get_or_init(|| unsafe { CoIncrementMTAUsage().is_ok() }) {
            return Err(Error::Unavailable);
        }
        // Enrollment and reads run off the UI thread. WinRT async completion
        // can be joined from this multithreaded apartment.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| Error::Unavailable)?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // Balance this thread's successful RoInitialize call.
        unsafe { RoUninitialize() }
    }
}

trait VerificationResult<T> {
    fn verify(self) -> Result<T, Error>;
}
impl<T> VerificationResult<T> for windows::core::Result<T> {
    fn verify(self) -> Result<T, Error> {
        self.map_err(|_| Error::WindowsVerification)
    }
}

fn require_verification(status: KeyCredentialStatus) -> Result<(), Error> {
    match status {
        KeyCredentialStatus::Success => Ok(()),
        KeyCredentialStatus::UserCanceled | KeyCredentialStatus::UserPrefersPassword => {
            Err(Error::WindowsCancelled)
        }
        KeyCredentialStatus::NotFound => Err(Error::WindowsCredentialMissing),
        _ => Err(Error::WindowsVerification),
    }
}

fn entry(root: &Path, id: &str) -> Result<(std::path::PathBuf, HSTRING), Error> {
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::WindowsStorage);
    }
    Ok((
        root.join(format!("windows-hello-{id}.sealed")),
        HSTRING::from(format!("io.github.sundoge.plicowarden.biometric.{id}")),
    ))
}

fn wrapping_key(
    credential: &KeyCredential,
    challenge: &[u8],
) -> Result<Zeroizing<[u8; 32]>, Error> {
    let challenge = CryptographicBuffer::CreateFromByteArray(challenge).verify()?;
    // KeyCredential uses deterministic RSA PKCS#1 signatures. Every read
    // requires Hello to sign the stored random challenge again.
    let result = credential
        .RequestSignAsync(&challenge)
        .verify()?
        .join()
        .verify()?;
    require_verification(result.Status().verify()?)?;
    let mut signature = Array::new();
    CryptographicBuffer::CopyToByteArray(&result.Result().verify()?, &mut signature).verify()?;
    if signature.is_empty() {
        return Err(Error::WindowsVerification);
    }
    let mut hash = Sha256::new();
    hash.update(b"Plicowarden Windows Hello vault wrapping key v1\0");
    hash.update(&*signature);
    let key = Zeroizing::new(hash.finalize().into());
    signature.zeroize();
    Ok(key)
}

pub(crate) fn store(root: &Path, id: &str, key: Zeroizing<Vec<u8>>) -> Result<(), Error> {
    let _apartment = Apartment::enter()?;
    let (path, name) = entry(root, id)?;
    if !KeyCredentialManager::IsSupportedAsync()
        .verify()?
        .join()
        .verify()?
    {
        return Err(Error::Unavailable);
    }
    let result =
        KeyCredentialManager::RequestCreateAsync(&name, KeyCredentialCreationOption::FailIfExists)
            .verify()?
            .join()
            .verify()?;
    require_verification(result.Status().verify()?)?;
    let stored = (|| {
        let mut header = [0; HEADER_LEN];
        header[0] = VERSION;
        SysRng
            .try_fill_bytes(&mut header[1..])
            .map_err(|_| Error::WindowsStorage)?;
        let wrapping_key = wrapping_key(
            &result.Credential().verify()?,
            &header[1..1 + CHALLENGE_LEN],
        )?;
        let nonce =
            Nonce::try_from(&header[1 + CHALLENGE_LEN..]).map_err(|_| Error::WindowsStorage)?;
        let cipher =
            Aes256Gcm::new_from_slice(wrapping_key.as_ref()).map_err(|_| Error::WindowsStorage)?;
        let sealed = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: &key,
                    aad: id.as_bytes(),
                },
            )
            .map_err(|_| Error::WindowsStorage)?;
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|_| Error::WindowsStorage)?;
        if file
            .write_all(&header)
            .and_then(|()| file.write_all(&sealed))
            .and_then(|()| file.sync_all())
            .is_err()
        {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(Error::WindowsStorage);
        }
        Ok(())
    })();
    if stored.is_err() {
        let _ = KeyCredentialManager::DeleteAsync(&name).and_then(|operation| operation.join());
    }
    stored
}

pub(crate) fn read(root: &Path, id: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    let _apartment = Apartment::enter()?;
    let (path, name) = entry(root, id)?;
    let mut sealed = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| Error::WindowsStorage)?
        .take(MAX_FILE_LEN + 1)
        .read_to_end(&mut sealed)
        .map_err(|_| Error::WindowsStorage)?;
    if sealed.len() <= HEADER_LEN || sealed.len() as u64 > MAX_FILE_LEN || sealed[0] != VERSION {
        return Err(Error::WindowsStorage);
    }
    let result = KeyCredentialManager::OpenAsync(&name)
        .verify()?
        .join()
        .verify()?;
    require_verification(result.Status().verify()?)?;
    let wrapping_key = wrapping_key(
        &result.Credential().verify()?,
        &sealed[1..1 + CHALLENGE_LEN],
    )?;
    let nonce = Nonce::try_from(&sealed[1 + CHALLENGE_LEN..HEADER_LEN])
        .map_err(|_| Error::WindowsStorage)?;
    let cipher =
        Aes256Gcm::new_from_slice(wrapping_key.as_ref()).map_err(|_| Error::WindowsStorage)?;
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &sealed[HEADER_LEN..],
                aad: id.as_bytes(),
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| Error::WindowsStorage)
}

pub(crate) fn remove(root: &Path, id: &str) -> Result<(), Error> {
    let _apartment = Apartment::enter()?;
    let (path, name) = entry(root, id)?;
    let result = KeyCredentialManager::OpenAsync(&name)
        .verify()?
        .join()
        .verify()?;
    match result.Status().verify()? {
        KeyCredentialStatus::Success => KeyCredentialManager::DeleteAsync(&name)
            .verify()?
            .join()
            .verify()?,
        KeyCredentialStatus::NotFound => {}
        _ => return Err(Error::WindowsVerification),
    }
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(Error::WindowsStorage),
    }
}
