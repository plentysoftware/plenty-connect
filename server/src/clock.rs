//! What time it is: the real clock, or (for the black-box tests only) one that's set or moved on.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

/// Milliseconds since 1970, as JavaScript's `Date.now()`.
#[derive(Clone, Default)]
pub struct Clock {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    /// A fixed time (0: none, the real clock).
    fixed: AtomicI64,
    /// Added to the time.
    offset: AtomicI64,
}

impl Clock {
    /// Whether a test set the clock (the Restock helper is told the time then).
    pub fn is_fake(&self) -> bool {
        self.inner.fixed.load(Ordering::SeqCst) != 0
            || self.inner.offset.load(Ordering::SeqCst) != 0
    }

    /// The time now (ms).
    pub fn now(&self) -> i64 {
        let fixed = self.inner.fixed.load(Ordering::SeqCst);
        let base = if fixed != 0 { fixed } else { real_now() };
        base + self.inner.offset.load(Ordering::SeqCst)
    }

    /// Holds the clock at `ms` (the tests' `/__test/clock`).
    pub fn set(&self, ms: i64) {
        self.inner.fixed.store(ms, Ordering::SeqCst);
        self.inner.offset.store(0, Ordering::SeqCst);
    }

    /// Moves the clock on by `ms`.
    pub fn advance(&self, ms: i64) {
        self.inner.offset.fetch_add(ms, Ordering::SeqCst);
    }

    /// Back to the real clock.
    pub fn reset(&self) {
        self.inner.fixed.store(0, Ordering::SeqCst);
        self.inner.offset.store(0, Ordering::SeqCst);
    }
}

fn real_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
