//! Work-stealing parallel runner bounded by [`thread::available_parallelism`].

use std::{
    num::NonZeroUsize,
    panic,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

/// Runs `work` over every item of `items` using up to
/// [`thread::available_parallelism`] worker threads.
pub(super) fn for_each_parallel<T: Sync, F: Fn(&T) + Sync>(items: &[T], work: F) {
    if items.is_empty() {
        return;
    }
    let workers = thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(items.len());
    if workers <= 1 {
        for item in items {
            work(item);
        }
        return;
    }
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                        work(item);
                    }
                })
            })
            .collect();
        for handle in handles {
            if let Err(payload) = handle.join() {
                panic::resume_unwind(payload);
            }
        }
    });
}
