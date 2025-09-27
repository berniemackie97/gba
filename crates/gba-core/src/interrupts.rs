//! Interrupt flag definitions and controller state.
use bitflags::bitflags;

bitflags! {
    /// Interrupt enable/request bits as used by the GBA interrupt controller.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct InterruptFlags: u16 {
        /// Vertical blank interrupt.
        const VBLANK = 0x0001;
        /// Horizontal blank interrupt.
        const HBLANK = 0x0002;
        /// V-counter match interrupt.
        const VCOUNT = 0x0004;
        /// Timer 0 overflow.
        const TIMER0 = 0x0008;
        /// Timer 1 overflow.
        const TIMER1 = 0x0010;
        /// Timer 2 overflow.
        const TIMER2 = 0x0020;
        /// Timer 3 overflow.
        const TIMER3 = 0x0040;
        /// Serial communication interrupt.
        const SERIAL = 0x0080;
        /// DMA channel 0.
        const DMA0 = 0x0100;
        /// DMA channel 1.
        const DMA1 = 0x0200;
        /// DMA channel 2.
        const DMA2 = 0x0400;
        /// DMA channel 3.
        const DMA3 = 0x0800;
        /// Keypad interrupt.
        const KEYPAD = 0x1000;
        /// Game Pak interrupt.
        const GAMEPAK = 0x2000;
    }
}

/// High-level view of the interrupt controller state.
#[derive(Default, Debug, Clone)]
pub struct InterruptController {
    enabled: InterruptFlags,
    requested: InterruptFlags,
    master_enable: bool,
}

impl InterruptController {
    /// Creates a controller with all interrupts disabled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether any pending interrupt should trigger the CPU.
    #[must_use]
    pub fn should_service(&self) -> bool {
        self.master_enable && !(self.enabled & self.requested).is_empty()
    }

    /// Updates the interrupt enable mask.
    pub fn set_enabled(&mut self, enabled: InterruptFlags) {
        self.enabled = enabled;
    }

    /// Requests an interrupt line.
    pub fn request(&mut self, flag: InterruptFlags) {
        self.requested |= flag;
    }

    /// Clears an interrupt request.
    pub fn acknowledge(&mut self, flag: InterruptFlags) {
        self.requested.remove(flag);
    }

    /// Enables or disables the master interrupt flag.
    pub fn set_master_enable(&mut self, enable: bool) {
        self.master_enable = enable;
    }

    /// Serialises the request bits for IO register reads.
    #[must_use]
    pub fn requested(&self) -> InterruptFlags {
        self.requested
    }

    /// Serialises the enable bits for IO register reads.
    #[must_use]
    pub fn enabled(&self) -> InterruptFlags {
        self.enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_reports_when_active() {
        let mut ic = InterruptController::new();
        ic.set_master_enable(true);
        ic.set_enabled(InterruptFlags::VBLANK | InterruptFlags::DMA0);
        ic.request(InterruptFlags::DMA0);
        assert!(ic.should_service());
        ic.acknowledge(InterruptFlags::DMA0);
        assert!(!ic.should_service());
    }
}
