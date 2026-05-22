//! Fixed-width 24-bit word helpers.

use core::ops::{BitAnd, BitOr, BitXor, Not};

/// A `DSP563xx` 24-bit word stored in the low bits of a `u32`.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Word24(u32);

impl Word24 {
    /// Bit mask for valid 24-bit values.
    pub const MASK: u32 = 0x00ff_ffff;

    /// Creates a word by masking the input to 24 bits.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value & Self::MASK)
    }

    /// Returns the raw 24-bit value in the low bits of a `u32`.
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Creates a word from big-endian firmware bytes.
    #[must_use]
    pub const fn from_be_bytes(bytes: [u8; 3]) -> Self {
        Self::new(((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8) | bytes[2] as u32)
    }

    /// Converts this word to three big-endian bytes.
    #[must_use]
    pub const fn to_be_bytes(self) -> [u8; 3] {
        [
            ((self.0 >> 16) & 0xff) as u8,
            ((self.0 >> 8) & 0xff) as u8,
            (self.0 & 0xff) as u8,
        ]
    }
}

impl From<u32> for Word24 {
    fn from(value: u32) -> Self {
        Self::new(value)
    }
}

impl From<Word24> for u32 {
    fn from(value: Word24) -> Self {
        value.raw()
    }
}

impl BitAnd for Word24 {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self::new(self.0 & rhs.0)
    }
}

impl BitOr for Word24 {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self::new(self.0 | rhs.0)
    }
}

impl BitXor for Word24 {
    type Output = Self;

    fn bitxor(self, rhs: Self) -> Self::Output {
        Self::new(self.0 ^ rhs.0)
    }
}

impl Not for Word24 {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self::new(!self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Word24;

    #[test]
    fn masks_values_to_24_bits() {
        assert_eq!(Word24::new(0xffff_ffff).raw(), 0x00ff_ffff);
    }

    #[test]
    fn round_trips_big_endian_bytes() {
        let word = Word24::from_be_bytes([0x12, 0x34, 0x56]);
        assert_eq!(word.raw(), 0x0012_3456);
        assert_eq!(word.to_be_bytes(), [0x12, 0x34, 0x56]);
    }
}
