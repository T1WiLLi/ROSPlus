use super::*;
use crate::core::program::Request;
use crate::plugins::popup::Popup;
use std::{os::unix::process::CommandExt, process::Command};

/// Finish restoring the previous terminal before replacing the process.
/// The original SSH channel, PTY and login identity stay in place.
pub fn run() -> io::Result<()> {
    // Older versions ignore the hint, so a rollback can also reload safely.
    let mut resume = std::env::var_os("ROSPLUS_RESUME_UPDATES").is_some();
    let mut failed = false;
    while desktop(resume, failed)? {
        let _error = Command::new("/usr/local/bin/rsp")
            .env("ROSPLUS_RESUME_UPDATES", "1")
            .exec();
        // exec only returns on failure. Keep the old desktop available for recovery.
        resume = true;
        failed = true;
    }
    Ok(())
}
impl Desk {
    pub(super) fn handle_request(&mut self, request: Request, area: Rect) -> bool {
        match request {
            Request::ReloadDesktop if self.wins.len() == 1 => return true,
            Request::ReloadDesktop => {
                self.modal = Some((0, Popup::warning(tr("upgrade.close_others"))))
            }
            Request::Console(id) => self.launch(0, || crate::plugins::console(&id), area),
            Request::Edit(path) => self.launch(0, || crate::plugins::editor(&path), area),
            Request::Copy(text) => {
                self.clip = text;
                self.notice = tr("common.copied_alt_v").into();
            }
        }
        false
    }
    pub(super) fn present_popup(&mut self, index: usize) -> bool {
        let exclusive = self.wins[index].view.exclusive();
        let Some(popup) = self.wins[index].view.take_popup() else {
            return false;
        };
        self.modal = if exclusive && self.wins.len() > 1 {
            self.wins[index].view.answer(false);
            Some((0, Popup::warning(tr("upgrade.close_others"))))
        } else {
            Some((self.wins[index].id, popup))
        };
        self.drag = None;
        self.preview = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::program::Program;
    struct Install;
    impl Program for Install {
        fn label(&self) -> &'static str {
            "Test"
        }
    }
    impl UiApplication for Install {
        fn exclusive(&self) -> bool {
            true
        }
        fn take_popup(&mut self) -> Option<Popup> {
            Some(Popup::confirm("Test"))
        }
        fn dimensions(&self) -> (u16, u16) {
            (32, 10)
        }
        fn draw(&mut self, _: &mut Frame, _: Rect, _: &Status) {}
    }
    #[test]
    fn minimized_windows_also_prevent_reload() {
        let a = Rect::new(0, 0, 80, 24);
        let mut d = Desk::default();
        d.open(5, a);
        d.wins[0].mini = true;
        d.launch(10, || Ok(Box::new(Install)), a);
        assert!(d.present_popup(1));
        assert_eq!(d.modal.take().unwrap().0, 0);
        assert_eq!(d.wins.len(), 2);
        assert!(!d.handle_request(Request::ReloadDesktop, a));
        d.wins.remove(0);
        assert!(d.handle_request(Request::ReloadDesktop, a));
        assert!(d.present_popup(0));
        assert_eq!(d.modal.take().unwrap().0, d.wins[0].id);
    }
}
