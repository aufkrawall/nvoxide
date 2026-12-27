//! Prints when the steps of the start are reached, with `NVOXIDE_TRACE_STARTUP` set.

use std::{
    collections::HashSet,
    sync::{LazyLock, Mutex},
    time::Instant,
};

struct Trace {
    start: Instant,
    seen: Mutex<HashSet<&'static str>>,
}

static TRACE: LazyLock<Option<Trace>> = LazyLock::new(|| {
    std::env::var_os("NVOXIDE_TRACE_STARTUP").map(|_| Trace {
        start: Instant::now(),
        seen: Mutex::default(),
    })
});

/// Reports a step the first time it is reached. The first call starts the clock.
pub fn mark(step: &'static str) {
    if let Some(trace) = &*TRACE
        && trace.seen.lock().is_ok_and(|mut seen| seen.insert(step))
    {
        eprintln!(
            "startup: {:7.1} ms  {step}",
            trace.start.elapsed().as_secs_f64() * 1e3
        );
    }
}
