#![warn(missing_docs)]
#![warn(clippy::all, clippy::pedantic)]

//! Core library for a modular Game Boy Advance emulator.
//!
//! The crate exposes the key subsystems (CPU, memory bus, cartridge,
//! interrupt controller, DMA/timers, and scheduler) required to build front-ends
//! for the emulator. Every component is designed for testability and can be used
//! independently in isolation tests.

pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod dma;
pub mod gba;
pub mod interrupts;
pub mod scheduler;
pub mod timers;

pub use bus::SystemBus;
pub use cartridge::{Cartridge, CartridgeHeader};
pub use cpu::{Cpu, CpuMode};
pub use dma::DmaController;
pub use gba::Gba;
pub use interrupts::InterruptFlags;
pub use scheduler::{Scheduler, Timestamp};
pub use timers::TimerArray;
