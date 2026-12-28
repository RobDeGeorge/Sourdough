//! Memory that was used and is free again goes back to the system, a little at a time. Grass and
//! ground are made on many threads, and the system library's own `malloc` keeps for each of them
//! what it gave back: 7.4 GB after ten places on the island, where the game itself held under 5
//! (28 December 2026). Told to give it back (`malloc_trim`) it stopped everybody for 11 to 390 ms each time.
//! Only what the game asks for goes this way; the graphics driver keeps to the system's.

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[global_allocator]
static MEMORY: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// Read by jemalloc before `main`: a thread of its own gives back what nobody has wanted for three seconds.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[unsafe(export_name = "_rjem_malloc_conf")]
static HOW: &[u8; 70] = b"background_thread:true,narenas:4,dirty_decay_ms:3000,muzzy_decay_ms:0\0";

/// Whether what is free goes back by itself, as `HOW` asks.
#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    #[test]
    fn it_heeds_our_settings() {
        // SAFETY: the name ends in a zero byte, and the value is a bool to jemalloc too.
        let on: bool = unsafe { tikv_jemalloc_ctl::raw::read(b"opt.background_thread\0") }.unwrap();
        assert!(on);
    }
}
