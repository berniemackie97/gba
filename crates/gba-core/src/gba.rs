//! High-level orchestration of the GBA system components.
use crate::bus::SystemBus;
use crate::cartridge::{Cartridge, CartridgeError};
use crate::cpu::{Cpu, StepResult};
use crate::dma::DmaController;
use crate::scheduler::{EventKind, Scheduler};
use crate::timers::TimerArray;

/// Top-level Game Boy Advance system state.
#[derive(Debug)]
pub struct Gba {
    cpu: Cpu,
    bus: SystemBus,
    scheduler: Scheduler,
    timers: TimerArray,
    dma: DmaController,
}

impl Gba {
    /// Creates a new system with powered-off state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            bus: SystemBus::new(),
            scheduler: Scheduler::new(),
            timers: TimerArray::new(),
            dma: DmaController::new(),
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
        self.timers.reset(&mut self.scheduler);
        self.dma.reset(&mut self.scheduler);
    }

    /// Executes a single CPU instruction.
    ///
    /// # Errors
    /// Propagates any [`CpuError`] raised by the core when execution fails.
    pub fn step(&mut self) -> StepResult {
        let cycles = self.cpu.step(&mut self.bus)?;
        self.scheduler.advance(u64::from(cycles));
        self.service_pending_events();
        Ok(cycles)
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

    /// Returns the timer array for inspection.
    #[must_use]
    pub fn timers(&self) -> &TimerArray {
        &self.timers
    }

    /// Returns the DMA controller state.
    #[must_use]
    pub fn dma(&self) -> &DmaController {
        &self.dma
    }

    /// Grants mutable access to the timer array.
    pub fn timers_mut(&mut self) -> &mut TimerArray {
        &mut self.timers
    }

    /// Grants mutable access to the DMA controller.
    pub fn dma_mut(&mut self) -> &mut DmaController {
        &mut self.dma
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

    fn service_pending_events(&mut self) {
        while let Some(event) = self.scheduler.pop_due() {
            match event {
                EventKind::Timer { id } => {
                    self.timers
                        .handle_event(id as usize, &mut self.scheduler, &mut self.bus);
                }
                EventKind::Dma { channel } => {
                    self.dma
                        .handle_event(channel as usize, &mut self.scheduler, &mut self.bus);
                }
                _ => {}
            }
        }
    }
}

impl Default for Gba {
    fn default() -> Self {
        Self::new()
    }
}
