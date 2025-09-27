//! DMA controller scaffolding that integrates with the scheduler and interrupt router.
use crate::bus::SystemBus;
use crate::interrupts::{InterruptController, InterruptFlags};
use crate::scheduler::{EventKind, Scheduler, Timestamp};

#[derive(Debug, Default, Clone)]
struct DmaChannel {
    source: u32,
    dest: u32,
    count: u16,
    control: u16,
    active: bool,
    next_event: Option<Timestamp>,
}

impl DmaChannel {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn schedule(&mut self, id: usize, scheduler: &mut Scheduler) {
        if !self.active {
            return;
        }
        let trigger = scheduler.now().advance(1);
        self.next_event = Some(trigger);
        scheduler.schedule(
            trigger,
            EventKind::Dma {
                channel: dma_id(id),
            },
        );
    }

    fn handle_event(
        &mut self,
        id: usize,
        scheduler: &mut Scheduler,
        interrupts: &mut InterruptController,
    ) {
        if !self.active {
            return;
        }
        self.active = false;
        request_dma_interrupt(id, interrupts);
        self.next_event = None;
        scheduler.cancel(EventKind::Dma {
            channel: dma_id(id),
        });
    }
}

/// High-level representation of the four DMA channels.
#[derive(Debug, Default, Clone)]
pub struct DmaController {
    channels: [DmaChannel; 4],
}

impl DmaController {
    /// Creates an idle DMA controller.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears channel state and cancels any queued DMA events.
    pub fn reset(&mut self, scheduler: &mut Scheduler) {
        for (index, channel) in self.channels.iter_mut().enumerate() {
            channel.reset();
            scheduler.cancel(EventKind::Dma {
                channel: dma_id(index),
            });
        }
    }

    /// Configures a DMA channel and schedules a placeholder completion tick.
    pub fn configure(
        &mut self,
        id: usize,
        source: u32,
        dest: u32,
        count: u16,
        control: u16,
        scheduler: &mut Scheduler,
    ) {
        if let Some(channel) = self.channels.get_mut(id) {
            channel.source = source;
            channel.dest = dest;
            channel.count = count;
            channel.control = control;
            channel.active = (control & 0x8000) != 0;
            channel.schedule(id, scheduler);
        }
    }

    /// Handles a scheduled DMA completion event.
    pub fn handle_event(&mut self, id: usize, scheduler: &mut Scheduler, bus: &mut SystemBus) {
        if let Some(channel) = self.channels.get_mut(id) {
            let interrupts = bus.interrupts();
            channel.handle_event(id, scheduler, interrupts);
        }
    }
}

fn request_dma_interrupt(channel: usize, interrupts: &mut InterruptController) {
    let flag = match channel {
        0 => InterruptFlags::DMA0,
        1 => InterruptFlags::DMA1,
        2 => InterruptFlags::DMA2,
        3 => InterruptFlags::DMA3,
        _ => return,
    };
    interrupts.request(flag);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::SystemBus;

    #[test]
    fn dma_channel_requests_interrupt() {
        let mut scheduler = Scheduler::new();
        let mut dma = DmaController::new();
        let mut bus = SystemBus::new();

        dma.configure(0, 0x0800_0000, 0x0200_0000, 0x10, 0x8000, &mut scheduler);
        scheduler.advance(1);
        while let Some(event) = scheduler.pop_due() {
            if let EventKind::Dma { channel } = event {
                dma.handle_event(usize::from(channel), &mut scheduler, &mut bus);
            }
        }

        let requested = {
            let controller = bus.interrupts();
            controller.requested()
        };
        assert!(requested.contains(InterruptFlags::DMA0));
    }
}

#[inline]
fn dma_id(index: usize) -> u8 {
    debug_assert!(index < 4);
    #[allow(clippy::cast_possible_truncation)]
    {
        index as u8
    }
}
