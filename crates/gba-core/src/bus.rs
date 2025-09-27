//! Memory bus and hardware register emulation.
use crate::cartridge::Cartridge;
use crate::interrupts::{InterruptController, InterruptFlags};
use std::convert::TryInto;

const BIOS_SIZE: usize = 0x4000;
const WRAM_SIZE: usize = 0x40000;
const IWRAM_SIZE: usize = 0x8000;
const PRAM_SIZE: usize = 0x400;
const VRAM_SIZE: usize = 0x18000;
const OAM_SIZE: usize = 0x400;
const SRAM_SIZE: usize = 0x10000;

fn boxed_filled<const N: usize>(value: u8) -> Box<[u8; N]> {
    vec![value; N]
        .into_boxed_slice()
        .try_into()
        .expect("invalid boxed slice length")
}

/// System bus mapping CPU addresses to emulated components.
#[derive(Debug, Clone)]
pub struct SystemBus {
    bios: [u8; BIOS_SIZE],
    wram: Box<[u8; WRAM_SIZE]>,
    iwram: Box<[u8; IWRAM_SIZE]>,
    pram: [u8; PRAM_SIZE],
    vram: Box<[u8; VRAM_SIZE]>,
    oam: [u8; OAM_SIZE],
    sram: Box<[u8; SRAM_SIZE]>,
    cartridge: Option<Cartridge>,
    interrupts: InterruptController,
}

impl SystemBus {
    /// Creates a cleared memory map with no cartridge attached.
    #[must_use]
    pub fn new() -> Self {
        Self {
            bios: [0; BIOS_SIZE],
            wram: boxed_filled::<WRAM_SIZE>(0),
            iwram: boxed_filled::<IWRAM_SIZE>(0),
            pram: [0; PRAM_SIZE],
            vram: boxed_filled::<VRAM_SIZE>(0),
            oam: [0; OAM_SIZE],
            sram: boxed_filled::<SRAM_SIZE>(0xFF),
            cartridge: None,
            interrupts: InterruptController::new(),
        }
    }

    /// Installs a cartridge on the bus.
    pub fn attach_cartridge(&mut self, cartridge: Cartridge) {
        self.cartridge = Some(cartridge);
    }

    /// Returns the interrupt controller for mutation by the CPU.
    pub fn interrupts(&mut self) -> &mut InterruptController {
        &mut self.interrupts
    }

    /// Reads an unsigned byte.
    #[must_use]
    pub fn read_u8(&self, addr: u32) -> u8 {
        match addr {
            0x0000_0000..=0x0000_3FFF => self.bios[(addr as usize) % BIOS_SIZE],
            0x0200_0000..=0x0203_FFFF => self.wram[(addr as usize - 0x0200_0000) % WRAM_SIZE],
            0x0300_0000..=0x0300_7FFF => self.iwram[(addr as usize - 0x0300_0000) % IWRAM_SIZE],
            0x0400_0000..=0x0400_03FE => self.read_io(addr),
            0x0500_0000..=0x0500_03FF => self.pram[(addr as usize - 0x0500_0000) % PRAM_SIZE],
            0x0600_0000..=0x0601_7FFF => self.vram[(addr as usize - 0x0600_0000) % VRAM_SIZE],
            0x0700_0000..=0x0700_03FF => self.oam[(addr as usize - 0x0700_0000) % OAM_SIZE],
            0x0E00_0000..=0x0E00_FFFF => self.sram[(addr as usize - 0x0E00_0000) % SRAM_SIZE],
            0x0800_0000..=0x09FF_FFFF => {
                if let Some(cart) = &self.cartridge {
                    let len = cart.rom().len();
                    if len == 0 {
                        0xFF
                    } else {
                        let offset = (addr as usize - 0x0800_0000) % len;
                        cart.rom()[offset]
                    }
                } else {
                    0xFF
                }
            }
            _ => 0xFF,
        }
    }

    /// Reads a 16-bit little-endian value (address is aligned on 2 bytes).
    #[must_use]
    pub fn read_u16(&self, addr: u32) -> u16 {
        let lo = self.read_u8(addr);
        let hi = self.read_u8(addr + 1);
        u16::from_le_bytes([lo, hi])
    }

    /// Reads a 32-bit little-endian value (address aligned on 4 bytes).
    ///
    /// # Panics
    /// Panics if the internal conversion from the small loop index to `u32` fails;
    /// this cannot occur in practice because the loop iterates over four bytes only.
    #[must_use]
    pub fn read_u32(&self, addr: u32) -> u32 {
        let mut bytes = [0u8; 4];
        for (offset, byte) in bytes.iter_mut().enumerate() {
            let offset = u32::try_from(offset).expect("offset < 4");
            *byte = self.read_u8(addr + offset);
        }
        u32::from_le_bytes(bytes)
    }

    /// Writes an unsigned byte.
    pub fn write_u8(&mut self, addr: u32, value: u8) {
        match addr {
            0x0200_0000..=0x0203_FFFF => {
                let offset = (addr as usize - 0x0200_0000) % WRAM_SIZE;
                self.wram[offset] = value;
            }
            0x0300_0000..=0x0300_7FFF => {
                let offset = (addr as usize - 0x0300_0000) % IWRAM_SIZE;
                self.iwram[offset] = value;
            }
            0x0400_0000..=0x0400_03FE => self.write_io(addr, value),
            0x0500_0000..=0x0500_03FF => {
                let offset = (addr as usize - 0x0500_0000) % PRAM_SIZE;
                self.pram[offset] = value;
            }
            0x0600_0000..=0x0601_7FFF => {
                let offset = (addr as usize - 0x0600_0000) % VRAM_SIZE;
                self.vram[offset] = value;
            }
            0x0700_0000..=0x0700_03FF => {
                let offset = (addr as usize - 0x0700_0000) % OAM_SIZE;
                self.oam[offset] = value;
            }
            0x0E00_0000..=0x0E00_FFFF => {
                let offset = (addr as usize - 0x0E00_0000) % SRAM_SIZE;
                self.sram[offset] = value;
            }
            _ => {}
        }
    }

    /// Writes a 16-bit little-endian value.
    pub fn write_u16(&mut self, addr: u32, value: u16) {
        let [lo, hi] = value.to_le_bytes();
        self.write_u8(addr, lo);
        self.write_u8(addr + 1, hi);
    }

    /// Writes a 32-bit little-endian value.
    ///
    /// # Panics
    /// Panics if the internal conversion from the small loop index to `u32` fails;
    /// this cannot occur in practice because the loop iterates over four bytes only.
    pub fn write_u32(&mut self, addr: u32, value: u32) {
        for (offset, byte) in value.to_le_bytes().iter().enumerate() {
            let offset = u32::try_from(offset).expect("offset < 4");
            self.write_u8(addr + offset, *byte);
        }
    }

    fn read_io(&self, addr: u32) -> u8 {
        match addr {
            0x0400_0200..=0x0400_0201 => {
                // Interrupt request register.
                let word = self.interrupts.requested().bits();
                if addr & 1 == 0 {
                    (word & 0xFF) as u8
                } else {
                    (word >> 8) as u8
                }
            }
            0x0400_0202..=0x0400_0203 => {
                let word = self.interrupts.enabled().bits();
                if addr & 1 == 0 {
                    (word & 0xFF) as u8
                } else {
                    (word >> 8) as u8
                }
            }
            _ => 0,
        }
    }

    fn write_io(&mut self, addr: u32, value: u8) {
        match addr {
            0x0400_0200..=0x0400_0201 => {
                let mut word = self.interrupts.requested().bits();
                if addr & 1 == 0 {
                    word = (word & 0xFF00) | u16::from(value);
                } else {
                    word = (word & 0x00FF) | (u16::from(value) << 8);
                }
                self.interrupts
                    .acknowledge(InterruptFlags::from_bits_truncate(word));
            }
            0x0400_0202..=0x0400_0203 => {
                let mut word = self.interrupts.enabled().bits();
                if addr & 1 == 0 {
                    word = (word & 0xFF00) | u16::from(value);
                } else {
                    word = (word & 0x00FF) | (u16::from(value) << 8);
                }
                self.interrupts
                    .set_enabled(InterruptFlags::from_bits_truncate(word));
            }
            0x0400_0208 => self.interrupts.set_master_enable((value & 1) != 0),
            _ => {}
        }
    }
}

impl Default for SystemBus {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_read_wram() {
        let mut bus = SystemBus::new();
        bus.write_u32(0x0200_0000, 0xDEADBEEF);
        assert_eq!(bus.read_u32(0x0200_0000), 0xDEADBEEF);
    }

    #[test]
    fn cartridge_read_wraps() {
        let mut bus = SystemBus::new();
        let rom = vec![0xAA, 0xBB, 0xCC, 0xDD];
        let mut image = vec![0u8; 0xC0];
        image.extend(rom.clone());
        // Fill header with basic values and checksum.
        image[0xA0..0xAC].clone_from_slice(b"HELLO WORLD!");
        image[0xAC..0xB0].clone_from_slice(b"GAME");
        image[0xB0..0xB2].clone_from_slice(b"01");
        let sum: u16 = image[0xA0..=0xBC].iter().map(|&b| b as u16).sum();
        let checksum = (0x19u16.wrapping_sub(sum)) as u8;
        image[0xBD] = checksum;
        bus.attach_cartridge(Cartridge::from_bytes(image).unwrap());
        assert_eq!(bus.read_u8(0x0800_00C0), 0xAA);
    }
}
