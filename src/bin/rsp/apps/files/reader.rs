use super::*;
pub(super) fn checked(path: &Path) -> io::Result<PathBuf> {
    if fs::symlink_metadata(path)?.is_symlink() {
        return Err(io::Error::other(tr("common.special_path_or_link")));
    }
    let abs = path.canonicalize()?;
    if ["/proc", "/dev", "/sys"]
        .iter()
        .any(|root| abs.starts_with(root))
    {
        return Err(io::Error::other(tr("common.special_path_or_link")));
    }
    Ok(abs)
}
pub(super) fn modified(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;
    let secs = meta.mtime();
    unsafe {
        let mut tm = std::mem::zeroed();
        if libc::gmtime_r(&secs, &mut tm).is_null() {
            return "—".into();
        }
        format!(
            "{:02}/{:02} {:02}:{:02}",
            tm.tm_mday,
            tm.tm_mon + 1,
            tm.tm_hour,
            tm.tm_min
        )
    }
}
pub(super) fn cat(path: &Path) -> io::Result<Vec<String>> {
    use std::{
        os::unix::fs::OpenOptionsExt,
        process::{Command, Stdio},
    };
    const MAX: usize = 256 * 1024;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other(tr("common.special_file")));
    }
    let mut child = Command::new("/usr/bin/cat")
        .stdin(file)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut data = vec![];
    let result = child
        .stdout
        .take()
        .unwrap()
        .take((MAX + 1) as u64)
        .read_to_end(&mut data);
    let status = child.wait()?;
    result?;
    if !status.success() && data.len() <= MAX {
        return Err(io::Error::other(tr("error.file")));
    }
    if data.contains(&0) {
        return Err(io::Error::other(tr("common.binary_file")));
    }
    let mut lines: Vec<_> = String::from_utf8_lossy(&data[..data.len().min(MAX)])
        .lines()
        .map(|l| safe(&l.replace('\t', "    ")))
        .collect();
    if data.len() > MAX {
        lines.push("… 256 KiB".into())
    }
    Ok(lines)
}
