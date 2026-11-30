//! A bounded inbox for messages from app-owned workers.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, Weak},
};

const CAPACITY: usize = 128;

/// A message that could not be queued. Both variants return ownership to the producer.
#[derive(Debug, PartialEq, Eq)]
pub enum TrySendError<M> {
    Full(M),
    Closed(M),
}

struct Queue<M> {
    pending: Mutex<Option<VecDeque<M>>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// Posts to one host attachment. Clones become closed together on detach.
pub struct AppSender<M>(Weak<Queue<M>>);

impl<M> Clone for AppSender<M> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<M> AppSender<M> {
    /// Enqueue without waiting for capacity. A successful send schedules UI delivery.
    pub fn try_send(&self, msg: M) -> Result<(), TrySendError<M>> {
        let Some(queue) = self.0.upgrade() else {
            return Err(TrySendError::Closed(msg));
        };
        let wake = {
            let mut pending = queue.pending.lock().unwrap();
            let Some(messages) = pending.as_mut() else {
                return Err(TrySendError::Closed(msg));
            };
            if messages.len() == CAPACITY {
                return Err(TrySendError::Full(msg));
            }
            let empty = messages.is_empty();
            messages.push_back(msg);
            empty
        };
        if wake {
            (queue.wake)();
        }
        Ok(())
    }
}

pub(crate) struct Inbox<M>(Arc<Queue<M>>);

impl<M> Inbox<M> {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> (Self, AppSender<M>) {
        let queue = Arc::new(Queue {
            pending: Mutex::new(Some(VecDeque::new())),
            wake,
        });
        let sender = AppSender(Arc::downgrade(&queue));
        (Self(queue), sender)
    }

    pub fn pop(&self) -> Option<(M, bool)> {
        let mut pending = self.0.pending.lock().unwrap();
        let messages = pending.as_mut()?;
        let msg = messages.pop_front()?;
        Some((msg, !messages.is_empty()))
    }
}

impl<M> Drop for Inbox<M> {
    fn drop(&mut self) {
        let discarded = self.0.pending.lock().unwrap().take();
        drop(discarded);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn bounded_fifo_coalesces_wakes_and_returns_unsent_messages() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let (inbox, sender) = Inbox::new(Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        let worker = sender.clone();
        std::thread::spawn(move || {
            for i in 0..CAPACITY {
                worker.try_send(i).unwrap();
            }
            assert_eq!(worker.try_send(999), Err(TrySendError::Full(999)));
        })
        .join()
        .unwrap();
        for i in 0..CAPACITY {
            assert_eq!(inbox.pop(), Some((i, i + 1 < CAPACITY)));
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        sender.try_send(42).unwrap();
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        drop(inbox);
        assert_eq!(sender.try_send(100), Err(TrySendError::Closed(100)));
    }

    #[test]
    fn a_send_racing_the_last_pop_has_a_continuation_or_a_new_wake() {
        use std::sync::Barrier;
        for _ in 0..32 {
            let wakes = Arc::new(AtomicUsize::new(0));
            let count = wakes.clone();
            let (inbox, sender) = Inbox::new(Arc::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            }));
            sender.try_send(1).unwrap();
            let start = Arc::new(Barrier::new(2));
            let worker_start = start.clone();
            let worker = std::thread::spawn(move || {
                worker_start.wait();
                sender.try_send(2).unwrap();
            });
            start.wait();
            let (value, more) = inbox.pop().unwrap();
            assert_eq!(value, 1);
            worker.join().unwrap();
            assert!(more || wakes.load(Ordering::SeqCst) == 2);
            assert_eq!(inbox.pop(), Some((2, false)));
        }
    }
}
