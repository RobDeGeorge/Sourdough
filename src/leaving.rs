//! The very end. The window is gone and everything is saved, but the graphics driver may still
//! be making programs for a world that was only just loading, 1 to 5 s each. If the program ended
//! then, the driver would be taken apart under its own hands and crash (27 December 2026), and
//! what it had made so far would be lost for the next start. So wait for it, where nobody sees.

use std::io::Write;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::tasks::{AsyncComputeTaskPool, TaskPool};

/// Longer than the dearest program took on kora, with all threads busy.
const PATIENCE: Duration = Duration::from_secs(10);

/// To be called when `App::run` has come back. Never comes back itself.
///
/// The ordinary way out would let the driver take itself apart while Bevy's render thread may
/// still be putting its own world away in it (25 December, with nothing being made at all).
/// Nobody can wait for that thread. So once nothing is being made any more, the process ends at
/// once, and the system takes back what it had.
pub fn wait_for_the_driver(exit: AppExit) -> AppExit {
    let began = Instant::now();
    crate::hands::all_now();
    if let Some(pool) = AsyncComputeTaskPool::try_get() {
        if !all_done(pool, PATIENCE) {
            eprintln!("the driver did not finish in {} s: ending without it", PATIENCE.as_secs());
        } else if began.elapsed() > Duration::from_millis(200) {
            eprintln!("waited {:.1} s for the driver before ending", began.elapsed().as_secs_f32());
        }
    }
    let code = match exit {
        AppExit::Success => 0,
        AppExit::Error(code) => code.get().into(),
    };
    _ = std::io::stdout().flush();
    unsafe extern "C" {
        fn _exit(code: i32) -> !;
    }
    // SAFETY: ends the process at once and touches nothing in it, the driver included. All that
    // had to be written has been written before.
    unsafe { _exit(code) }
}

/// Whether every thread of the pool has laid down its work, waiting at most so long. Work still
/// queued went with the world; what a thread is in the middle of cannot be called back. So each
/// thread is given a meeting to come to, and when all are there, none is doing anything else.
/// When the time is up the meeting is over: a thread that leaves it then finds the invitation of
/// one that is still busy, and must not count for that one too.
fn all_done(pool: &TaskPool, most: Duration) -> bool {
    let (all, until) = (pool.thread_num(), Instant::now() + most);
    let meeting = Arc::new((Mutex::new(0), Condvar::new()));
    let wait = move |meeting: &(Mutex<usize>, Condvar)| {
        let here = meeting.0.lock().unwrap();
        let left = until.saturating_duration_since(Instant::now());
        *meeting.1.wait_timeout_while(here, left, |here| *here < all).unwrap().0 >= all
    };
    for _ in 0..all {
        let meeting = meeting.clone();
        pool.spawn(async move {
            if Instant::now() < until {
                *meeting.0.lock().unwrap() += 1;
                meeting.1.notify_all();
                wait(&meeting);
            }
        })
        .detach();
    }
    wait(&meeting)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::tasks::TaskPoolBuilder;

    fn busy_for(millis: u64) -> TaskPool {
        let pool = TaskPoolBuilder::new().num_threads(3).build();
        let (begun, has_begun) = std::sync::mpsc::channel();
        pool.spawn(async move {
            begun.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(millis));
        })
        .detach();
        has_begun.recv().unwrap();
        pool
    }

    #[test]
    fn waits_for_what_is_being_made_and_no_longer() {
        // Where tests run, everything is stopped now and then for a second or more because the machine is hot or its owner
        // plays. That may spoil a try, but not five.
        let mut said = Vec::new();
        for _ in 0..5 {
            let (pool, began) = (busy_for(300), Instant::now());
            let first = all_done(&pool, Duration::from_secs(5));
            let took = began.elapsed().as_millis();
            let again = Instant::now();
            let second = all_done(&pool, Duration::from_secs(5));
            let at_once = again.elapsed().as_millis();
            if first && (250..2000).contains(&took) && second && at_once < 100 {
                return;
            }
            said.push((first, took, second, at_once));
        }
        panic!("done, ms, done, ms: {said:?}");
    }

    /// Many times over: which thread wakes first when the time is up is a matter of luck.
    #[test]
    fn gives_up_in_the_end() {
        // A few rounds may be long: see above, the whole machine stops now and then.
        let mut long = Vec::new();
        for round in 0..200 {
            let pool = TaskPoolBuilder::new().num_threads(3).build();
            let (begun, has_begun) = std::sync::mpsc::channel();
            let (stop, stopped) = std::sync::mpsc::channel::<()>();
            pool.spawn(async move {
                begun.send(()).unwrap();
                _ = stopped.recv();
            })
            .detach();
            has_begun.recv().unwrap();
            let began = Instant::now();
            let done = all_done(&pool, Duration::from_millis(5));
            let took = began.elapsed();
            drop(stop); // before anything can fail, or the pool would wait for its thread for ever
            assert!(!done, "round {round}: one thread was busy all the time");
            if took >= Duration::from_secs(1) {
                long.push((round, took));
            }
        }
        assert!(long.len() <= 5, "too long, round and time: {long:?}");
    }
}
