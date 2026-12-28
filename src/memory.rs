//! Memory that was used and is free again goes back to the system. Grass and ground are made on
//! many threads, and the system library keeps what they gave back for the next time, a heap for
//! each thread: 7.4 GB after ten places on the island, where the game itself held under 5
//! (28 December 2026).

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    fn mallopt(what: i32, value: i32) -> i32;
    fn malloc_trim(keep: usize) -> i32;
}

/// To be called first of all in `main`, before there are other threads.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn give_back() {
    /// `M_ARENA_MAX` of malloc.h.
    const HEAPS: i32 = -8;
    /// So much may stay for what comes next.
    const KEEP: usize = 64 << 20;
    // SAFETY: both are the system library's own, made to be called at any time from any thread.
    unsafe { mallopt(HEAPS, 4) };
    let every = std::time::Duration::from_secs(3);
    _ = std::thread::Builder::new().name("give back".into()).spawn(move || {
        loop {
            std::thread::sleep(every);
            unsafe { malloc_trim(KEEP) };
        }
    });
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn give_back() {}
