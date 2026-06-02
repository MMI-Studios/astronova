//! DSP memory spaces.

use crate::{DspError, Result, Word24};

/// Named Harvard memory spaces exposed by the DSP core.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum MemorySpaceKind {
    /// Program memory.
    Program,
    /// X data memory.
    X,
    /// Y data memory.
    Y,
}

impl MemorySpaceKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Program => "program",
            Self::X => "x",
            Self::Y => "y",
        }
    }
}

/// A word-addressed DSP memory space.
#[derive(Debug, Clone)]
pub struct MemorySpace {
    kind: MemorySpaceKind,
    words: Vec<Word24>,
}

impl MemorySpace {
    /// Creates a zero-initialized memory space.
    #[must_use]
    pub fn new(kind: MemorySpaceKind, len_words: usize) -> Self {
        Self {
            kind,
            words: vec![Word24::default(); len_words],
        }
    }

    /// Returns the number of addressable words.
    #[must_use]
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Returns true if the memory space contains no words.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Reads a word.
    pub fn read(&self, address: u32) -> Result<Word24> {
        self.words
            .get(address as usize)
            .copied()
            .ok_or(DspError::AddressOutOfRange {
                space: self.kind.label(),
                address,
                len: self.words.len(),
            })
    }

    /// Writes a word.
    pub fn write(&mut self, address: u32, value: Word24) -> Result<()> {
        let len = self.words.len();
        let slot = self
            .words
            .get_mut(address as usize)
            .ok_or(DspError::AddressOutOfRange {
                space: self.kind.label(),
                address,
                len,
            })?;
        *slot = value;
        Ok(())
    }

    /// Loads words starting at a word address.
    pub fn load_words(&mut self, start_address: u32, words: &[Word24]) -> Result<()> {
        for (offset, word) in words.iter().copied().enumerate() {
            self.write(start_address + offset as u32, word)?;
        }
        Ok(())
    }

    /// Replaces every word with zero.
    pub fn clear(&mut self) {
        self.words.fill(Word24::default());
    }
}

#[cfg(test)]
mod tests {
    use super::{MemorySpace, MemorySpaceKind};
    use crate::Word24;

    #[test]
    fn reads_and_writes_words() {
        let mut memory = MemorySpace::new(MemorySpaceKind::X, 2);
        memory.write(1, Word24::new(0x00ab_cdef)).unwrap();
        assert_eq!(memory.read(1).unwrap().raw(), 0x00ab_cdef);
    }

    #[test]
    fn rejects_out_of_range_access() {
        let memory = MemorySpace::new(MemorySpaceKind::Y, 1);
        assert!(memory.read(1).is_err());
    }

    #[test]
    fn clears_words() {
        let mut memory = MemorySpace::new(MemorySpaceKind::Program, 2);
        memory.write(1, Word24::new(0x12_34_56)).unwrap();

        memory.clear();

        assert_eq!(memory.read(1).unwrap(), Word24::default());
    }
}
