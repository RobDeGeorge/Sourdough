//! Grass and ground are made on many threads, and the system library's `malloc` keeps a heap for
//! each, with all that was used there once and is free again: 7.4 GB after ten places on the
//! island, where the game itself held under 5 (28 December 2026). With two heaps they use each
//! other's: 5.4 GB instead of 6.9 on kora, and no slower.

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    fn mallopt(what: i32, value: i32) -> i32;
}

/// To be called first of all in `main`, before there are other threads.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn few_heaps() {
    /// `M_ARENA_MAX` of malloc.h.
    const HEAPS: i32 = -8;
    // SAFETY: the system library's own, and nobody else is running yet.
    unsafe { mallopt(HEAPS, 2) };
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn few_heaps() {}
