//! How many threads get the graphics card's programs ready. The engine gives four, which is right while one plays, for
//! more would take the pictures their time. But the first start after an update has some two hundred programs to make, and
//! behind the loader nothing else needs the computer: there it is nearly all, and the game goes back to four once the
//! door is open. A pool of the engine cannot change its size, so those too many are given a chair and sleep on it.

use std::sync::{Condvar, Mutex};

use bevy::app::TaskPoolPlugin;
use bevy::tasks::AsyncComputeTaskPool;

/// Left to the rest of the computer, so that it can be used while the game starts.
const FREE: usize = 3;

/// Which rest it is, and whether it is still on. A chair is left once its own rest is over.
static REST: Mutex<(usize, bool)> = Mutex::new((0, false));
static UP: Condvar = Condvar::new();

/// What the engine gives input and output, and the same again the work beside the game: a quarter each, four at most.
fn few(cores: usize) -> usize {
    ((cores as f32 * 0.25).round() as usize).clamp(1, 4)
}

/// How many there are behind the loader.
fn many(cores: usize) -> usize {
    cores.saturating_sub(FREE).max(few(cores))
}

/// The engine's own pools, but with many for the work beside the game. The other two are as large as ever.
pub fn pools() -> TaskPoolPlugin {
    let cores = bevy::tasks::available_parallelism();
    let mut pools = TaskPoolPlugin::default();
    let of = &mut pools.task_pool_options;
    (of.async_compute.min_threads, of.async_compute.max_threads) = (many(cores), many(cores));
    of.compute.min_threads = cores.saturating_sub(2 * few(cores)).max(1);
    pools
}

/// The loader has gone: all but a few sit down, each when it has done what it is at.
pub fn few_now() {
    let Some(pool) = AsyncComputeTaskPool::try_get() else { return };
    let mine = {
        let mut rest = REST.lock().unwrap();
        if rest.1 {
            return;
        }
        *rest = (rest.0 + 1, true);
        rest.0
    };
    for _ in few(bevy::tasks::available_parallelism())..pool.thread_num() {
        pool.spawn(async move { drop(UP.wait_while(REST.lock().unwrap(), |rest| *rest == (mine, true)).unwrap()) }).detach();
    }
}

/// The loader is there again, or the game ends: all get up.
pub fn all_now() {
    REST.lock().unwrap().1 = false;
    UP.notify_all();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::tasks::TaskPoolBuilder;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::time::Duration;

    #[test]
    fn many_behind_the_loader_and_never_fewer_than_the_engine_gives() {
        assert_eq!((few(16), many(16)), (4, 13));
        assert_eq!((few(4), many(4)), (1, 1));
        assert!((1..64).all(|cores| many(cores) >= few(cores)));
    }

    /// The most that ever work at the same time.
    fn at_once(pool: &AsyncComputeTaskPool) -> usize {
        static NOW: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        MOST.store(0, SeqCst);
        let work: Vec<_> = (0..40)
            .map(|_| {
                pool.spawn(async {
                    MOST.fetch_max(NOW.fetch_add(1, SeqCst) + 1, SeqCst);
                    std::thread::sleep(Duration::from_millis(10));
                    NOW.fetch_sub(1, SeqCst);
                })
            })
            .collect();
        work.into_iter().for_each(bevy::tasks::block_on);
        MOST.load(SeqCst)
    }

    #[test]
    fn all_but_a_few_rest_and_get_up_again() {
        let few = few(bevy::tasks::available_parallelism());
        let pool = AsyncComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(few + 5).build());
        if pool.thread_num() <= few {
            return; // another test made the pool first
        }
        for _ in 0..3 {
            assert!(at_once(pool) > few);
            few_now();
            few_now();
            std::thread::sleep(Duration::from_millis(50));
            assert!(at_once(pool) <= few);
            all_now();
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
