//! High-level orchestration of the GBA system components.
use crate::bus::SystemBus;
use crate::cartridge::{Cartridge, CartridgeError};
use crate::cpu::{Cpu, StepResult};
use crate::scheduler::Scheduler;

/// Top-level Game Boy Advance system state.
#[derive(Debug)]
pub struct Gba {
    cpu: Cpu,
    bus: SystemBus,
    scheduler: Scheduler,
}

impl Gba {
    /// Creates a new system with powered-off state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            bus: SystemBus::new(),
            scheduler: Scheduler::new(),
        }
    }

    /// Loads a ROM image into the cartridge slot.
    ///
    /// # Errors
    /// Returns a [`CartridgeError`] when the supplied data does not contain a valid
    /// Game Pak header.
    pub fn load_rom(&mut self, data: Vec<u8>) -> Result<(), CartridgeError> {
        let cartridge = Cartridge::from_bytes(data)?;
        self.bus.attach_cartridge(cartridge);
        Ok(())
    }

    /// Resets the hardware and positions the CPU at the given entry point.
    pub fn reset(&mut self, entry_point: u32, thumb: bool) {
        self.cpu.reset(entry_point, thumb);
        self.scheduler = Scheduler::new();
    }

    /// Executes a single CPU instruction.
    ///
    /// # Errors
    /// Propagates any [`CpuError`] raised by the core when execution fails.
    pub fn step(&mut self) -> StepResult {
        self.cpu.step(&mut self.bus)
    }

    /// Returns an immutable view of the CPU.
    #[must_use]
    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    /// Returns an immutable reference to the bus (useful for inspection).
    #[must_use]
    pub fn bus(&self) -> &SystemBus {
        &self.bus
    }

    /// Returns the global scheduler.
    #[must_use]
    pub fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }

    /// Grants mutable access to the scheduler for front-ends.
    pub fn scheduler_mut(&mut self) -> &mut Scheduler {
        &mut self.scheduler
    }
}

impl Default for Gba {
    fn default() -> Self {
        Self::new()
    }
}
