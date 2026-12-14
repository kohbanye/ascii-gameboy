use std::fs;
use std::io;
use std::ops::Range;
use std::path::PathBuf;

const HEADER_LEN: usize = 0x150;
const TITLE: Range<usize> = 0x134..0x144;
const CARTRIDGE_TYPE: usize = 0x147;
const CHECKSUMMED_HEADER: Range<usize> = 0x134..0x14D;
const HEADER_CHECKSUM: usize = 0x14D;

#[derive(Debug, Clone)]
pub struct Rom {
    data: Vec<u8>,
    path: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum RomError {
    #[error("failed to read {}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("the file is too small to be a ROM ({len} bytes; at least {HEADER_LEN} expected)")]
    TooSmall { len: usize },

    #[error("the header checksum does not match (stored {stored:#04x}, computed {computed:#04x})")]
    BadChecksum { stored: u8, computed: u8 },

    #[error("cartridge type {0:#04x} is not supported by the emulator core")]
    UnsupportedCartridge(u8),
}

impl Rom {
    pub fn load(path: impl Into<PathBuf>) -> Result<Self, RomError> {
        let path = path.into();
        let data = fs::read(&path).map_err(|source| RomError::Io {
            path: path.clone(),
            source,
        })?;
        Self::from_bytes(data, path)
    }

    pub fn from_bytes(data: Vec<u8>, path: impl Into<PathBuf>) -> Result<Self, RomError> {
        validate(&data)?;
        Ok(Self {
            data,
            path: path.into(),
        })
    }

    pub fn title(&self) -> String {
        self.data[TITLE]
            .iter()
            .take_while(|&&byte| byte != 0)
            .filter(|byte| byte.is_ascii_graphic() || **byte == b' ')
            .map(|&byte| char::from(byte))
            .collect::<String>()
            .trim()
            .to_owned()
    }

    pub fn into_parts(self) -> (Vec<u8>, PathBuf) {
        (self.data, self.path)
    }
}

fn validate(data: &[u8]) -> Result<(), RomError> {
    if data.len() < HEADER_LEN {
        return Err(RomError::TooSmall { len: data.len() });
    }

    let stored = data[HEADER_CHECKSUM];
    let computed = header_checksum(data);
    if stored != computed {
        return Err(RomError::BadChecksum { stored, computed });
    }

    let cartridge = data[CARTRIDGE_TYPE];
    if !core_has_controller_for(cartridge) {
        return Err(RomError::UnsupportedCartridge(cartridge));
    }
    Ok(())
}

fn header_checksum(data: &[u8]) -> u8 {
    data[CHECKSUMMED_HEADER]
        .iter()
        .fold(0u8, |acc, &byte| acc.wrapping_sub(byte).wrapping_sub(1))
}

fn core_has_controller_for(cartridge: u8) -> bool {
    const ROM_ONLY: u8 = 0x00;
    const MBC1: std::ops::RangeInclusive<u8> = 0x01..=0x03;
    const MBC2: std::ops::RangeInclusive<u8> = 0x05..=0x06;
    const MBC3: std::ops::RangeInclusive<u8> = 0x0F..=0x13;
    const MBC5: std::ops::RangeInclusive<u8> = 0x19..=0x1E;
    cartridge == ROM_ONLY
        || [MBC1, MBC2, MBC3, MBC5]
            .iter()
            .any(|range| range.contains(&cartridge))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_rom;

    #[test]
    fn accepts_valid_rom() {
        let rom = Rom::from_bytes(
            test_rom::build_stripes_inverted_while_a_is_held(),
            "test.gb",
        )
        .unwrap();
        assert_eq!(rom.title(), "TESTROM");
    }

    #[test]
    fn rejects_short_rom() {
        let error = Rom::from_bytes(vec![0; 0x100], "short.gb").unwrap_err();
        assert!(matches!(error, RomError::TooSmall { len: 0x100 }));
    }

    #[test]
    fn rejects_bad_checksum() {
        let mut data = test_rom::build_stripes_inverted_while_a_is_held();
        data[HEADER_CHECKSUM] = data[HEADER_CHECKSUM].wrapping_add(1);
        let error = Rom::from_bytes(data, "bad.gb").unwrap_err();
        assert!(matches!(error, RomError::BadChecksum { .. }));
    }

    const POCKET_CAMERA: u8 = 0xFC;

    #[test]
    fn rejects_unsupported_cartridge() {
        let mut data = test_rom::build_stripes_inverted_while_a_is_held();
        data[CARTRIDGE_TYPE] = POCKET_CAMERA;
        test_rom::fix_header_checksum(&mut data);
        let error = Rom::from_bytes(data, "camera.gb").unwrap_err();
        assert!(matches!(
            error,
            RomError::UnsupportedCartridge(POCKET_CAMERA)
        ));
    }

    #[test]
    fn reports_missing_file() {
        let error = Rom::load("/nonexistent/rom.gb").unwrap_err();
        assert!(matches!(error, RomError::Io { .. }));
    }
}
