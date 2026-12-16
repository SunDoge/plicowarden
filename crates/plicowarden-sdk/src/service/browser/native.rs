use super::{Browser, protocol::Broker};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use tokio::net::{UnixListener, UnixStream};

const HOST: &str = "com.8bit.bitwarden";
const CHROME: &str = "chrome-extension://nngceckbapebfimnlniiiahkandclblb/";
const EDGE: &str = "chrome-extension://jbkfoedolllekgbhcbcoahefnbanhhlh/";

impl Browser {
    fn origins(self) -> &'static [&'static str] {
        if self == Self::Edge {
            &[CHROME, EDGE]
        } else {
            &[CHROME]
        }
    }
    fn manifest(self) -> io::Result<PathBuf> {
        let dirs = directories::BaseDirs::new().ok_or(io::ErrorKind::NotFound)?;
        #[cfg(target_os = "linux")]
        let folder = match self {
            Self::Chrome => "google-chrome",
            Self::Chromium => "chromium",
            Self::Brave => "BraveSoftware/Brave-Browser",
            Self::Edge => "microsoft-edge",
        };
        #[cfg(target_os = "macos")]
        let folder = match self {
            Self::Chrome => "Google/Chrome",
            Self::Chromium => "Chromium",
            Self::Brave => "BraveSoftware/Brave-Browser",
            Self::Edge => "Microsoft Edge",
        };
        Ok(dirs
            .config_dir()
            .join(folder)
            .join("NativeMessagingHosts")
            .join(format!("{HOST}.json")))
    }
}

fn socket(browser: Browser) -> io::Result<PathBuf> {
    let dirs =
        directories::ProjectDirs::from("", "", "Plicowarden").ok_or(io::ErrorKind::NotFound)?;
    let dir = dirs
        .runtime_dir()
        .unwrap_or(dirs.data_local_dir())
        .join("browser");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir()
        || meta.uid() != rustix::process::geteuid().as_raw()
        || meta.mode() & 0o077 != 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(dir.join(format!("{}.sock", browser.name())))
}

#[cfg(target_os = "linux")]
fn executable(pid: i32) -> io::Result<PathBuf> {
    fs::read_link(format!("/proc/{pid}/exe"))
}
#[cfg(target_os = "macos")]
fn executable(pid: i32) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let mut buf = vec![0u8; 4096];
    // SAFETY: proc_pidpath writes at most the supplied buffer length.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n <= 0 {
        return Err(io::Error::last_os_error());
    }
    buf.truncate(n as usize);
    Ok(PathBuf::from(std::ffi::OsString::from_vec(buf)))
}

fn browser_for(path: &Path, origin: &str) -> Option<Browser> {
    let browser = match path.to_str()? {
        "/opt/google/chrome/chrome"
        | "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" => Browser::Chrome,
        "/usr/lib/chromium/chromium"
        | "/usr/lib/chromium/chrome"
        | "/usr/lib64/chromium-browser/chromium-browser"
        | "/Applications/Chromium.app/Contents/MacOS/Chromium" => Browser::Chromium,
        "/opt/brave.com/brave/brave"
        | "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser" => Browser::Brave,
        "/opt/microsoft/msedge/msedge"
        | "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" => Browser::Edge,
        _ => return None,
    };
    browser.origins().contains(&origin).then_some(browser)
}

fn same_app(stream: &UnixStream) -> io::Result<()> {
    let cred = stream.peer_cred()?;
    let pid = cred.pid().ok_or(io::ErrorKind::PermissionDenied)?;
    if cred.uid() != rustix::process::geteuid().as_raw()
        || executable(pid)? != std::env::current_exe()?
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

// The browser starts this same executable with the caller's origin as argv[1].
// Handle that invocation before initializing logging, the desktop or the vault.
pub fn run_if_host() -> bool {
    let Some(origin) = std::env::args_os()
        .nth(1)
        .and_then(|v| v.into_string().ok())
    else {
        return false;
    };
    if !origin.starts_with("chrome-extension://") {
        return false;
    }
    let _ = relay(&origin);
    true
}
fn relay(origin: &str) -> io::Result<()> {
    let parent = rustix::process::getppid().ok_or(io::ErrorKind::PermissionDenied)?;
    let browser = browser_for(&executable(parent.as_raw_pid())?, origin)
        .ok_or(io::ErrorKind::PermissionDenied)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()?;
    let socket = runtime.block_on(UnixStream::connect(socket(browser)?))?;
    same_app(&socket)?;
    let mut stream = socket.into_std()?;
    stream.set_nonblocking(false)?;
    let mut writer = stream.try_clone()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut writer);
        let _ = writer.shutdown(std::net::Shutdown::Both);
    });
    let mut out = io::stdout().lock();
    let mut buf = [0; 8192];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&buf[..n])?;
        out.flush()?;
    }
}

struct Manifest {
    path: PathBuf,
    contents: Vec<u8>,
}
impl Manifest {
    fn install(path: PathBuf, exe: &Path, browser: Browser) -> io::Result<Self> {
        let contents = serde_json::to_vec_pretty(&serde_json::json!({
            "name":HOST,"description":"Plicowarden session unlock","type":"stdio",
            "path":exe,"allowed_origins":browser.origins(),
        }))?;
        fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        // Never overwrite an official host, even if a registration races us.
        match File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(mut f) => f.write_all(&contents)?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                let meta = path.symlink_metadata()?;
                if !meta.is_file()
                    || meta.len() != contents.len() as u64
                    || fs::read(&path)? != contents
                {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "A Bitwarden browser host is already registered. It was not changed.",
                    ));
                }
            }
            Err(e) => return Err(e),
        }
        Ok(Self { path, contents })
    }
}
impl Drop for Manifest {
    fn drop(&mut self) {
        if self
            .path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == self.contents.len() as u64)
            && fs::read(&self.path).ok().as_ref() == Some(&self.contents)
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) struct Registration {
    task: tokio::task::JoinHandle<()>,
    socket: PathBuf,
    _manifest: Manifest,
    _lock: File,
}
impl Registration {
    pub fn start(browser: Browser, broker: Broker) -> io::Result<Self> {
        if std::env::var_os("APPIMAGE").is_some() {
            return Err(io::Error::other(
                "Browser integration requires an installed binary with a stable path.",
            ));
        }
        let path = socket(browser)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(path.with_extension("lock"))?;
        lock.try_lock()
            .map_err(|_| io::Error::other("Browser integration is already active."))?;
        if path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_socket())
        {
            fs::remove_file(&path)?;
        }
        let manifest = Manifest::install(browser.manifest()?, &std::env::current_exe()?, browser)?;
        let listener = UnixListener::bind(&path)?;
        let task = tokio::spawn(async move {
            let mut sessions = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    result = listener.accept() => {
                        let Ok((stream, _)) = result else { break };
                        if sessions.len() >= 8 || same_app(&stream).is_err() {
                            continue;
                        }
                        let broker = broker.clone();
                        sessions.spawn(async move {
                            let _ = broker.serve(stream).await;
                        });
                    },
                    _ = sessions.join_next(), if !sessions.is_empty() => {}
                }
            }
        });
        Ok(Self {
            task,
            socket: path,
            _manifest: manifest,
            _lock: lock,
        })
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        self.task.abort();
        if self
            .socket
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_socket())
        {
            let _ = fs::remove_file(&self.socket);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_respects_other_hosts_and_origins() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("host.json");
        let exe = Path::new("/opt/plicowarden");
        let install = || Manifest::install(path.clone(), exe, Browser::Chrome);
        drop(install().unwrap());
        assert!(!path.exists());
        let active = install().unwrap();
        let content: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(content["allowed_origins"], serde_json::json!([CHROME]));
        fs::write(&path, b"existing").unwrap();
        drop(active);
        assert!(install().is_err());
        assert_eq!(fs::read(path).unwrap(), b"existing");
        let chrome = Path::new("/opt/google/chrome/chrome");
        assert!(browser_for(chrome, CHROME) == Some(Browser::Chrome));
        assert!(browser_for(chrome, EDGE).is_none());
        assert!(browser_for(Path::new("/tmp/chrome"), CHROME).is_none());
    }
}
