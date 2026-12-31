use super::*;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
};

pub struct Store(pub(super) PathBuf);
impl Store {
    #[cfg(test)]
    pub fn at(path: PathBuf) -> Self {
        Self(path)
    }
    // Atomic replacement changes the inode. Skip parsing an unchanged inbox.
    pub fn revision(&self) -> io::Result<(u64, i64, i64)> {
        use std::os::unix::fs::MetadataExt;
        match fs::symlink_metadata(&self.0) {
            Ok(m) => Ok((m.ino(), m.mtime(), m.mtime_nsec())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok((0, 0, 0)),
            Err(e) => Err(e),
        }
    }
    pub fn account() -> io::Result<Self> {
        let home = std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .ok_or_else(|| io::Error::other("HOME"))?;
        Ok(Self(
            PathBuf::from(home).join(".rosplus-notifications.json"),
        ))
    }
    pub fn load(&self) -> io::Result<Inbox> {
        let mut opts = OpenOptions::new();
        let f = match opts
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&self.0)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Inbox::default()),
            Err(e) => return Err(e),
        };
        if !f.metadata()?.is_file() {
            return Err(io::Error::other("Invalid inbox"));
        }
        let mut bytes = Vec::new();
        f.take(512 * 1024).read_to_end(&mut bytes)?;
        let mut log: Inbox = serde_json::from_slice(&bytes)?;
        log.items.truncate(100);
        for n in &mut log.items {
            n.source = clean(&n.source);
            n.message = clean(&n.message);
            n.detail = clean(&n.detail);
        }
        Ok(log)
    }
    pub fn change(&self, change: Change) -> io::Result<Inbox> {
        // Use a stable lock inode. A rename swaps the data file on every write.
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.0.with_extension("lock"))?;
        lock.lock()?;
        let mut log = self.load()?;
        if !log.apply(change) {
            return Ok(log);
        }
        let tmp = self.0.with_extension(format!("{}.tmp", std::process::id()));
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| -> io::Result<()> {
            out.write_all(&serde_json::to_vec(&log)?)?;
            fs::rename(&tmp, &self.0)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
        Ok(log)
    }
}
