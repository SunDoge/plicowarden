use super::{MAX_LOG_BYTES, is_private, open_private, private_options};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const CAPTURE_DURATION: Duration = Duration::from_secs(10 * 60);
const NAME: &str = "flight-recorder.log";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Status {
    #[default]
    Unavailable,
    Idle,
    Recording(Instant),
    Ready,
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Start,
    Stop,
    Export,
    Discard,
}

#[derive(Clone)]
pub struct FlightRecorder {
    dir: PathBuf,
    active: Arc<Mutex<Option<Recording>>>,
}

struct Recording {
    deadline: Instant,
    file: File,
    bytes: u64,
    _lock: File,
}

impl FlightRecorder {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            active: Arc::default(),
        }
    }

    pub(crate) fn status(&self) -> Status {
        if let Some(deadline) = self.recording_deadline() {
            return Status::Recording(deadline);
        }
        if fs::symlink_metadata(self.dir.join(NAME))
            .is_ok_and(|metadata| metadata.is_file() && is_private(&metadata))
        {
            Status::Ready
        } else {
            Status::Idle
        }
    }

    fn recording_deadline(&self) -> Option<Instant> {
        let mut active = self.active.lock().unwrap();
        if active
            .as_ref()
            .is_some_and(|current| Instant::now() >= current.deadline)
        {
            *active = None;
        }
        active.as_ref().map(|current| current.deadline)
    }

    pub(super) fn is_recording(&self) -> bool {
        self.recording_deadline().is_some()
    }

    fn lock_file(&self) -> io::Result<File> {
        let file = open_private(&self.dir.join("flight-recorder.lock"))?;
        file.try_lock().map_err(io::Error::from)?;
        Ok(file)
    }

    pub(crate) fn start(&self) -> io::Result<()> {
        let mut active = self.active.lock().unwrap();
        let lock = self.lock_file()?;
        let path = self.dir.join(NAME);
        let mut file = private_options().create_new(true).open(&path)?;
        let header = format!(
            "Plicowarden {} Flight Recorder · {} {}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        if let Err(error) = file.write_all(header.as_bytes()) {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(error);
        }
        *active = Some(Recording {
            deadline: Instant::now() + CAPTURE_DURATION,
            file,
            bytes: header.len() as u64,
            _lock: lock,
        });
        drop(active);
        tracing::info!(target: super::RECORDER_TARGET, "Recording started");
        Ok(())
    }

    pub(crate) fn stop(&self) {
        *self.active.lock().unwrap() = None;
    }

    pub(crate) fn discard(&self) -> io::Result<()> {
        let _lock = self.lock_file()?;
        fs::remove_file(self.dir.join(NAME))
    }

    pub(crate) fn export(&self) -> Result<bool, &'static str> {
        let read_error = "Could not read the recording.";
        let bytes = {
            let _lock = self.lock_file().map_err(|_| read_error)?;
            let path = self.dir.join(NAME);
            let metadata = fs::symlink_metadata(&path).map_err(|_| read_error)?;
            if !metadata.is_file() || !is_private(&metadata) || metadata.len() > MAX_LOG_BYTES {
                return Err(read_error);
            }
            let mut bytes = Vec::new();
            File::open(path)
                .map_err(|_| read_error)?
                .take(MAX_LOG_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| read_error)?;
            if bytes.len() as u64 > MAX_LOG_BYTES {
                return Err(read_error);
            }
            bytes
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("plicowarden-flight-recorder.log")
            .add_filter("Log file", &["log"])
            .save_file()
        else {
            return Ok(false);
        };
        save_as(&path, &bytes)?;
        Ok(true)
    }
}

fn save_as(path: &Path, bytes: &[u8]) -> Result<(), &'static str> {
    let error = "Could not save the recording. Choose a new filename.";
    let parent = path.parent().ok_or(error)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|_| error)?;
    temporary.write_all(bytes).map_err(|_| error)?;
    temporary.as_file().sync_all().map_err(|_| error)?;
    temporary.persist_noclobber(path).map_err(|_| error)?;
    Ok(())
}

impl Write for FlightRecorder {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut active = self.active.lock().unwrap();
        let Some(current) = active.as_mut() else {
            return Ok(bytes.len());
        };
        let len = bytes.len() as u64;
        if Instant::now() >= current.deadline || current.bytes.saturating_add(len) > MAX_LOG_BYTES {
            *active = None;
            return Ok(bytes.len());
        }
        if let Err(error) = current.file.write_all(bytes) {
            *active = None;
            return Err(error);
        }
        current.bytes += len;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_is_bounded_and_survives_restart_until_discarded() {
        let root = tempfile::tempdir().unwrap();
        let mut recorder = FlightRecorder::new(root.path().into());
        assert_eq!(recorder.status(), Status::Idle);
        recorder.start().unwrap();
        assert!(recorder.is_recording());
        assert!(recorder.discard().is_err());
        recorder.write_all(b"safe event\n").unwrap();
        recorder
            .write_all(&vec![0; MAX_LOG_BYTES as usize])
            .unwrap();
        assert_eq!(recorder.status(), Status::Ready);
        recorder.write_all(b"too late").unwrap();
        let reopened = FlightRecorder::new(root.path().into());
        assert_eq!(reopened.status(), Status::Ready);
        assert!(reopened.start().is_err());
        assert!(
            fs::read_to_string(root.path().join(NAME))
                .unwrap()
                .ends_with("safe event\n")
        );
        reopened.discard().unwrap();
        assert_eq!(reopened.status(), Status::Idle);
    }

    #[test]
    fn export_does_not_overwrite_existing_files() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("diagnostics.log");
        save_as(&path, b"first").unwrap();
        assert!(save_as(&path, b"second").is_err());
        assert_eq!(fs::read(path).unwrap(), b"first");
    }

    #[test]
    fn recording_cannot_write_after_its_deadline() {
        let root = tempfile::tempdir().unwrap();
        let mut recorder = FlightRecorder::new(root.path().into());
        recorder.start().unwrap();
        recorder.active.lock().unwrap().as_mut().unwrap().deadline = Instant::now();
        recorder.write_all(b"expired event").unwrap();
        assert_eq!(recorder.status(), Status::Ready);
        let recorded = fs::read_to_string(root.path().join(NAME)).unwrap();
        assert!(!recorded.contains("expired event"));
    }
}
