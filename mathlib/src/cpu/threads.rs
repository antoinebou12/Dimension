//! Shares work between the cores of the computer.
//!
//! [`map`] gives every item to a function and keeps the order, [`for_each`] does the same without
//! results, [`sum`] adds up a long row, and [`join`] runs two functions at the same time.
//!
//! To wake a thread takes longer than a small job. So a call starts alone and asks for help only
//! if it is not done after 20 microseconds. The helpers start with the first call that needs them,
//! and sleep in between.

use std::any::Any;
use std::mem;
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long a call works before it asks for help.
const ALONE: Duration = Duration::from_micros(20);

/// How many numbers [`sum`] adds up in one go.
const BLOCK: usize = 4096;

/// Gives every item to `each` and returns the results in the order of the items.
///
/// # Panics
///
/// If `each` panics. The other threads stop after their current piece, and the call panics too.
///
/// # Examples
///
/// ```
/// use mathlib::cpu::threads;
///
/// assert_eq!(threads::map(0..4, |i| i * i), [0, 1, 4, 9]);
/// ```
pub fn map<I, R>(items: I, each: impl Fn(I::Item) -> R + Sync) -> Vec<R>
where
    I: IntoIterator<IntoIter: ExactSizeIterator + Send, Item: Send>,
    R: Send,
{
    let mut items = items.into_iter();
    if items.len() <= 1 {
        return items.map(each).collect();
    }
    let mut results = Vec::with_capacity(items.len());
    let start = Instant::now();
    let mut piece = 1;
    loop {
        results.extend(items.by_ref().take(piece).map(&each));
        if items.len() == 0 {
            return results;
        }
        if start.elapsed() >= ALONE {
            break;
        }
        piece *= 2;
    }

    // One piece takes about as long as the time alone, but every core should get one.
    let piece = items.len().div_ceil(cores()).min(results.len());
    let pieces = items.len().div_ceil(piece);
    let items = Mutex::new((0, items));
    let parts = Mutex::new(Vec::with_capacity(pieces));
    share(pieces - 1, &|| {
        let (at, mine) = {
            let (next, items) = &mut *lock(&items);
            *next += 1;
            (*next, items.take(piece).collect::<Vec<_>>())
        };
        if mine.is_empty() {
            return false;
        }
        let part: Vec<R> = mine.into_iter().map(&each).collect();
        lock(&parts).push((at, part));
        true
    });
    let mut parts = parts.into_inner().unwrap_or_else(PoisonError::into_inner);
    parts.sort_unstable_by_key(|(at, _)| *at);
    results.extend(parts.into_iter().flat_map(|(_, part)| part));
    results
}

/// Gives every item to `each`, in any order. With `chunks_mut`, the items are parts of one slice.
///
/// # Panics
///
/// If `each` panics, see [`map`].
///
/// # Examples
///
/// ```
/// use mathlib::cpu::threads;
///
/// let mut row = [1, 2, 3, 4, 5];
/// threads::for_each(row.chunks_mut(2), |part| part.reverse());
/// assert_eq!(row, [2, 1, 4, 3, 5]);
/// ```
pub fn for_each<I>(items: I, each: impl Fn(I::Item) + Sync)
where
    I: IntoIterator<IntoIter: ExactSizeIterator + Send, Item: Send>,
{
    map(items, each);
}

/// Cuts `0..count` into blocks and adds up what `part` returns for each of them.
///
/// The blocks do not depend on the computer, so neither does the rounding.
///
/// # Panics
///
/// If `part` panics, see [`map`].
///
/// # Examples
///
/// ```
/// use mathlib::cpu::threads;
///
/// let total: usize = threads::sum(100_001, |range| range.sum());
/// assert_eq!(total, 5_000_050_000);
/// ```
pub fn sum<S>(count: usize, part: impl Fn(Range<usize>) -> S + Sync) -> S
where
    S: std::iter::Sum + Send,
{
    if count <= BLOCK {
        return part(0..count);
    }
    let block = |i| part(i * BLOCK..count.min((i + 1) * BLOCK));
    map(0..count.div_ceil(BLOCK), block).into_iter().sum()
}

/// Runs both functions, at the same time if another core is free, and returns both results.
///
/// It asks for help right away, so each function should take 20 microseconds or more.
///
/// # Panics
///
/// If one of the functions panics.
///
/// # Examples
///
/// ```
/// use mathlib::cpu::threads;
///
/// let (left, right) = threads::join(|| 2 + 2, || "four".len());
/// assert_eq!(left, right);
/// ```
pub fn join<A, B, RA, RB>(a: A, b: B) -> (RA, RB)
where
    A: FnOnce() -> RA + Send,
    B: FnOnce() -> RB + Send,
    RA: Send,
    RB: Send,
{
    let (a, b) = (Mutex::new(Some(a)), Mutex::new(Some(b)));
    let (left, right) = (Mutex::new(None), Mutex::new(None));
    share(1, &|| {
        if let Some(a) = take(&a) {
            let result = a();
            *lock(&left) = Some(result);
        } else if let Some(b) = take(&b) {
            let result = b();
            *lock(&right) = Some(result);
        } else {
            return false;
        }
        true
    });
    let both = take(&left).zip(take(&right));
    both.expect("both ran, or `share` panicked")
}

struct Pool {
    jobs: Mutex<Vec<&'static Job<'static>>>,
    /// There is a new job.
    wake: Condvar,
    /// The last helper left some job.
    left: Condvar,
    helpers: usize,
}

/// Work that many threads can take part in. It lives on the stack of the call that needs help.
struct Job<'a> {
    /// Does one piece, or returns false if there is none left.
    piece: &'a (dyn Fn() -> bool + Sync),
    over: AtomicBool,
    /// Changes only while the list of jobs is locked.
    helpers: AtomicUsize,
    panic: Mutex<Option<Box<dyn Any + Send>>>,
}

impl Job<'_> {
    /// Does pieces until none is left. Never panics.
    fn work(&self) {
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            while !self.over.load(Relaxed) {
                if !(self.piece)() {
                    break;
                }
            }
        }));
        self.over.store(true, Relaxed);
        if let Err(panic) = result {
            let mut first = lock(&self.panic);
            if first.is_none() {
                *first = Some(panic);
            } else {
                // To drop it could panic again.
                mem::forget(panic);
            }
        }
    }
}

/// Repeats `piece` on this thread and up to `helpers` others until it returns false.
///
/// It waits only for pieces that a thread is already working on. So it cannot get stuck, even if
/// all threads are busy or `piece` shares work itself.
fn share(helpers: usize, piece: &(dyn Fn() -> bool + Sync)) {
    let pool = pool();
    let helpers = helpers.min(pool.helpers);
    if helpers == 0 {
        while piece() {}
        return;
    }
    let job = Job {
        piece,
        over: AtomicBool::new(false),
        helpers: AtomicUsize::new(0),
        panic: Mutex::new(None),
    };
    // SAFETY: The helpers find the job only in the list. Below, it leaves the list before this
    // function ends, and the function waits until no helper uses it any more. `work` does not
    // panic, so nothing skips that.
    let shared = unsafe { mem::transmute::<&Job<'_>, &'static Job<'static>>(&job) };
    lock(&pool.jobs).push(shared);
    for _ in 0..helpers {
        pool.wake.notify_one();
    }
    job.work();
    let mut jobs = lock(&pool.jobs);
    jobs.retain(|other| !ptr::eq(*other, shared));
    while job.helpers.load(Relaxed) > 0 {
        jobs = wait(&pool.left, jobs);
    }
    drop(jobs);
    if let Some(panic) = take(&job.panic) {
        panic::resume_unwind(panic);
    }
}

/// What a helper does all its life: the oldest open job first, as it is likely the largest.
fn help(pool: &'static Pool) {
    let mut jobs = lock(&pool.jobs);
    loop {
        let open = jobs.iter().find(|job| !job.over.load(Relaxed)).copied();
        let Some(job) = open else {
            jobs = wait(&pool.wake, jobs);
            continue;
        };
        job.helpers.fetch_add(1, Relaxed);
        drop(jobs);
        job.work();
        jobs = lock(&pool.jobs);
        if job.helpers.fetch_sub(1, Relaxed) == 1 {
            pool.left.notify_all();
        }
    }
}

fn pool() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(|| {
        // A new thread waits in `pool()` until this function is done.
        let start = |i: &usize| {
            let thread = thread::Builder::new().name(format!("mathlib-{i}"));
            thread.spawn(|| help(pool())).is_ok()
        };
        Pool {
            jobs: Mutex::new(Vec::new()),
            wake: Condvar::new(),
            left: Condvar::new(),
            helpers: (1..cores()).filter(start).count(),
        }
    })
}

fn cores() -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    *CORES.get_or_init(|| thread::available_parallelism().map_or(1, usize::from))
}

/// Locks even if a thread panicked in between: every piece is either done or not.
fn lock<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wait<'a, T>(signal: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    signal.wait(guard).unwrap_or_else(PoisonError::into_inner)
}

fn take<T>(slot: &Mutex<Option<T>>) -> Option<T> {
    lock(slot).take()
}
