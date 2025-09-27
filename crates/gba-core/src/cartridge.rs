//! Game Pak cartridge parsing and metadata helpers.
use std::fmt;
use std::convert::TryFrom;

use thiserror::Error;

/// The fixed-size header located at the start of every Game Pak ROM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartridgeHeader {
    /// Game title as stored in ASCII (12 chars, padded with spaces).
    pub title: String,
    /// Four-character alphanumeric game code.
    pub game_code: String,
    /// Two-character manufacturer code.
    pub maker_code: String,
    /// Indicates whether the cartridge targets the GBA.
    pub unit_code: u8,
    /// Type of backup memory advertised by the header (not authoritative).
    pub device_type: u8,
    /// Header checksum byte.
    pub header_checksum: u8,
    /// Software revision identifier.
    pub version: u8,
}

impl fmt::Display for CartridgeHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (code: {}, maker: {})",
            self.title.trim_end(),
            self.game_code,
            self.maker_code
        )
    }
}

/// Cartridge loading failures.
#[derive(Debug, Error)]
pub enum CartridgeError {
    /// The provided ROM image is too small to contain a valid header.
    #[error("ROM image shorter than expected header ({0} bytes)")]
    ImageTooSmall(usize),
    /// The header checksum is invalid.
    #[error("header checksum mismatch: expected {expected:#04x}, computed {computed:#04x}")]
    InvalidChecksum {
        /// Checksum byte stored in the ROM header.
        expected: u8,
        /// Recomputed checksum from the header region.
        computed: u8,
    },
}

/// Representation of a loaded Game Pak.
#[derive(Debug, Clone)]
pub struct Cartridge {
    rom: Vec<u8>,
    header: CartridgeHeader,
}

impl Cartridge {
    /// Creates a cartridge from the supplied ROM bytes.
    ///
    /// # Errors
    /// Returns a [`CartridgeError`] when the provided data cannot be parsed as a
    /// valid Game Pak image.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, CartridgeError> {
        if bytes.len() < 0xC0 {
            return Err(CartridgeError::ImageTooSmall(bytes.len()));
        }
        let header = Self::parse_header(&bytes)?;
        Ok(Self { rom: bytes, header })
    }

    /// Provides read-only access to the raw ROM data.
    #[must_use]
    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    /// Returns the parsed cartridge header.
    #[must_use]
    pub fn header(&self) -> &CartridgeHeader {
        &self.header
    }

    /// Performs an aligned 32-bit little-endian read from the ROM space.
    #[must_use]
    pub fn read_word(&self, addr: usize) -> u32 {
        let mut word = 0u32;
        for i in 0..4 {
            let byte = self.rom.get(addr + i).copied().unwrap_or(0);
            word |= u32::from(byte) << (i * 8);
        }
        word
    }

    fn parse_header(rom: &[u8]) -> Result<CartridgeHeader, CartridgeError> {
        let title = rom[0xA0..0xAC]
            .iter()
            .map(|&b| b as char)
            .collect::<String>();
        let game_code = rom[0xAC..0xB0]
            .iter()
            .map(|&b| b as char)
            .collect::<String>();
        let maker_code = rom[0xB0..0xB2]
            .iter()
            .map(|&b| b as char)
            .collect::<String>();
        let unit_code = rom[0xB2];
        let device_type = rom[0xB3];
        let version = rom[0xBC];
        let expected = rom[0xBD];

        let checksum_region = &rom[0xA0..=0xBC];
        let sum: u16 = checksum_region.iter().map(|&b| u16::from(b)).sum();
        let computed = u8::try_from(0x19u16.wrapping_sub(sum) & 0x00FF)
            .expect("checksum fits in u8");
        if computed != expected {
            return Err(CartridgeError::InvalidChecksum { expected, computed });
        }

        Ok(CartridgeHeader {
            title,
            game_code,
            maker_code,
            unit_code,
            device_type,
            header_checksum: expected,
            version,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_test_rom() -> Vec<u8> {
        let mut rom = vec![0u8; 0x200];
        rom[0xA0..0xAC].clone_from_slice(b"TEST GAME   ");
        rom[0xAC..0xB0].clone_from_slice(b"ABCD");
        rom[0xB0..0xB2].clone_from_slice(b"01");
        rom[0xB2] = 0x00; // GBA
        rom[0xB3] = 0x80; // Flash
        rom[0xBC] = 0x00; // Version
        let sum: u16 = rom[0xA0..=0xBC].iter().map(|&b| b as u16).sum();
        let checksum = (0x19u16.wrapping_sub(sum)) as u8;
        rom[0xBD] = checksum;
        rom
    }

    #[test]
    fn parses_header() {
        let rom = build_test_rom();
        let cartridge = Cartridge::from_bytes(rom).unwrap();
        let header = cartridge.header();
        assert_eq!(header.title.trim(), "TEST GAME");
        assert_eq!(header.game_code, "ABCD");
        assert_eq!(header.maker_code, "01");
    }

    #[test]
    fn detects_bad_checksum() {
        let mut rom = build_test_rom();
        rom[0xBD] ^= 0xFF;
        let err = Cartridge::from_bytes(rom).unwrap_err();
        matches!(err, CartridgeError::InvalidChecksum { .. });
    }
}
