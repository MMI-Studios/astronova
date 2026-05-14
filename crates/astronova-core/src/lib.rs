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
        if self.bytes.len() % 3 != 0 {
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
}

impl SupernovaEngine {
    /// Builds an engine from user-provided firmware.
    ///
    /// Packed 24-bit program images are loaded directly into DSP program memory.
    /// Byte-wide EPROM dumps, such as the 1 MiB Supernova II ROMs, are retained
    /// as external boot ROM images until the board-level boot mapper is modeled.
    pub fn from_firmware(firmware: &FirmwareImage) -> DspResult<Self> {
        let mut dsp = Dsp56362::new(DspConfig::default());
        let firmware_mapping = if firmware.bytes().len() % 3 == 0 {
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
}
