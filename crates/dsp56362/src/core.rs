//! Core DSP execution state.

use crate::{DspError, MemorySpace, MemorySpaceKind, Registers, Result, Word24};

/// Configurable memory sizes for a DSP instance.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DspConfig {
    /// Program memory size in 24-bit words.
    pub program_words: usize,
    /// X memory size in 24-bit words.
    pub x_words: usize,
    /// Y memory size in 24-bit words.
    pub y_words: usize,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            program_words: 128 * 1024,
            x_words: 64 * 1024,
            y_words: 64 * 1024,
        }
    }
}

/// A single instruction fetch trace.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct InstructionTrace {
    /// Program counter before the instruction executed.
    pub pc: u32,
    /// Raw fetched opcode word.
    pub opcode: Word24,
}

/// Motorola DSP56362 emulator state.
#[derive(Debug, Clone)]
pub struct Dsp56362 {
    registers: Registers,
    program: MemorySpace,
    x: MemorySpace,
    y: MemorySpace,
    halted: bool,
}

impl Dsp56362 {
    /// Creates a DSP instance with the supplied memory sizes.
    #[must_use]
    pub fn new(config: DspConfig) -> Self {
        Self {
            registers: Registers::default(),
            program: MemorySpace::new(MemorySpaceKind::Program, config.program_words),
            x: MemorySpace::new(MemorySpaceKind::X, config.x_words),
            y: MemorySpace::new(MemorySpaceKind::Y, config.y_words),
            halted: false,
        }
    }

    /// Returns immutable register state.
    #[must_use]
    pub const fn registers(&self) -> &Registers {
        &self.registers
    }

    /// Returns mutable register state for board integration and tests.
    pub fn registers_mut(&mut self) -> &mut Registers {
        &mut self.registers
    }

    /// Returns true when the current placeholder decoder has halted.
    #[must_use]
    pub const fn halted(&self) -> bool {
        self.halted
    }

    /// Resets CPU-visible state. Memory contents are preserved.
    pub fn reset(&mut self) {
        self.registers = Registers::default();
        self.halted = false;
    }

    /// Loads program words into P memory.
    pub fn load_program_words(&mut self, start_address: u32, words: &[Word24]) -> Result<()> {
        self.program.load_words(start_address, words)
    }

    /// Loads big-endian packed 24-bit program bytes into P memory.
    pub fn load_program_bytes(&mut self, start_address: u32, bytes: &[u8]) -> Result<()> {
        if bytes.len() % 3 != 0 {
            return Err(DspError::ProgramImageNotWordAligned { len: bytes.len() });
        }

        let words = bytes
            .chunks_exact(3)
            .map(|chunk| Word24::from_be_bytes([chunk[0], chunk[1], chunk[2]]))
            .collect::<Vec<_>>();
        self.load_program_words(start_address, &words)
    }

    /// Fetches and executes one instruction.
    ///
    /// The full DSP56362 decoder is intentionally still open work. For now this
    /// provides a stable stepping surface: fetch the opcode, advance PC, and
    /// treat `0x000000` as a placeholder no-op.
    pub fn step(&mut self) -> Result<InstructionTrace> {
        let pc = self.registers.pc;
        let opcode = self.program.read(pc)?;
        self.registers.pc = pc.wrapping_add(1) & Word24::MASK;
        Ok(InstructionTrace { pc, opcode })
    }

    /// Reads program memory.
    pub fn read_program(&self, address: u32) -> Result<Word24> {
        self.program.read(address)
    }

    /// Reads X memory.
    pub fn read_x(&self, address: u32) -> Result<Word24> {
        self.x.read(address)
    }

    /// Writes X memory.
    pub fn write_x(&mut self, address: u32, value: Word24) -> Result<()> {
        self.x.write(address, value)
    }

    /// Reads Y memory.
    pub fn read_y(&self, address: u32) -> Result<Word24> {
        self.y.read(address)
    }

    /// Writes Y memory.
    pub fn write_y(&mut self, address: u32, value: Word24) -> Result<()> {
        self.y.write(address, value)
    }
}

impl Default for Dsp56362 {
    fn default() -> Self {
        Self::new(DspConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::{Dsp56362, DspConfig};

    #[test]
    fn loads_program_bytes_and_steps() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 4,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_bytes(0, &[0x12, 0x34, 0x56]).unwrap();

        let trace = dsp.step().unwrap();
        assert_eq!(trace.pc, 0);
        assert_eq!(trace.opcode.raw(), 0x0012_3456);
        assert_eq!(dsp.registers().pc, 1);
    }
}
