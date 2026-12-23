//! Optional browser User Timing (`performance.mark` / `performance.measure`)
//! instrumentation for profiling builds (`--features perf-marks`).
//!
//! With the feature disabled (the default release build), every helper compiles
//! away to a no-op so production WASM and JS stay at zero overhead.

/// Records a named timing span around `f` when `perf-marks` is enabled.
#[cfg(feature = "perf-marks")]
pub fn measure_scope<T>(name: &str, f: impl FnOnce() -> T) -> T {
    let perf = web_sys::window().and_then(|w| w.performance());
    let start = format!("{name}:start");
    let end = format!("{name}:end");
    if let Some(ref p) = perf {
        let _ = p.mark(&start);
    }
    let out = f();
    if let Some(ref p) = perf {
        let _ = p.mark(&end);
        let _ = p.measure_with_start_mark_and_end_mark(name, &start, &end);
    }
    out
}

/// Zero-cost pass-through when `perf-marks` is disabled.
#[cfg(not(feature = "perf-marks"))]
#[inline]
pub fn measure_scope<T>(_name: &str, f: impl FnOnce() -> T) -> T {
    f()
}
