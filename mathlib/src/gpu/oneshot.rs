//! A channel for a single value, so that an `async` function can wait for a callback.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// The sender was dropped without a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canceled;

/// Goes into the callback.
pub struct Sender<T>(Arc<Slot<T>>);

/// Waits for the value.
pub struct Receiver<T>(Arc<Slot<T>>);

struct Slot<T>(Mutex<State<T>>);

struct State<T> {
    value: Option<T>,
    waiting: Option<Waker>,
    closed: bool,
}

/// Creates both ends.
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let slot = Arc::new(Slot(Mutex::new(State {
        value: None,
        waiting: None,
        closed: false,
    })));
    (Sender(slot.clone()), Receiver(slot))
}

impl<T> Slot<T> {
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Sender<T> {
    /// Hands over the value. Returns it if nobody waits for it any more.
    pub fn send(self, value: T) -> Result<(), T> {
        if Arc::strong_count(&self.0) == 1 {
            return Err(value);
        }
        self.0.lock().value = Some(value);
        Ok(())
    }
}

/// Also runs at the end of `send`, and wakes the receiver in both cases.
impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.closed = true;
        let waiting = state.waiting.take();
        drop(state);
        if let Some(waker) = waiting {
            waker.wake();
        }
    }
}

impl<T> Future for Receiver<T> {
    type Output = Result<T, Canceled>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let mut state = self.0.lock();
        if let Some(value) = state.value.take() {
            return Poll::Ready(Ok(value));
        }
        if state.closed {
            return Poll::Ready(Err(Canceled));
        }
        state.waiting = Some(context.waker().clone());
        Poll::Pending
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{Canceled, channel};
    use crate::executor::block_on;
    use std::thread;

    #[test]
    fn a_waiting_receiver_gets_the_value_or_hears_that_none_will_come() {
        let (sender, receiver) = channel();
        let other = thread::spawn(move || sender.send(7));
        assert_eq!(block_on(receiver), Ok(7));
        assert_eq!(other.join().unwrap(), Ok(()));

        let (sender, receiver) = channel::<i32>();
        let other = thread::spawn(move || drop(sender));
        assert_eq!(block_on(receiver), Err(Canceled));
        other.join().unwrap();

        let (sender, receiver) = channel();
        drop(receiver);
        assert_eq!(sender.send(7), Err(7));
    }
}
