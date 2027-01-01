use super::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(super) enum Loaded {
    Directory(PathBuf, i8, Vec<Entry>, bool),
    Preview(String, Report),
    Editor(PathBuf),
}
pub(super) struct Job {
    rx: Receiver<io::Result<Loaded>>,
    pub select: Option<PathBuf>,
}

fn directory(path: PathBuf, direction: i8, pins: Vec<PathBuf>) -> io::Result<Loaded> {
    let mut files = vec![];
    let mut truncated = false;
    let folder = if path.as_os_str().is_empty() {
        for p in pins {
            let meta = checked(&p).and_then(fs::symlink_metadata).ok();
            files.push(Entry::new(p, meta));
        }
        path
    } else {
        let folder = checked(&path)?;
        for e in fs::read_dir(&folder)?.flatten().take(4097) {
            if files.len() == 4096 {
                truncated = true;
                break;
            }
            if let Ok(meta) = e.metadata() {
                files.push(Entry::new(e.path(), Some(meta)));
            }
        }
        folder
    };
    Ok(Loaded::Directory(folder, direction, files, truncated))
}
impl Files {
    fn start_job(&mut self, load: impl FnOnce() -> io::Result<Loaded> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        if crate::core::workers::submit(move || {
            let _ = tx.send(load());
        }) {
            self.job = Some(Job { rx, select: None });
            self.progress = Default::default();
        } else {
            self.popup = Some(Popup::error(tr("jobs.busy")));
        }
    }
    pub(super) fn visit(&mut self, path: PathBuf, direction: i8) {
        self.mode = Mode::Browse;
        let pins = if path.as_os_str().is_empty() {
            self.pins.clone()
        } else {
            vec![]
        };
        self.start_job(move || directory(path, direction, pins));
    }
    pub(super) fn open(&mut self, edit: bool) {
        self.mode = Mode::Browse;
        let Some(e) = self.selected() else { return };
        let path = e.path.clone();
        if e.dir {
            return self.visit(path, 0);
        }
        if !e.regular {
            self.popup = Some(Popup::warning(tr("common.special_path_or_link")));
            return;
        }
        let name = e.name.clone();
        self.start_job(move || {
            let p = checked(&path)?;
            if !p.is_file() {
                return Err(io::Error::other(tr("common.special_file")));
            }
            if edit {
                if fs::metadata(&p)?.len() > 8 * 1024 * 1024 {
                    return Err(io::Error::other(tr("files.large")));
                }
                if read_regular(&p, 65536)?.contains(&0) {
                    return Err(io::Error::other(tr("common.binary_file")));
                }
                Ok(Loaded::Editor(p))
            } else {
                Ok(Loaded::Preview(
                    format!("cat · {name}"),
                    Report::new(cat(&p)?),
                ))
            }
        })
    }
    pub(super) fn receive(&mut self) -> Update {
        let Some(job) = &self.job else {
            return Update::Idle;
        };
        let result = match job.rx.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => {
                return if self.progress.tick() {
                    Update::Redraw
                } else {
                    Update::Idle
                }
            }
            Err(_) => Err(io::Error::other(tr("common.operation_interrupted"))),
        };
        let select = self.job.take().and_then(|v| v.select);
        match result {
            Ok(Loaded::Directory(path, direction, files, truncated)) => {
                self.arrive(path, direction);
                self.files = files;
                self.sort();
                if let Some(p) = select {
                    self.select_path(&p)
                }
                if truncated {
                    self.popup = Some(Popup::warning(tr("common.4096_entry_limit")));
                }
            }
            Ok(Loaded::Preview(name, report)) => self.report = Some((name, report)),
            Ok(Loaded::Editor(p)) => {
                self.edited = Some(p.clone());
                self.request = Some(Request::Edit(p));
            }
            Err(e) => self.fail(e),
        }
        Update::Redraw
    }
}
