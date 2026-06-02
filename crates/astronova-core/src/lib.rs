//! Supernova II machine integration layer.
//!
//! This crate loads user-supplied firmware and wires it into the product-neutral
//! DSP56362 emulator. Hardware peripherals, voice allocation, MIDI, and audio
//! routing should be modeled here instead of inside the DSP crate.

use std::{fs, path::Path};

use dsp56362::{Dsp56362, DspConfig, InstructionTrace, Result as DspResult, Word24};

/// Summary of the best Supernova-specific DSP load-stream candidate.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct SupernovaDspLoadCandidate {
    /// Source byte offset where the candidate stream begins.
    pub byte_offset: usize,
    /// Source byte offset immediately after the candidate stream.
    pub end_byte_offset: usize,
    /// Number of command blocks parsed from the candidate.
    pub block_count: usize,
    /// Total data words declared by the candidate.
    pub data_word_count: u32,
    /// Heuristic confidence score.
    pub score: u32,
    /// Number of reconstructed memory writes.
    pub extracted_write_count: usize,
    /// Number of reconstructed data words.
    pub extracted_word_count: usize,
    /// Optional jump/start entry point.
    pub entry_point: Option<u32>,
}

/// How a firmware image was mapped into the emulated machine.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum FirmwareMapping {
    /// Bytes were packed big-endian 24-bit words and loaded directly into P memory.
    PackedProgramWords,
    /// Bytes matched the DSP56362 byte-wide EPROM bootstrap stream format.
    ByteWideBootstrap,
    /// Bytes look like a full Supernova II OS EPROM image.
    SupernovaOsImage,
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
    supernova_dsp_load_candidate: Option<SupernovaDspLoadCandidate>,
    supernova_dsp_load_image: Option<astronova_supernova::DspLoadImage>,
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
                supernova_dsp_load_candidate: None,
                supernova_dsp_load_image: None,
            });
        }

        let mut dsp = Dsp56362::new(DspConfig::default());
        let firmware_mapping = if looks_like_supernova_os_image(firmware.bytes()) {
            FirmwareMapping::SupernovaOsImage
        } else if firmware.bytes().len().is_multiple_of(3) {
            dsp.load_program_bytes(0, firmware.bytes())?;
            FirmwareMapping::PackedProgramWords
        } else {
            FirmwareMapping::ExternalBootRom
        };
        let (supernova_dsp_load_candidate, supernova_dsp_load_image) =
            if firmware_mapping == FirmwareMapping::SupernovaOsImage {
                best_supernova_dsp_load_candidate(firmware.bytes())
            } else {
                (None, None)
            };
        dsp.reset();
        Ok(Self {
            dsp,
            firmware_size: firmware.bytes().len(),
            firmware_mapping,
            boot_start_address: None,
            boot_word_count: None,
            boot_consumed_bytes: None,
            supernova_dsp_load_candidate,
            supernova_dsp_load_image,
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

    /// Returns the best Supernova DSP load-stream candidate, if one was found.
    #[must_use]
    pub const fn supernova_dsp_load_candidate(&self) -> Option<SupernovaDspLoadCandidate> {
        self.supernova_dsp_load_candidate
    }

    /// Applies the best Supernova DSP load candidate into DSP memory for analysis.
    ///
    /// This is intentionally opt-in because the command stream shape is still a
    /// candidate, not a confirmed board boot sequence.
    pub fn load_supernova_dsp_candidate_for_analysis(
        &mut self,
    ) -> DspResult<Option<SupernovaDspLoadCandidate>> {
        let Some(image) = self.supernova_dsp_load_image.clone() else {
            return Ok(None);
        };

        for write in &image.writes {
            let words = write
                .words
                .iter()
                .copied()
                .map(Word24::new)
                .collect::<Vec<_>>();
            match write.space {
                astronova_supernova::DspMemorySpace::Program => {
                    self.dsp.load_program_words(write.address, &words)?;
                }
                astronova_supernova::DspMemorySpace::X => {
                    for (offset, word) in words.iter().copied().enumerate() {
                        self.dsp
                            .write_x(write.address + offset_to_u32(offset), word)?;
                    }
                }
                astronova_supernova::DspMemorySpace::Y => {
                    for (offset, word) in words.iter().copied().enumerate() {
                        self.dsp
                            .write_y(write.address + offset_to_u32(offset), word)?;
                    }
                }
                astronova_supernova::DspMemorySpace::PackedXY => {
                    return Err(dsp56362::DspError::UnsupportedMemorySpace {
                        operation: "Supernova DSP load",
                        space: "packed X/Y",
                    });
                }
                astronova_supernova::DspMemorySpace::Jump => {}
            }
        }

        self.dsp.reset();
        if let Some(entry_point) = image.entry_point {
            self.dsp.registers_mut().pc = entry_point;
        }
        Ok(self.supernova_dsp_load_candidate)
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
        if looks_like_supernova_os_image(bytes) {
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

fn looks_like_supernova_os_image(bytes: &[u8]) -> bool {
    const MIN_OS_IMAGE_BYTES: usize = 512 * 1024;
    bytes.len() >= MIN_OS_IMAGE_BYTES
        && bytes
            .windows(b"NOVATION".len())
            .any(|window| window == b"NOVATION")
}

fn best_supernova_dsp_load_candidate(
    bytes: &[u8],
) -> (
    Option<SupernovaDspLoadCandidate>,
    Option<astronova_supernova::DspLoadImage>,
) {
    let candidate = astronova_supernova::scan_dsp_load_candidates(bytes, 1)
        .into_iter()
        .next();
    let Some(candidate) = candidate else {
        return (None, None);
    };
    let image = astronova_supernova::extract_candidate_image(bytes, &candidate);
    let Some(image) = image else {
        return (None, None);
    };

    let summary = SupernovaDspLoadCandidate {
        byte_offset: candidate.byte_offset,
        end_byte_offset: candidate.end_byte_offset(),
        block_count: candidate.block_count,
        data_word_count: candidate.data_word_count,
        score: candidate.score,
        extracted_write_count: image.writes.len(),
        extracted_word_count: image.data_word_count(),
        entry_point: image.entry_point,
    };
    (Some(summary), Some(image))
}

fn offset_to_u32(offset: usize) -> u32 {
    u32::try_from(offset).unwrap_or(u32::MAX)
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

    #[test]
    fn keeps_large_novation_os_image_out_of_direct_dsp_loading() {
        let mut bytes = vec![0; 512 * 1024];
        bytes[0..6].copy_from_slice(&[
            0x00, 0x00, 0x02, // mode-1-looking word count if read LSB first
            0x14, 0x00, 0x00, // mode-1-looking start address if read LSB first
        ]);
        bytes[0x110..0x118].copy_from_slice(b"NOVATION");

        let engine = SupernovaEngine::from_firmware(&FirmwareImage::from_bytes(bytes)).unwrap();

        assert_eq!(engine.firmware_mapping(), FirmwareMapping::SupernovaOsImage);
        assert_eq!(engine.boot_start_address(), None);
    }

    #[test]
    fn reports_best_supernova_dsp_load_candidate() {
        let mut bytes = vec![0; 512 * 1024];
        bytes[0x110..0x118].copy_from_slice(b"NOVATION");
        let stream = [
            0, 0, 0, // write P
            0, 1, 0, // P:$100
            0, 0, 8, // eight words
            0x12, 0x34, 0x56, 0xab, 0xcd, 0xef, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6,
            6, 0, 0, 4, // jump
            0, 1, 0, // entry P:$100
        ];
        bytes[0x2000..0x2000 + stream.len()].copy_from_slice(&stream);

        let engine = SupernovaEngine::from_firmware(&FirmwareImage::from_bytes(bytes)).unwrap();
        let candidate = engine.supernova_dsp_load_candidate().unwrap();

        assert_eq!(candidate.byte_offset, 0x2000);
        assert_eq!(candidate.block_count, 2);
        assert_eq!(candidate.extracted_write_count, 1);
        assert_eq!(candidate.entry_point, Some(0x100));
    }

    #[test]
    fn can_apply_supernova_dsp_load_candidate_for_analysis() {
        let mut bytes = vec![0; 512 * 1024];
        bytes[0x110..0x118].copy_from_slice(b"NOVATION");
        let stream = [
            0, 0, 0, // write P
            0, 1, 0, // P:$100
            0, 0, 8, // eight words
            0, 0, 0, 0, 0, 0x0c, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 0, 0,
            4, // jump
            0, 1, 0, // entry P:$100
        ];
        bytes[0x2000..0x2000 + stream.len()].copy_from_slice(&stream);
        let mut engine = SupernovaEngine::from_firmware(&FirmwareImage::from_bytes(bytes)).unwrap();

        let candidate = engine.load_supernova_dsp_candidate_for_analysis().unwrap();

        assert!(candidate.is_some());
        assert_eq!(engine.dsp().registers().pc, 0x100);
        assert_eq!(engine.dsp().read_program(0x100).unwrap().raw(), 0x0000_0000);
        assert_eq!(engine.dsp().read_program(0x101).unwrap().raw(), 0x0000_000c);
    }

    #[test]
    fn rejects_packed_xy_analysis_loads_until_unpacking_is_implemented() {
        let mut engine = SupernovaEngine {
            dsp: dsp56362::Dsp56362::default(),
            firmware_size: 0,
            firmware_mapping: FirmwareMapping::SupernovaOsImage,
            boot_start_address: None,
            boot_word_count: None,
            boot_consumed_bytes: None,
            supernova_dsp_load_candidate: None,
            supernova_dsp_load_image: Some(astronova_supernova::DspLoadImage {
                writes: vec![astronova_supernova::DspMemoryWrite {
                    space: astronova_supernova::DspMemorySpace::PackedXY,
                    address: 0,
                    words: vec![0x12_34_56],
                }],
                entry_point: None,
            }),
        };

        let error = engine
            .load_supernova_dsp_candidate_for_analysis()
            .unwrap_err();

        assert_eq!(
            error,
            dsp56362::DspError::UnsupportedMemorySpace {
                operation: "Supernova DSP load",
                space: "packed X/Y",
            }
        );
        assert_eq!(engine.dsp().read_y(0).unwrap().raw(), 0);
    }
}
