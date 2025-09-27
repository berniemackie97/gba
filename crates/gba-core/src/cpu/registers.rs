use bitflags::bitflags;

/// CPU execution mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuMode {
    /// User mode.
    User = 0b10000,
    /// Fast interrupt mode.
    Fiq = 0b10001,
    /// IRQ mode.
    Irq = 0b10010,
    /// Supervisor mode (reset entry).
    Supervisor = 0b10011,
    /// Abort mode.
    Abort = 0b10111,
    /// Undefined instruction mode.
    Undefined = 0b11011,
    /// System mode (privileged, shares user bank).
    System = 0b11111,
}

impl CpuMode {
    /// Returns true when the mode has a dedicated SPSR register.
    #[must_use]
    pub fn has_spsr(self) -> bool {
        matches!(
            self,
            Self::Fiq | Self::Irq | Self::Supervisor | Self::Abort | Self::Undefined
        )
    }

    /// Converts to the canonical CPSR bit pattern.
    #[must_use]
    pub fn bits(self) -> u32 {
        self as u32
    }
}

bitflags! {
    /// CPSR flag bits (only upper bits are modelled here).
    #[derive(Debug, Clone, Copy)]
    pub struct StatusFlags: u32 {
        /// Negative flag.
        const NEGATIVE = 1 << 31;
        /// Zero flag.
        const ZERO = 1 << 30;
        /// Carry/Borrow flag.
        const CARRY = 1 << 29;
        /// Signed overflow flag.
        const OVERFLOW = 1 << 28;
        /// Sticky saturation flag.
        const SATURATION = 1 << 27;
        /// IRQ disable flag.
        const IRQ_DISABLE = 1 << 7;
        /// FIQ disable flag.
        const FIQ_DISABLE = 1 << 6;
        /// Thumb state flag.
        const THUMB = 1 << 5;
    }
}

/// Current program status register abstraction.
#[derive(Clone, Copy, Debug)]
pub struct Cpsr {
    flags: StatusFlags,
    mode: CpuMode,
}

impl Cpsr {
    /// Creates a CPSR with the provided mode and default interrupt mask.
    #[must_use]
    pub fn new(mode: CpuMode) -> Self {
        Self {
            flags: StatusFlags::IRQ_DISABLE | StatusFlags::FIQ_DISABLE,
            mode,
        }
    }

    /// Returns the raw CPSR value.
    #[must_use]
    pub fn bits(self) -> u32 {
        self.flags.bits() | self.mode.bits()
    }

    /// Updates the CPSR from a raw value.
    pub fn set_bits(&mut self, value: u32) {
        let mode_bits = value & 0x1F;
        self.mode = match mode_bits {
            0b10000 => CpuMode::User,
            0b10001 => CpuMode::Fiq,
            0b10010 => CpuMode::Irq,
            0b10011 => CpuMode::Supervisor,
            0b10111 => CpuMode::Abort,
            0b11011 => CpuMode::Undefined,
            0b11111 => CpuMode::System,
            _ => CpuMode::User,
        };
        self.flags = StatusFlags::from_bits_truncate(value & !0x1F);
    }

    /// Returns the current CPU mode.
    #[must_use]
    pub fn mode(self) -> CpuMode {
        self.mode
    }

    /// Updates the stored mode (Synced with external register banks).
    pub fn set_mode(&mut self, mode: CpuMode) {
        self.mode = mode;
    }

    /// Returns true when the CPU is executing Thumb instructions.
    #[must_use]
    pub fn thumb(self) -> bool {
        self.flags.contains(StatusFlags::THUMB)
    }

    /// Sets or clears the Thumb bit.
    pub fn set_thumb(&mut self, enabled: bool) {
        self.flags.set(StatusFlags::THUMB, enabled);
    }

    /// Returns the carry flag state.
    #[must_use]
    pub fn carry(self) -> bool {
        self.flags.contains(StatusFlags::CARRY)
    }

    /// Sets the carry flag.
    pub fn set_carry(&mut self, value: bool) {
        self.flags.set(StatusFlags::CARRY, value);
    }

    /// Updates N and Z from a 32-bit result.
    pub fn set_nz(&mut self, result: u32) {
        self.flags
            .set(StatusFlags::NEGATIVE, result & 0x8000_0000 != 0);
        self.flags.set(StatusFlags::ZERO, result == 0);
    }

    /// Sets the overflow flag.
    pub fn set_overflow(&mut self, value: bool) {
        self.flags.set(StatusFlags::OVERFLOW, value);
    }

    /// Returns the raw status flags value.
    #[must_use]
    pub fn flags(self) -> StatusFlags {
        self.flags
    }

    /// Replaces the flag bits.
    pub fn set_flags(&mut self, flags: StatusFlags) {
        self.flags = flags;
    }
}

impl Default for Cpsr {
    fn default() -> Self {
        Self::new(CpuMode::Supervisor)
    }
}

#[derive(Clone, Debug, Default)]
struct BankedRegisters {
    fiq: [u32; 7],
    irq: [u32; 2],
    svc: [u32; 2],
    abt: [u32; 2],
    und: [u32; 2],
}

#[derive(Clone, Debug, Default)]
struct BankedSpsr {
    fiq: Option<u32>,
    irq: Option<u32>,
    svc: Option<u32>,
    abt: Option<u32>,
    und: Option<u32>,
}

/// Complete CPU register file with mode-aware banking.
#[derive(Clone, Debug)]
pub struct Registers {
    current: [u32; 16],
    banked: BankedRegisters,
    spsr: BankedSpsr,
    cpsr: Cpsr,
}

impl Registers {
    /// Creates a new register file in supervisor mode.
    #[must_use]
    pub fn new() -> Self {
        Self {
            current: [0; 16],
            banked: BankedRegisters::default(),
            spsr: BankedSpsr::default(),
            cpsr: Cpsr::default(),
        }
    }

    /// Returns an immutable reference to the CPSR.
    #[must_use]
    pub fn cpsr(&self) -> &Cpsr {
        &self.cpsr
    }

    /// Returns a mutable reference to the CPSR.
    pub fn cpsr_mut(&mut self) -> &mut Cpsr {
        &mut self.cpsr
    }

    /// Fetches the current CPU mode.
    #[must_use]
    pub fn mode(&self) -> CpuMode {
        self.cpsr.mode()
    }

    /// Returns the program counter (r15).
    #[must_use]
    pub fn pc(&self) -> u32 {
        self.current[15]
    }

    /// Returns the PC value as observed by instructions (accounts for pipeline).
    #[must_use]
    pub fn visible_pc(&self) -> u32 {
        if self.cpsr.thumb() {
            self.current[15].wrapping_add(4)
        } else {
            self.current[15].wrapping_add(8)
        }
    }

    /// Assigns the program counter.
    pub fn set_pc(&mut self, value: u32) {
        self.current[15] = value;
    }

    /// Returns the link register (r14).
    #[must_use]
    pub fn lr(&self) -> u32 {
        self.current[14]
    }

    /// Sets the link register.
    pub fn set_lr(&mut self, value: u32) {
        self.current[14] = value;
    }

    /// Returns the stack pointer (r13).
    #[must_use]
    pub fn sp(&self) -> u32 {
        self.current[13]
    }

    /// Sets the stack pointer.
    pub fn set_sp(&mut self, value: u32) {
        self.current[13] = value;
    }

    /// Reads a general-purpose register.
    #[must_use]
    pub fn get(&self, index: usize) -> u32 {
        self.current[index]
    }

    /// Writes a general-purpose register.
    pub fn set(&mut self, index: usize, value: u32) {
        self.current[index] = value;
    }

    /// Returns the SPSR for the supplied mode.
    #[must_use]
    pub fn spsr(&self, mode: CpuMode) -> Option<u32> {
        match mode {
            CpuMode::Fiq => self.spsr.fiq,
            CpuMode::Irq => self.spsr.irq,
            CpuMode::Supervisor => self.spsr.svc,
            CpuMode::Abort => self.spsr.abt,
            CpuMode::Undefined => self.spsr.und,
            CpuMode::User | CpuMode::System => None,
        }
    }

    /// Stores a new SPSR value for the supplied mode.
    pub fn set_spsr(&mut self, mode: CpuMode, value: u32) {
        match mode {
            CpuMode::Fiq => self.spsr.fiq = Some(value),
            CpuMode::Irq => self.spsr.irq = Some(value),
            CpuMode::Supervisor => self.spsr.svc = Some(value),
            CpuMode::Abort => self.spsr.abt = Some(value),
            CpuMode::Undefined => self.spsr.und = Some(value),
            CpuMode::User | CpuMode::System => {}
        }
    }

    /// Switches to the provided CPU mode, persisting/restoring banked registers.
    pub fn set_mode(&mut self, mode: CpuMode) {
        if mode == self.mode() {
            return;
        }
        self.save_banked(self.mode());
        self.restore_banked(mode);
        self.cpsr.set_mode(mode);
    }

    fn save_banked(&mut self, mode: CpuMode) {
        match mode {
            CpuMode::Fiq => {
                self.banked.fiq[..5].copy_from_slice(&self.current[8..13]);
                self.banked.fiq[5] = self.current[13];
                self.banked.fiq[6] = self.current[14];
            }
            CpuMode::Irq => {
                self.banked.irq[0] = self.current[13];
                self.banked.irq[1] = self.current[14];
            }
            CpuMode::Supervisor => {
                self.banked.svc[0] = self.current[13];
                self.banked.svc[1] = self.current[14];
            }
            CpuMode::Abort => {
                self.banked.abt[0] = self.current[13];
                self.banked.abt[1] = self.current[14];
            }
            CpuMode::Undefined => {
                self.banked.und[0] = self.current[13];
                self.banked.und[1] = self.current[14];
            }
            CpuMode::User | CpuMode::System => {}
        }
    }

    fn restore_banked(&mut self, mode: CpuMode) {
        match mode {
            CpuMode::Fiq => {
                self.current[8..13].copy_from_slice(&self.banked.fiq[..5]);
                self.current[13] = self.banked.fiq[5];
                self.current[14] = self.banked.fiq[6];
            }
            CpuMode::Irq => {
                self.current[13] = self.banked.irq[0];
                self.current[14] = self.banked.irq[1];
            }
            CpuMode::Supervisor => {
                self.current[13] = self.banked.svc[0];
                self.current[14] = self.banked.svc[1];
            }
            CpuMode::Abort => {
                self.current[13] = self.banked.abt[0];
                self.current[14] = self.banked.abt[1];
            }
            CpuMode::Undefined => {
                self.current[13] = self.banked.und[0];
                self.current[14] = self.banked.und[1];
            }
            CpuMode::User | CpuMode::System => {}
        }
    }
}

impl Default for Registers {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_switching_roundtrips() {
        let mut regs = Registers::new();
        regs.set(13, 0xAAAA_BBBB);
        regs.set(14, 0xCCCC_DDDD);
        regs.set_mode(CpuMode::Irq);
        regs.set(13, 0x1111_2222);
        regs.set_mode(CpuMode::Supervisor);
        assert_eq!(regs.sp(), 0xAAAA_BBBB);
        regs.set_mode(CpuMode::Irq);
        assert_eq!(regs.sp(), 0x1111_2222);
    }

    #[test]
    fn cpsr_thumb_flag_updates() {
        let mut cpsr = Cpsr::default();
        assert!(!cpsr.thumb());
        cpsr.set_thumb(true);
        assert!(cpsr.thumb());
        cpsr.set_thumb(false);
        assert!(!cpsr.thumb());
    }
}
