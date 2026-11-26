use std::fs::{File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

/// Cross-process advisory lock using Linux/Unix `flock(2)`.
/// Guaranteed by the OS kernel to release automatically upon process termination or crash.
#[derive(Debug)]
pub struct ProcessSyncLock {
    file: File,
    path: PathBuf,
}

impl ProcessSyncLock {
    /// Attempts to acquire an exclusive, non-blocking lock on the specified lockfile.
    /// Returns `Ok(Some(lock))` if acquired, `Ok(None)` if locked by another OS process,
    /// or `Err(err)` on I/O error.
    pub fn try_acquire<P: AsRef<Path>>(lock_path: P) -> Result<Option<Self>, std::io::Error> {
        let path = lock_path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;

        let fd = file.as_raw_fd();
        // Non-blocking exclusive lock
        let ret = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
        if ret != 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::EWOULDBLOCK)
                || err.raw_os_error() == Some(libc::EAGAIN)
            {
                return Ok(None);
            }
            return Err(err);
        }

        Ok(Some(Self { file, path }))
    }

    /// Checks whether the lockfile is currently held by any process.
    pub fn is_locked<P: AsRef<Path>>(lock_path: P) -> Result<bool, std::io::Error> {
        match Self::try_acquire(lock_path) {
            Ok(Some(_lock)) => Ok(false), // Was able to acquire; not held
            Ok(None) => Ok(true),         // Contended; held by another process
            Err(e) => Err(e),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ProcessSyncLock {
    fn drop(&mut self) {
        let fd = self.file.as_raw_fd();
        unsafe {
            libc::flock(fd, libc::LOCK_UN);
        }
    }
}
