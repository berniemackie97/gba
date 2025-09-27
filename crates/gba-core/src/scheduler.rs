//! Simple cycle-based event scheduler for hardware units.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Global cycle timestamp used by the scheduler and CPU.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(pub u64);

impl Timestamp {
    /// Returns a new timestamp advanced by the provided number of cycles.
    #[must_use]
    pub fn advance(self, cycles: u64) -> Self {
        Self(self.0.saturating_add(cycles))
    }
}

/// Identifiers for events understood by the scheduler.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// Hardware timer overflow.
    Timer {
        /// Hardware timer index (0-3).
        id: u8,
    },
    /// Horizontal blank interval start.
    HBlank,
    /// Vertical blank interval start.
    VBlank,
    /// DMA transfer request.
    Dma {
        /// DMA channel index (0-3).
        channel: u8,
    },
    /// Placeholder for subsystems that need custom hooks.
    Custom(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ScheduledEvent {
    at: Timestamp,
    kind: EventKind,
}

impl Ord for ScheduledEvent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.at.cmp(&other.at)
    }
}

impl PartialOrd for ScheduledEvent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Minimal deterministic scheduler for cycle-based events.
#[derive(Default, Debug)]
pub struct Scheduler {
    now: Timestamp,
    queue: BinaryHeap<Reverse<ScheduledEvent>>,
}

impl Scheduler {
    /// Creates an empty scheduler starting at cycle zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current master clock timestamp.
    #[must_use]
    pub fn now(&self) -> Timestamp {
        self.now
    }

    /// Schedules an event at the provided timestamp.
    pub fn schedule(&mut self, at: Timestamp, kind: EventKind) {
        self.queue.push(Reverse(ScheduledEvent { at, kind }));
    }

    /// Advances the scheduler forward by the given number of cycles.
    pub fn advance(&mut self, cycles: u64) {
        self.now = self.now.advance(cycles);
    }

    /// Pops the next event that is due to run at or before the current timestamp.
    pub fn pop_due(&mut self) -> Option<EventKind> {
        match self.queue.peek() {
            Some(Reverse(event)) if event.at.0 <= self.now.0 => {
                self.queue.pop().map(|Reverse(e)| e.kind)
            }
            _ => None,
        }
    }

    /// Clears pending events for a given kind.
    pub fn cancel(&mut self, kind: EventKind) {
        self.queue = self
            .queue
            .drain()
            .filter(|Reverse(event)| event.kind != kind)
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduler_runs_events_in_order() {
        let mut scheduler = Scheduler::new();
        scheduler.schedule(Timestamp(10), EventKind::HBlank);
        scheduler.schedule(Timestamp(5), EventKind::VBlank);
        scheduler.advance(5);
        assert_eq!(scheduler.pop_due(), Some(EventKind::VBlank));
        assert_eq!(scheduler.pop_due(), None);
        scheduler.advance(5);
        assert_eq!(scheduler.pop_due(), Some(EventKind::HBlank));
    }

    #[test]
    fn scheduler_cancel_removes_events() {
        let mut scheduler = Scheduler::new();
        scheduler.schedule(Timestamp(2), EventKind::Custom(7));
        scheduler.cancel(EventKind::Custom(7));
        scheduler.advance(10);
        assert_eq!(scheduler.pop_due(), None);
    }
}
