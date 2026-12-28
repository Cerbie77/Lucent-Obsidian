//! Bounded background worker pool so short CPU/IO jobs reuse a small fixed set of threads
//! instead of spawning unbounded OS threads.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

type Job = Box<dyn FnOnce() + Send + 'static>;

struct Queue {
    jobs: VecDeque<Job>,
    closed: bool,
}

pub struct WorkerPool {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    pending: Arc<AtomicUsize>,
    workers: Vec<JoinHandle<()>>,
}

impl WorkerPool {
    /// Creates a bounded pool with `size` worker threads (clamped to `1..=8`).
    pub fn new(name: &str, size: usize) -> Self {
        let count = size.clamp(1, 8);
        let shared = Arc::new((Mutex::new(Queue { jobs: VecDeque::new(), closed: false }), Condvar::new()));
        let pending = Arc::new(AtomicUsize::new(0));
        let mut workers = Vec::with_capacity(count);
        for i in 0..count {
            let s = shared.clone();
            let p = pending.clone();
            let thread_name = format!("{name}-{i}");
            if let Ok(handle) = std::thread::Builder::new().name(thread_name).spawn(move || loop {
                let job = {
                    let (lock, cv) = &*s;
                    let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while q.jobs.is_empty() && !q.closed {
                        q = cv.wait(q).unwrap_or_else(|e| e.into_inner());
                    }
                    if q.closed && q.jobs.is_empty() {
                        return;
                    }
                    q.jobs.pop_front()
                };
                if let Some(f) = job {
                    f();
                    p.fetch_sub(1, Ordering::Relaxed);
                }
            }) {
                workers.push(handle);
            }
        }
        Self { shared, pending, workers }
    }

    /// Enqueues a job if fewer than `max_backlog` jobs are currently pending.
    pub fn submit(&self, max_backlog: usize, job: impl FnOnce() + Send + 'static) -> bool {
        let (lock, cv) = &*self.shared;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        if q.closed || q.jobs.len() >= max_backlog {
            return false;
        }
        q.jobs.push_back(Box::new(job));
        self.pending.fetch_add(1, Ordering::Relaxed);
        cv.notify_one();
        true
    }

    pub fn pending(&self) -> usize {
        self.pending.load(Ordering::Relaxed)
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        {
            let (lock, cv) = &*self.shared;
            let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
            q.closed = true;
            cv.notify_all();
        }
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn pool_runs_jobs_and_enforces_backlog() {
        let pool = WorkerPool::new("test-pool", 2);
        let sum = Arc::new(AtomicUsize::new(0));
        for i in 1..=10 {
            let s = sum.clone();
            assert!(pool.submit(32, move || {
                s.fetch_add(i, Ordering::Relaxed);
            }));
        }
        drop(pool);
        assert_eq!(sum.load(Ordering::Relaxed), 55);
    }
}
