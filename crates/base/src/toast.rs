//! A bounded queue of independent notifications. The host schedules the nearest deadline.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
enum Lifetime {
    Running(Instant),
    Paused(Duration),
    Exiting(Instant),
}

/// An entry keeps its identity across changes to the stacking order.
pub struct Toast<T> {
    /// Stable key for animation and dismissal.
    pub id: usize,
    /// Content owned by the host.
    pub value: T,
    lifetime: Lifetime,
}

impl<T> Toast<T> {
    /// Exiting items stay mounted until their removal deadline, even when paused.
    pub fn is_exiting(&self) -> bool {
        matches!(self.lifetime, Lifetime::Exiting(_))
    }
}

/// A window's active and exiting toasts, ordered from oldest to newest.
pub struct ToastQueue<T> {
    items: VecDeque<Toast<T>>,
    limit: usize,
    stay: Duration,
    next_id: usize,
    paused: bool,
}

impl<T> ToastQueue<T> {
    /// Keep at most `limit` items including those still animating out.
    pub fn new(limit: usize, stay: Duration) -> Self {
        Self {
            items: VecDeque::new(),
            limit,
            stay,
            next_id: 0,
            paused: false,
        }
    }

    /// Return entries in paint order, including those that are leaving.
    pub fn items(&self) -> impl DoubleEndedIterator<Item = &Toast<T>> + ExactSizeIterator {
        self.items.iter()
    }

    /// Whether the stack can be unmounted.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Insert a message with a fresh timeout, evicting the oldest entry immediately at capacity.
    pub fn push(&mut self, value: T, now: Instant) {
        if self.limit == 0 {
            return;
        }
        if self.items.len() == self.limit {
            self.items.pop_front();
        }
        let lifetime = if self.paused {
            Lifetime::Paused(self.stay)
        } else {
            Lifetime::Running(now + self.stay)
        };
        self.items.push_back(Toast {
            id: self.next_id,
            value,
            lifetime,
        });
        self.next_id = self.next_id.wrapping_add(1);
    }

    /// Freeze the time remaining on each card, or resume from exactly that budget.
    pub fn set_paused(&mut self, paused: bool, now: Instant) {
        if paused == self.paused {
            return;
        }
        self.paused = paused;
        for item in &mut self.items {
            item.lifetime = match (item.lifetime, paused) {
                (Lifetime::Running(at), true) => Lifetime::Paused(at.saturating_duration_since(now)),
                (Lifetime::Paused(left), false) => Lifetime::Running(now + left),
                (lifetime, _) => lifetime,
            };
        }
    }

    /// Begin an exit only once. Zero duration removes the item immediately.
    pub fn dismiss(&mut self, id: usize, now: Instant, exit: Duration) -> bool {
        let Some(index) = self.items.iter().position(|i| i.id == id && !i.is_exiting()) else {
            return false;
        };
        if exit.is_zero() {
            self.items.remove(index);
        } else {
            self.items[index].lifetime = Lifetime::Exiting(now + exit);
        }
        true
    }

    /// Resolve all elapsed deadlines. After a long sleep there is no stale exit to replay.
    pub fn advance(&mut self, now: Instant, exit: Duration) {
        self.items.retain_mut(|item| {
            if let Lifetime::Running(at) = item.lifetime
                && at <= now
            {
                item.lifetime = Lifetime::Exiting(at + exit);
            }
            !matches!(item.lifetime, Lifetime::Exiting(at) if at <= now || exit.is_zero())
        });
    }

    /// The host needs no timer while empty or while every entry is paused.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.items
            .iter()
            .filter_map(|item| match item.lifetime {
                Lifetime::Running(at) | Lifetime::Exiting(at) => Some(at),
                Lifetime::Paused(_) => None,
            })
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAY: Duration = Duration::from_secs(5);
    const EXIT: Duration = Duration::from_millis(200);

    #[test]
    fn each_message_keeps_its_remaining_time_including_a_message_received_while_paused() {
        let start = Instant::now();
        let mut list = ToastQueue::new(3, STAY);
        list.push("first", start);
        list.set_paused(true, start + Duration::from_secs(3));
        list.push("second", start + STAY);
        list.set_paused(true, start + STAY);
        assert_eq!(list.next_deadline(), None);
        let resume = start + Duration::from_secs(100);
        list.set_paused(false, resume);
        let due = resume + Duration::from_secs(2);
        assert_eq!(list.next_deadline(), Some(due));
        list.advance(due, EXIT);
        assert!(list.items().next().unwrap().is_exiting());
        assert!(!list.dismiss(0, due, EXIT));
        assert_eq!(list.next_deadline(), Some(due + EXIT));
        list.advance(due + EXIT, EXIT);
        assert_eq!(list.next_deadline(), Some(resume + STAY));
        list.advance(resume + STAY + STAY, EXIT);
        assert!(list.is_empty());
    }

    #[test]
    fn exits_finish_during_pause_and_eviction_does_not_reuse_ids() {
        let now = Instant::now();
        let mut list = ToastQueue::new(2, STAY);
        list.set_paused(true, now);
        for i in 0..3 {
            list.push(i, now);
        }
        assert!(!list.dismiss(0, now, EXIT));
        assert!(list.dismiss(1, now, EXIT));
        assert_eq!(list.next_deadline(), Some(now + EXIT));
        list.advance(now + EXIT, EXIT);
        assert_eq!(list.items().len(), 1);
        assert!(list.dismiss(2, now + EXIT, Duration::ZERO));
        assert_eq!(list.next_deadline(), None);
        assert!(list.is_empty());
    }
}
