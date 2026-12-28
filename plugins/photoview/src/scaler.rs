//! The smooth copy of a picture shown smaller than it is: made by WIC on a worker, only the newest one asked for.
use crate::{APP, SCALE_GEN, TIMER_HQ, WM_SCALED, cache, decode};
use std::sync::{Arc, Mutex, atomic::Ordering::Relaxed};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

struct ScaleJob {
    hwnd: isize,
    scale_gen: u32,
    img: Arc<decode::Img>,
    key: cache::ScaleKey,
}

/// Single-flight coalescing queue: at most one WIC scaler worker runs at a time, and any burst of
/// new requests replaces `pending` so superseded full-res bitmaps are dropped immediately.
pub(crate) struct ScaleQueue<T> {
    active: bool,
    pending: Option<T>,
}

impl<T> ScaleQueue<T> {
    pub(crate) const fn new() -> Self {
        Self { active: false, pending: None }
    }

    /// Queues `job`, returning `(spawn_worker, replaced_job)` so callers drop superseded jobs outside the lock.
    pub(crate) fn enqueue(&mut self, job: T) -> (bool, Option<T>) {
        let replaced = self.pending.replace(job);
        let spawn = !self.active;
        self.active = true;
        (spawn, replaced)
    }

    /// Takes the newest pending job for the active worker, or marks the worker idle when drained.
    pub(crate) fn take_next(&mut self) -> Option<T> {
        let next = self.pending.take();
        if next.is_none() {
            self.active = false;
        }
        next
    }

    /// Drops any queued job that has not started yet.
    pub(crate) fn clear_pending(&mut self) -> Option<T> {
        self.pending.take()
    }
}

static SCALE_QUEUE: Mutex<ScaleQueue<ScaleJob>> = Mutex::new(ScaleQueue::new());

fn scale_worker() {
    let _com = decode::com_guard();
    loop {
        let Some(job) = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).take_next() else {
            return;
        };
        if job.scale_gen != SCALE_GEN.load(Relaxed) {
            continue;
        }
        let Some(px) = decode::scaled_rect(&job.img, job.key.src_x, job.key.src_y, job.key.src_w, job.key.src_h, job.key.dst_w, job.key.dst_h) else {
            continue;
        };
        drop(job.img);
        if job.scale_gen != SCALE_GEN.load(Relaxed) {
            continue;
        }
        let ptr = Box::into_raw(Box::new((job.scale_gen, job.key, px)));
        if unsafe { PostMessageW(job.hwnd as HWND, WM_SCALED, 0, ptr as isize) } == 0 {
            drop(unsafe { Box::from_raw(ptr) });
        }
    }
}

pub(crate) fn cancel_hq(hwnd: HWND) {
    SCALE_GEN.fetch_add(1, Relaxed);
    let dropped = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).clear_pending();
    drop(dropped);
    APP.with_borrow_mut(|a| a.pending_scale = None);
    unsafe { KillTimer(hwnd, TIMER_HQ) };
}

pub(crate) fn spawn_hq_scale(hwnd: HWND, img: Arc<decode::Img>, key: cache::ScaleKey) {
    let scale_gen = SCALE_GEN.fetch_add(1, Relaxed) + 1;
    let job = ScaleJob { hwnd: hwnd as isize, scale_gen, img, key };
    let (spawn, dropped) = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).enqueue(job);
    drop(dropped);
    if spawn && std::thread::Builder::new().spawn(scale_worker).is_err() {
        let dropped = {
            let mut q = SCALE_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
            q.active = false;
            q.pending.take()
        };
        drop(dropped);
    }
}

#[cfg(test)]
mod tests {
    use super::ScaleQueue;
    use std::sync::{Arc, Mutex, mpsc};

    #[test]
    fn scale_queue_coalesces_bursts_and_drops_superseded_arcs_immediately() {
        let mut q = ScaleQueue::new();
        let a1 = Arc::new(1u32);
        let a2 = Arc::new(2u32);
        let a3 = Arc::new(3u32);
        let a4 = Arc::new(4u32);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a1));
        assert!(spawn && dropped.is_none() && q.active);

        let running = q.take_next().expect("first job");
        assert_eq!(*running, 1);
        assert!(q.active);

        // Rapid burst while job 1 is in flight: only the newest pending job survives.
        let (spawn, dropped) = q.enqueue(Arc::clone(&a2));
        assert!(!spawn && dropped.is_none() && Arc::strong_count(&a2) == 2);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a3));
        assert!(!spawn);
        drop(dropped);
        assert_eq!(Arc::strong_count(&a2), 1, "superseded job 2 must be dropped immediately");
        assert_eq!(Arc::strong_count(&a3), 2);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a4));
        assert!(!spawn);
        drop(dropped);
        assert_eq!(Arc::strong_count(&a3), 1, "superseded job 3 must be dropped immediately");
        assert_eq!(Arc::strong_count(&a4), 2);

        // Worker finishes job 1, drains job 4, then resets active = false.
        drop(running);
        assert_eq!(Arc::strong_count(&a1), 1);

        let next = q.take_next().expect("latest queued job");
        assert_eq!(*next, 4);
        assert!(q.active);
        drop(next);
        assert_eq!(Arc::strong_count(&a4), 1);

        assert!(q.take_next().is_none());
        assert!(!q.active);

        // Next submission spawns a fresh worker.
        let a5 = Arc::new(5u32);
        let (spawn, dropped) = q.enqueue(Arc::clone(&a5));
        assert!(spawn && dropped.is_none() && q.active);
    }

    #[test]
    fn scale_queue_coalesces_before_worker_starts() {
        let mut q = ScaleQueue::new();
        let a1 = Arc::new(1u32);
        let a2 = Arc::new(2u32);

        let (spawn, dropped) = q.enqueue(Arc::clone(&a1));
        assert!(spawn && dropped.is_none());
        let (spawn, dropped) = q.enqueue(Arc::clone(&a2));
        assert!(!spawn);
        drop(dropped);
        assert_eq!(Arc::strong_count(&a1), 1, "replaced before worker even took it");

        let job = q.take_next().expect("newest job");
        assert_eq!(*job, 2);
        drop(job);
        assert!(q.take_next().is_none());
        assert!(!q.active);
    }

    #[test]
    fn scale_queue_cancel_drops_pending_and_resets_when_worker_finishes() {
        let mut q = ScaleQueue::new();
        let a1 = Arc::new(1u32);
        let a2 = Arc::new(2u32);

        assert!(q.enqueue(Arc::clone(&a1)).0);
        let running = q.take_next().expect("active job");
        assert!(!q.enqueue(Arc::clone(&a2)).0);
        assert_eq!(Arc::strong_count(&a2), 2);

        let cleared = q.clear_pending();
        assert!(cleared.is_some());
        drop(cleared);
        assert_eq!(Arc::strong_count(&a2), 1, "cancel must drop queued Arc immediately");
        assert!(q.active, "in-flight worker is still active until it drains");

        drop(running);
        assert!(q.take_next().is_none());
        assert!(!q.active);
    }

    #[test]
    fn scale_queue_runs_single_worker_across_concurrent_burst() {
        let q = Arc::new(Mutex::new(ScaleQueue::<Arc<u32>>::new()));
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let release_rx = Arc::new(Mutex::new(release_rx));

        let mut handles = Vec::new();
        let mut submit = |val: Arc<u32>| {
            let (spawn, dropped) = q.lock().unwrap().enqueue(val);
            drop(dropped);
            if spawn {
                let q = Arc::clone(&q);
                let started_tx = started_tx.clone();
                let release_rx = Arc::clone(&release_rx);
                let done_tx = done_tx.clone();
                handles.push(std::thread::spawn(move || {
                    loop {
                        let Some(job) = q.lock().unwrap().take_next() else {
                            return;
                        };
                        let id = *job;
                        if id == 0 {
                            let _ = started_tx.send(());
                            let _ = release_rx.lock().unwrap().recv();
                        }
                        drop(job);
                        let _ = done_tx.send(id);
                    }
                }));
            }
        };

        let first = Arc::new(0u32);
        submit(Arc::clone(&first));
        started_rx.recv().unwrap();

        let burst: Vec<_> = (1..=16u32).map(Arc::new).collect();
        for item in &burst {
            submit(Arc::clone(item));
        }
        assert_eq!(handles.len(), 1, "burst must never spawn a second worker");
        for item in &burst[..burst.len() - 1] {
            assert_eq!(Arc::strong_count(item), 1, "superseded job {} must already be dropped", *item);
        }
        assert_eq!(Arc::strong_count(burst.last().unwrap()), 2);

        release_tx.send(()).unwrap();
        assert_eq!(done_rx.recv().unwrap(), 0);
        assert_eq!(done_rx.recv().unwrap(), 16);
        assert!(done_rx.try_recv().is_err());

        for h in handles {
            h.join().unwrap();
        }
        assert!(!q.lock().unwrap().active);
        assert_eq!(Arc::strong_count(&first), 1);
        assert_eq!(Arc::strong_count(burst.last().unwrap()), 1);
    }
}

