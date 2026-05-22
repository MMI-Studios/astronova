//! Supernova II machine integration layer.
//!
//! This crate loads user-supplied firmware and wires it into the product-neutral
//! DSP56362 emulator. Hardware peripherals, voice allocation, MIDI, and audio
//! routing should be modeled here instead of inside the DSP crate.

use std::{fs, path::Path};

use dsp56362::{Dsp56362, DspConfig, InstructionTrace, Result as DspResult, Word24};

/// How a firmware image was mapped into the emulated machine.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum FirmwareMapping {
    /// Bytes were packed big-endian 24-bit words and loaded directly into P memory.
    PackedProgramWords,
    /// Bytes matched the DSP56362 byte-wide EPROM bootstrap stream format.
    ByteWideBootstrap,
    /// Bytes were retained as an external boot ROM image.
    ExternalBootRom,
}

/// User-provided firmware image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwareImage {
    bytes: Vec<u8>,
}

impl FirmwareImage {
    /// Loads a firmware image from disk.
    ///
    /// The project intentionally does not ship ROM data. Callers must point this
    /// at their own legally obtained firmware image.
    pub fn from_path(path: impl AsRef<Path>) -> std::io::Result<Self> {
        fs::read(path).map(Self::from_bytes)
    }

    /// Creates an image from bytes already owned by the caller.
    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// Returns the original firmware bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Converts packed big-endian 24-bit firmware words.
    pub fn program_words(&self) -> DspResult<Vec<Word24>> {
        if !self.bytes.len().is_multiple_of(3) {
            return Err(dsp56362::DspError::ProgramImageNotWordAligned {
                len: self.bytes.len(),
            });
        }

        Ok(self
            .bytes
            .chunks_exact(3)
            .map(|chunk| Word24::from_be_bytes([chunk[0], chunk[1], chunk[2]]))
            .collect())
    }
}

/// Runtime state for the Supernova II emulation.
#[derive(Debug, Clone)]
pub struct SupernovaEngine {
    dsp: Dsp56362,
    firmware_size: usize,
    firmware_mapping: FirmwareMapping,
    boot_start_address: Option<u32>,
    boot_word_count: Option<u32>,
    boot_consumed_bytes: Option<usize>,
}

impl SupernovaEngine {
    /// Builds an engine from user-provided firmware.
    ///
    /// Packed 24-bit program images are loaded directly into DSP program memory.
    /// Byte-wide EPROM dumps, such as the 1 MiB Supernova II ROMs, are retained
    /// as external boot ROM images until the board-level boot mapper is modeled.
    pub fn from_firmware(firmware: &FirmwareImage) -> DspResult<Self> {
        if let Some(boot_image) = ByteWideBootstrapImage::parse(firmware.bytes()) {
            let mut dsp = Dsp56362::new(DspConfig {
                program_words: boot_image.required_program_words(),
                ..DspConfig::default()
            });
            dsp.load_program_words(boot_image.start_address, &boot_image.words)?;
            dsp.reset();
            dsp.registers_mut().pc = boot_image.start_address;
            return Ok(Self {
                dsp,
                firmware_size: firmware.bytes().len(),
                firmware_mapping: FirmwareMapping::ByteWideBootstrap,
                boot_start_address: Some(boot_image.start_address),
                boot_word_count: Some(boot_image.word_count),
                boot_consumed_bytes: Some(boot_image.consumed_len),
            });
        }

        let mut dsp = Dsp56362::new(DspConfig::default());
        let firmware_mapping = if firmware.bytes().len().is_multiple_of(3) {
            dsp.load_program_bytes(0, firmware.bytes())?;
            FirmwareMapping::PackedProgramWords
        } else {
            FirmwareMapping::ExternalBootRom
        };
        dsp.reset();
        Ok(Self {
            dsp,
            firmware_size: firmware.bytes().len(),
            firmware_mapping,
            boot_start_address: None,
            boot_word_count: None,
            boot_consumed_bytes: None,
        })
    }

    /// Returns the loaded firmware size in bytes.
    #[must_use]
    pub const fn firmware_size(&self) -> usize {
        self.firmware_size
    }

    /// Returns how the firmware image was interpreted.
    #[must_use]
    pub const fn firmware_mapping(&self) -> FirmwareMapping {
        self.firmware_mapping
    }

    /// Returns the bootstrap start address when a byte-wide boot stream loaded.
    #[must_use]
    pub const fn boot_start_address(&self) -> Option<u32> {
        self.boot_start_address
    }

    /// Returns the number of program words loaded by a byte-wide boot stream.
    #[must_use]
    pub const fn boot_word_count(&self) -> Option<u32> {
        self.boot_word_count
    }

    /// Returns how many firmware bytes were consumed by the bootstrap stream.
    #[must_use]
    pub const fn boot_consumed_bytes(&self) -> Option<usize> {
        self.boot_consumed_bytes
    }

    /// Returns bytes left after the bootstrap stream, when one was detected.
    #[must_use]
    pub const fn boot_trailing_bytes(&self) -> Option<usize> {
        match self.boot_consumed_bytes {
            Some(consumed) => Some(self.firmware_size.saturating_sub(consumed)),
            None => None,
        }
    }

    /// Returns immutable access to the DSP.
    #[must_use]
    pub const fn dsp(&self) -> &Dsp56362 {
        &self.dsp
    }

    /// Returns mutable access to the DSP for debugger and host integration.
    pub fn dsp_mut(&mut self) -> &mut Dsp56362 {
        &mut self.dsp
    }

    /// Executes one DSP instruction.
    pub fn step_instruction(&mut self) -> DspResult<InstructionTrace> {
        self.dsp.step()
    }

    /// Placeholder audio render path.
    ///
    /// Real output requires the DSP instruction set and Supernova II peripheral
    /// model. Until then, keep host targets linked against a stable API.
    pub fn render_silence(&mut self, left: &mut [f32], right: &mut [f32]) {
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample = 0.0;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ByteWideBootstrapImage {
    word_count: u32,
    start_address: u32,
    consumed_len: usize,
    words: Vec<Word24>,
}

impl ByteWideBootstrapImage {
    fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 6 {
            return None;
        }

        let word_count = read_bootstrap_word(&bytes[0..3]);
        let start_address = read_bootstrap_word(&bytes[3..6]);
        let word_count_usize = usize::try_from(word_count).ok()?;
        let payload_len = word_count_usize.checked_mul(3)?;
        let expected_len = 6usize.checked_add(payload_len)?;
        if word_count == 0 || expected_len > bytes.len() {
            return None;
        }

        let words = bytes[6..expected_len]
            .chunks_exact(3)
            .map(|chunk| Word24::new(read_bootstrap_word(chunk)))
            .collect();

        Some(Self {
            word_count,
            start_address,
            consumed_len: expected_len,
            words,
        })
    }

    fn required_program_words(&self) -> usize {
        let default_program_words = u32::try_from(DspConfig::default().program_words)
            .unwrap_or(self.start_address.saturating_add(self.word_count));
        let end = self
            .start_address
            .saturating_add(self.word_count)
            .max(default_program_words);
        usize::try_from(end).unwrap_or(DspConfig::default().program_words)
    }
}

fn read_bootstrap_word(bytes: &[u8]) -> u32 {
    u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16)
}

#[cfg(test)]
mod tests {
    use super::{FirmwareImage, FirmwareMapping, SupernovaEngine};

    #[test]
    fn creates_engine_from_word_aligned_firmware() {
        let firmware = FirmwareImage::from_bytes(vec![0x00, 0x00, 0x00]);
        let engine = SupernovaEngine::from_firmware(&firmware).unwrap();
        assert_eq!(engine.firmware_size(), 3);
        assert_eq!(
            engine.firmware_mapping(),
            FirmwareMapping::PackedProgramWords
        );
        assert_eq!(engine.dsp().registers().pc, 0);
    }

    #[test]
    fn keeps_byte_wide_eprom_as_external_boot_rom() {
        let firmware = FirmwareImage::from_bytes(vec![0; 4]);
        let engine = SupernovaEngine::from_firmware(&firmware).unwrap();
        assert_eq!(engine.firmware_mapping(), FirmwareMapping::ExternalBootRom);
    }

    #[test]
    fn maps_byte_wide_bootstrap_stream() {
        let firmware = FirmwareImage::from_bytes(vec![
            0x02, 0x00, 0x00, // two words
            0x14, 0x00, 0x00, // start P:$14
            0x56, 0x34, 0x12, // word 0x123456
            0xef, 0xcd, 0xab, // word 0xabcdef
        ]);

        let engine = SupernovaEngine::from_firmware(&firmware).unwrap();

        assert_eq!(
            engine.firmware_mapping(),
            FirmwareMapping::ByteWideBootstrap
        );
        assert_eq!(engine.boot_start_address(), Some(0x14));
        assert_eq!(engine.boot_word_count(), Some(2));
        assert_eq!(engine.boot_consumed_bytes(), Some(12));
        assert_eq!(engine.boot_trailing_bytes(), Some(0));
        assert_eq!(engine.dsp().registers().pc, 0x14);
        assert_eq!(engine.dsp().read_program(0x14).unwrap().raw(), 0x12_34_56);
        assert_eq!(engine.dsp().read_program(0x15).unwrap().raw(), 0xab_cd_ef);
    }

    #[test]
    fn reports_bytes_after_bootstrap_stream() {
        let firmware = FirmwareImage::from_bytes(vec![
            0x01, 0x00, 0x00, // one word
            0x14, 0x00, 0x00, // start P:$14
            0x56, 0x34, 0x12, // word 0x123456
            0xaa, 0xbb, // data retained after the boot stream
        ]);

        let engine = SupernovaEngine::from_firmware(&firmware).unwrap();

        assert_eq!(
            engine.firmware_mapping(),
            FirmwareMapping::ByteWideBootstrap
        );
        assert_eq!(engine.boot_consumed_bytes(), Some(9));
        assert_eq!(engine.boot_trailing_bytes(), Some(2));
    }
}
