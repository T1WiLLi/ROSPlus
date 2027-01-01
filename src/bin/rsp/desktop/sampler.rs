//! Keep /proc scans off the input thread even when Docker is saturating the SD card.
use super::*;
use std::sync::mpsc;
pub(super) struct Sampler {
    trigger: mpsc::SyncSender<()>,
    result: mpsc::Receiver<Status>,
    pub pending: bool,
}
impl Sampler {
    pub fn new() -> Self {
        let (trigger, requests) = mpsc::sync_channel(1);
        let (tx, result) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut meter = Meter::default();
            while requests.recv().is_ok() {
                if tx.send(meter.sample()).is_err() {
                    break;
                }
            }
        });
        Self {
            trigger,
            result,
            pending: false,
        }
    }
    pub fn request(&mut self) {
        if !self.pending {
            self.pending = self.trigger.try_send(()).is_ok();
        }
    }
    pub fn poll(&mut self) -> Option<Status> {
        match self.result.try_recv() {
            Ok(s) => {
                self.pending = false;
                Some(s)
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = false;
                None
            }
            _ => None,
        }
    }
}
