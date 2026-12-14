//! Loading ROM files and checking their header before handing them to the core.
//!
//! The `gameboy` crate panics on malformed ROMs, so everything it would choke
//! on is rejected here with a descriptive error instead.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The cartridge header ends right before this offset.
const HEADER_END: usize = 0x150;
const TITLE_RANGE: std::ops::Range<usize> = 0x134..0x144;
const CARTRIDGE_TYPE: usize = 0x147;
const CHECKSUM_RANGE: std::ops::Range<usize> = 0x134..0x14D;
const HEADER_CHECKSUM: usize = 0x14D;

/// A ROM image whose header has been validated.
#[derive(Debug, Clone)]
pub struct Rom {
    data: Vec<u8>,
    path: PathBuf,
}

/// Reasons a ROM cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum RomError {
    #[error("failed to read {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("the file is too small to be a ROM ({len} bytes; at least {HEADER_END} expected)")]
    TooSmall { len: usize },

    #[error("the header checksum does not match (stored {stored:#04x}, computed {computed:#04x})")]
    BadChecksum { stored: u8, computed: u8 },

    #[error("cartridge type {0:#04x} is not supported by the emulator core")]
    UnsupportedCartridge(u8),
}

impl Rom {
    /// Reads and validates the ROM at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or is not a usable ROM.
    pub fn load(path: impl Into<PathBuf>) -> Result<Self, RomError> {
        let path = path.into();
        let data = fs::read(&path).map_err(|source| RomError::Io {
            path: path.clone(),
            source,
        })?;
        Self::from_bytes(data, path)
    }

    /// Validates an in-memory ROM. `path` is used to locate the save file.
    ///
    /// # Errors
    ///
    /// Returns an error if the data is not a usable ROM.
    pub fn from_bytes(data: Vec<u8>, path: impl Into<PathBuf>) -> Result<Self, RomError> {
        validate(&data)?;
        Ok(Self {
            data,
            path: path.into(),
        })
    }

    /// The game title stored in the header, with padding removed.
    #[must_use]
    pub fn title(&self) -> String {
        self.data[TITLE_RANGE]
            .iter()
            .take_while(|&&byte| byte != 0)
            .filter(|byte| byte.is_ascii_graphic() || **byte == b' ')
            .map(|&byte| char::from(byte))
            .collect::<String>()
            .trim()
            .to_owned()
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn into_parts(self) -> (Vec<u8>, PathBuf) {
        (self.data, self.path)
    }
}

fn validate(data: &[u8]) -> Result<(), RomError> {
    if data.len() < HEADER_END {
        return Err(RomError::TooSmall { len: data.len() });
    }

    let stored = data[HEADER_CHECKSUM];
    let computed = header_checksum(data);
    if stored != computed {
        return Err(RomError::BadChecksum { stored, computed });
    }

    let cartridge = data[CARTRIDGE_TYPE];
    if !is_supported_cartridge(cartridge) {
        return Err(RomError::UnsupportedCartridge(cartridge));
    }
    Ok(())
}

fn header_checksum(data: &[u8]) -> u8 {
    data[CHECKSUM_RANGE]
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_sub(byte).wrapping_sub(1))
}

/// Cartridge types the core has a memory bank controller for
/// (ROM only, MBC1, MBC2, MBC3 and MBC5 variants).
fn is_supported_cartridge(cartridge: u8) -> bool {
    matches!(cartridge, 0x00..=0x03 | 0x05..=0x06 | 0x0F..=0x13 | 0x19..=0x1E)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_rom;

    #[test]
    fn accepts_valid_rom() {
        let rom = Rom::from_bytes(test_rom::build(), "test.gb").unwrap();
        assert_eq!(rom.title(), "TESTROM");
        assert_eq!(rom.path(), Path::new("test.gb"));
    }

    #[test]
    fn rejects_short_rom() {
        let error = Rom::from_bytes(vec![0; 0x100], "short.gb").unwrap_err();
        assert!(matches!(error, RomError::TooSmall { len: 0x100 }));
    }

    #[test]
    fn rejects_bad_checksum() {
        let mut data = test_rom::build();
        data[HEADER_CHECKSUM] = data[HEADER_CHECKSUM].wrapping_add(1);
        let error = Rom::from_bytes(data, "bad.gb").unwrap_err();
        assert!(matches!(error, RomError::BadChecksum { .. }));
    }

    #[test]
    fn rejects_unsupported_cartridge() {
        let mut data = test_rom::build();
        data[CARTRIDGE_TYPE] = 0xFC; // Pocket Camera
        test_rom::fix_header_checksum(&mut data);
        let error = Rom::from_bytes(data, "camera.gb").unwrap_err();
        assert!(matches!(error, RomError::UnsupportedCartridge(0xFC)));
    }

    #[test]
    fn reports_missing_file() {
        let error = Rom::load("/nonexistent/rom.gb").unwrap_err();
        assert!(matches!(error, RomError::Io { .. }));
    }
}
