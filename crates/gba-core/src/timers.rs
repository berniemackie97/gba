//! Hardware timer array scaffolding with scheduler integration.
use crate::bus::SystemBus;
use crate::interrupts::{InterruptController, InterruptFlags};
use crate::scheduler::{EventKind, Scheduler, Timestamp};

#[derive(Debug, Default, Clone)]
struct TimerUnit {
    reload: u16,
    counter: u16,
    control: u16,
    enabled: bool,
    next_event: Option<Timestamp>,
}

impl TimerUnit {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn write_reload(&mut self, value: u16) {
        self.reload = value;
        if !self.enabled {
            self.counter = value;
        }
    }

    pub fn write_control(&mut self, value: u16, id: usize, scheduler: &mut Scheduler) {
        let was_enabled = self.enabled;
        self.control = value;
        self.enabled = (value & 0x0080) != 0;
        if self.enabled && !was_enabled {
            self.counter = self.reload;
            self.schedule_next(id, scheduler);
        } else if !self.enabled && was_enabled {
            self.next_event = None;
        }
    }

    pub fn handle_overflow(
        &mut self,
        id: usize,
        scheduler: &mut Scheduler,
        interrupts: &mut InterruptController,
    ) {
        self.counter = self.reload;
        request_timer_interrupt(id, interrupts);
        self.schedule_next(id, scheduler);
    }

    fn schedule_next(&mut self, id: usize, scheduler: &mut Scheduler) {
        if !self.enabled {
            return;
        }
        let prescaler = match self.control & 0x0003 {
            0 => 1u32,
            1 => 64,
            2 => 256,
            _ => 1024,
        };
        let period = calc_period(self.reload);
        let cycles = u64::from(period) * u64::from(prescaler);
        let next = scheduler.now().advance(cycles.max(1));
        self.next_event = Some(next);
        scheduler.schedule(next, EventKind::Timer { id: timer_id(id) });
    }
}

/// Collection of the four general-purpose hardware timers.
#[derive(Debug, Default, Clone)]
pub struct TimerArray {
    units: [TimerUnit; 4],
}

impl TimerArray {
    /// Creates a cleared timer array.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets timers and removes their scheduled overflow events.
    pub fn reset(&mut self, scheduler: &mut Scheduler) {
        for unit in &mut self.units {
            unit.reset();
        }
        for (index, _) in self.units.iter().enumerate() {
            scheduler.cancel(EventKind::Timer {
                id: timer_id(index),
            });
        }
    }

    /// Immediately updates the reload value for the selected timer.
    pub fn write_reload(&mut self, id: usize, value: u16) {
        if let Some(timer) = self.units.get_mut(id) {
            timer.write_reload(value);
        }
    }

    /// Writes the control register and schedules timer overflows when enabling.
    pub fn write_control(&mut self, id: usize, value: u16, scheduler: &mut Scheduler) {
        if let Some(timer) = self.units.get_mut(id) {
            timer.write_control(value, id, scheduler);
        }
    }

    /// Handles a scheduled overflow event triggered by the scheduler.
    pub fn handle_event(&mut self, id: usize, scheduler: &mut Scheduler, bus: &mut SystemBus) {
        if let Some(timer) = self.units.get_mut(id) {
            let interrupts = bus.interrupts();
            timer.handle_overflow(id, scheduler, interrupts);
        }
    }
}

fn calc_period(reload: u16) -> u32 {
    let start = u32::from(reload);
    let span = 0x1_0000u32.wrapping_sub(start);
    if span == 0 { 0x1_0000 } else { span }
}

fn request_timer_interrupt(channel: usize, interrupts: &mut InterruptController) {
    let flag = match channel {
        0 => InterruptFlags::TIMER0,
        1 => InterruptFlags::TIMER1,
        2 => InterruptFlags::TIMER2,
        3 => InterruptFlags::TIMER3,
        _ => return,
    };
    interrupts.request(flag);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::SystemBus;

    #[test]
    fn timer_overflow_requests_interrupt() {
        let mut scheduler = Scheduler::new();
        let mut timers = TimerArray::new();
        let mut bus = SystemBus::new();

        timers.write_reload(0, 0xFF00);
        timers.write_control(0, 0x0080, &mut scheduler);

        scheduler.advance(256);
        while let Some(event) = scheduler.pop_due() {
            if let EventKind::Timer { id } = event {
                timers.handle_event(usize::from(id), &mut scheduler, &mut bus);
            }
        }

        let requested = {
            let controller = bus.interrupts();
            controller.requested()
        };
        assert!(requested.contains(InterruptFlags::TIMER0));
    }
}

#[inline]
fn timer_id(index: usize) -> u8 {
    debug_assert!(index < 4);
    #[allow(clippy::cast_possible_truncation)]
    {
        index as u8
    }
}
