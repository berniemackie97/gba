//! Cycle-accurate ARM7TDMI CPU core used by the emulator.
mod registers;
mod thumb;

use thiserror::Error;

use crate::bus::SystemBus;

pub use registers::{Cpsr, CpuMode, Registers, StatusFlags};

/// CPU execution failures.
#[derive(Debug, Error)]
pub enum CpuError {
    /// Encountered an ARM instruction, which is not implemented yet.
    #[error("ARM execution mode is not implemented (opcode {0:#010x})")]
    ArmNotImplemented(u32),
}

/// Result produced after executing a single instruction.
pub type StepResult = Result<u32, CpuError>;

/// ARM7TDMI CPU model.
#[derive(Debug, Default, Clone)]
pub struct Cpu {
    registers: Registers,
    cycles: u64,
}

impl Cpu {
    /// Creates a new CPU with cleared state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Provides immutable access to the register file.
    #[must_use]
    pub fn registers(&self) -> &Registers {
        &self.registers
    }

    /// Provides mutable access to the register file.
    pub fn registers_mut(&mut self) -> &mut Registers {
        &mut self.registers
    }

    /// Returns the total number of cycles the CPU has executed.
    #[must_use]
    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    /// Performs a software reset and positions the PC at the provided entry point.
    pub fn reset(&mut self, entry_point: u32, thumb: bool) {
        self.registers = Registers::new();
        self.registers.set_pc(entry_point);
        self.registers.set_lr(0);
        self.registers.set_sp(0x0300_7F00); // Default IWRAM stack pointer.
        self.registers.cpsr_mut().set_mode(CpuMode::Supervisor);
        self.registers.cpsr_mut().set_thumb(thumb);
        self.cycles = 0;
    }

    /// Executes a single instruction and returns the number of cycles consumed.
    ///
    /// # Errors
    /// Returns [`CpuError::ArmNotImplemented`] when the CPU attempts to run an ARM opcode,
    /// which is not yet supported.
    pub fn step(&mut self, bus: &mut SystemBus) -> StepResult {
        if self.registers.cpsr().thumb() {
            let pc = self.registers.pc();
            let opcode = bus.read_u16(pc);
            self.registers.set_pc(pc.wrapping_add(2));
            let elapsed = thumb::execute(self, bus, opcode);
            self.cycles += u64::from(elapsed);
            Ok(elapsed)
        } else {
            let pc = self.registers.pc();
            let opcode = bus.read_u32(pc);
            Err(CpuError::ArmNotImplemented(opcode))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::SystemBus;

    fn setup_cpu(code: &[u16], entry: u32) -> (Cpu, SystemBus) {
        let mut cpu = Cpu::new();
        let mut bus = SystemBus::new();
        for (index, instr) in code.iter().enumerate() {
            let addr = entry + (index as u32 * 2);
            bus.write_u16(addr, *instr);
        }
        cpu.reset(entry, true);
        (cpu, bus)
    }

    #[test]
    fn executes_basic_thumb_program() {
        let entry = 0x0300_0000;
        let program = [0x2002, 0x3003]; // MOV r0, #2; ADD r0, #3
        let (mut cpu, mut bus) = setup_cpu(&program, entry);

        cpu.step(&mut bus).unwrap();
        cpu.step(&mut bus).unwrap();

        assert_eq!(cpu.registers().get(0), 5);
        assert_eq!(cpu.registers().pc(), entry + 4);
    }

    #[test]
    fn conditional_branch_takes_effect() {
        let entry = 0x0300_0100;
        let program = [
            0x2001, // MOV r0, #1
            0x2801, // CMP r0, #1 -> Z=1
            0xD001, // BEQ +2 (skip next instruction)
            0x3001, // ADD r0, #1 (should be skipped)
            0x3002, // ADD r0, #2 (executed)
        ];
        let (mut cpu, mut bus) = setup_cpu(&program, entry);

        for _ in 0..5 {
            cpu.step(&mut bus).unwrap();
        }

        assert_eq!(cpu.registers().get(0), 3);
    }
}
