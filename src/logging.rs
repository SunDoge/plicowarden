use std::{
    fs::{self, DirBuilder, File, Metadata, OpenOptions},
    io::{self, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use tracing::Level;
use tracing_subscriber::{
    Layer,
    filter::{dynamic_filter_fn, filter_fn},
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

mod recorder;
pub(crate) use recorder::Status;
pub use recorder::{Action, FlightRecorder};

const APP_TARGET: &str = "plicowarden::app_log";
const AUTH_TARGET: &str = "plicowarden_sdk::service::diagnostics";
pub(crate) const RECORDER_TARGET: &str = "plicowarden::flight_recorder";
const MAX_LOG_BYTES: u64 = 512 * 1024;

pub fn init(data_dir: Option<&Path>, auth_trace: bool) -> Option<FlightRecorder> {
    let log = data_dir.and_then(|dir| RollingLog::new(dir.join("logs")).ok());
    let recorder = log.as_ref().map(|log| FlightRecorder::new(log.0.clone()));
    subscriber(log, auth_trace, recorder.clone())
        .try_init()
        .ok()?;
    recorder
}

fn subscriber(
    log: Option<RollingLog>,
    auth_trace: bool,
    recorder: Option<FlightRecorder>,
) -> impl tracing::Subscriber + Send + Sync {
    let disk = log.map(|log| {
        fmt::layer()
            .with_ansi(false)
            .with_target(false)
            .with_writer(move || log.clone())
            .with_filter(filter_fn(|metadata| {
                metadata.target() == APP_TARGET && *metadata.level() <= Level::INFO
            }))
    });
    let diagnostics = auth_trace.then(|| {
        fmt::layer()
            .with_ansi(false)
            .with_writer(io::stderr)
            .with_filter(filter_fn(|metadata| {
                metadata.target() == AUTH_TARGET && *metadata.level() <= Level::INFO
            }))
    });
    let recording = recorder.map(|recorder| {
        let writer = recorder.clone();
        let allows = |metadata: &tracing::Metadata<'_>| {
            metadata.is_event()
                && matches!(
                    metadata.target(),
                    APP_TARGET | AUTH_TARGET | RECORDER_TARGET
                )
                && *metadata.level() <= Level::INFO
        };
        fmt::layer()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .with_filter(
                dynamic_filter_fn(move |metadata, _| allows(metadata) && recorder.is_recording())
                    .with_callsite_filter(move |metadata| {
                        if allows(metadata) {
                            tracing::subscriber::Interest::sometimes()
                        } else {
                            tracing::subscriber::Interest::never()
                        }
                    }),
            )
    });
    tracing_subscriber::registry()
        .with(disk)
        .with(diagnostics)
        .with(recording)
}

#[derive(Clone)]
struct RollingLog(PathBuf);

impl RollingLog {
    fn new(dir: PathBuf) -> io::Result<Self> {
        let mut builder = DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir)?;
        let metadata = fs::symlink_metadata(&dir)?;
        if !metadata.is_dir() || !is_private(&metadata) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(Self(dir))
    }
}

impl Write for RollingLog {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let len = bytes.len() as u64;
        if len > MAX_LOG_BYTES {
            return Ok(bytes.len());
        }
        // Lock a stable path while replacing or writing either log file.
        let lock = open_private(&self.0.join("app.lock"))?;
        lock.try_lock().map_err(io::Error::from)?;
        let path = self.0.join("app.log");
        let mut file = open_private(&path)?;
        let size = file.metadata()?.len();
        if size > MAX_LOG_BYTES {
            // An externally enlarged log must not become an oversized archive.
            file.set_len(0)?;
        } else if size + len > MAX_LOG_BYTES {
            drop(file);
            fs::rename(&path, self.0.join("app.log.1"))?;
            file = open_private(&path)?;
        }
        file.seek(SeekFrom::End(0))?;
        file.write_all(bytes)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn open_private(path: &Path) -> io::Result<File> {
    let mut options = private_options();
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && is_private(&metadata) => options.open(path),
        Ok(_) => Err(io::ErrorKind::PermissionDenied.into()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => options.create_new(true).open(path),
        Err(err) => Err(err),
    }
}

fn private_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

fn is_private(metadata: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        metadata.mode() & 0o077 == 0 && (!metadata.is_file() || metadata.nlink() == 1)
    }
    #[cfg(not(unix))]
    {
        // Files inherit the ACL of the per-user application data directory.
        let _ = metadata;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flight_recorder_switches_safe_tracing_on_and_off() {
        let root = tempfile::tempdir().unwrap();
        let recorder = FlightRecorder::new(root.path().into());
        let auth_event = |label| tracing::info!(target: AUTH_TARGET, label);
        tracing::subscriber::with_default(subscriber(None, false, Some(recorder.clone())), || {
            auth_event("before start");
            recorder.start().unwrap();
            auth_event("approved diagnostic");
            tracing::error!(target: "bitwarden_sdk", "excluded dependency event");
            recorder.stop();
            auth_event("after stop");
        });
        let captured = fs::read_to_string(root.path().join("flight-recorder.log")).unwrap();
        assert!(captured.contains("approved diagnostic"));
        assert!(!captured.contains("before start"));
        assert!(!captured.contains("excluded dependency event"));
        assert!(!captured.contains("after stop"));
    }

    #[test]
    fn disk_only_writes_allowed_application_events() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("logs");
        let log = RollingLog::new(dir.clone()).unwrap();
        tracing::subscriber::with_default(subscriber(Some(log), true, None), || {
            tracing::info!(target: APP_TARGET, "application event");
            tracing::debug!(target: APP_TARGET, "debug event");
            tracing::info!(target: AUTH_TARGET, "auth trace");
            tracing::error!(target: "bitwarden_sdk", "raw SDK error");
        });
        let contents = fs::read_to_string(dir.join("app.log")).unwrap();
        assert!(contents.contains("application event"));
        assert_eq!(contents.lines().count(), 1);
    }

    #[test]
    fn rotations_keep_only_the_current_and_previous_files() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("logs");
        let mut log = RollingLog::new(dir.clone()).unwrap();
        for byte in *b"abc" {
            log.write_all(&vec![byte; MAX_LOG_BYTES as usize]).unwrap();
        }
        assert_eq!(fs::read(dir.join("app.log")).unwrap()[0], b'c');
        assert_eq!(fs::read(dir.join("app.log.1")).unwrap()[0], b'b');
        assert_eq!(fs::read_dir(dir).unwrap().count(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn log_files_are_private_and_symlinks_are_rejected() {
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("logs");
        let mut log = RollingLog::new(dir.clone()).unwrap();
        let outside = root.path().join("outside");
        fs::write(&outside, b"unchanged").unwrap();
        let path = dir.join("app.log");
        symlink(&outside, &path).unwrap();
        assert_eq!(
            log.write(b"event").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(fs::read(&outside).unwrap(), b"unchanged");
        fs::remove_file(&path).unwrap();
        log.write_all(b"event").unwrap();
        assert!(is_private(&fs::metadata(&path).unwrap()));
    }
}
