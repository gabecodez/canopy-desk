//! The OS releases the per-user lock even if Canopy crashes. A second
//! launch sends only a request to show the panel, never a command.
use anyhow::{Context, Result};
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
    time::Instant,
};

pub struct Instance {
    _lock: File,
    request: PathBuf,
    next: Instant,
}

impl Instance {
    pub fn acquire() -> Result<Option<Self>> {
        let home = dirs::home_dir().context("Unable to locate your home directory")?;
        Self::acquire_in(&home.join(".canopy-desk"))
    }
    fn acquire_in(dir: &Path) -> Result<Option<Self>> {
        fs::create_dir_all(dir)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("desktop.lock"))?;
        let request = dir.join("show-panel");
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                _lock: lock,
                request,
                next: Instant::now(),
            })),
            Err(TryLockError::WouldBlock) => {
                match File::create_new(request) {
                    Ok(_) => (),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                    Err(e) => return Err(e.into()),
                }
                Ok(None)
            }
            Err(TryLockError::Error(e)) => Err(e.into()),
        }
    }

    pub fn requested(&mut self) -> bool {
        if Instant::now() < self.next {
            return false;
        }
        self.next = crate::later(250);
        self.request.exists() && fs::remove_file(&self.request).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launches_share_one_lock_and_coalesce_show_requests() {
        let dir = tempfile::tempdir().unwrap();
        let start = || Instance::acquire_in(dir.path()).unwrap();
        let mut first = start().unwrap();
        assert!(start().is_none());
        assert!(start().is_none());
        assert!(first.requested());
        assert!(!first.request.exists());
        drop(first);
        assert!(start().is_some());
    }
}
