//! A bounded queue for external commands. Never wait for a worker on the UI thread.
use std::sync::{mpsc, Arc, Mutex, OnceLock};
type Job = Box<dyn FnOnce() + Send + 'static>;
fn pool(count: usize) -> mpsc::SyncSender<Job> {
    let (tx, rx) = mpsc::sync_channel::<Job>(16);
    let queue = Arc::new(Mutex::new(rx));
    for i in 0..count {
        let queue = queue.clone();
        let _ = std::thread::Builder::new()
            .name(format!("rsp-job-{i}"))
            .spawn(move || loop {
                let next = queue.lock().unwrap().recv();
                let Ok(run) = next else { break };
                run();
            });
    }
    tx
}
pub fn submit(job: impl FnOnce() + Send + 'static) -> bool {
    static POOL: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
    let prefs = super::preferences::preferences();
    POOL.get_or_init(|| {
        let cpus = std::thread::available_parallelism().map_or(2, usize::from);
        pool(cpus.saturating_sub(1).clamp(2, 3))
    })
    .try_send(Box::new(move || {
        super::preferences::use_snapshot(prefs);
        job()
    }))
    .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn a_stalled_job_does_not_hold_the_queue_lock() {
        let tx = pool(2);
        let (release, wait) = mpsc::channel();
        let (done, rx) = mpsc::channel();
        tx.send(Box::new(move || {
            let _ = wait.recv();
        }))
        .unwrap();
        tx.send(Box::new(move || done.send(()).unwrap())).unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        release.send(()).unwrap();
    }
}
