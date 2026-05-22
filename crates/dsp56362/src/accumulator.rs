//! DSP accumulator scaffolding.

/// Bit width used by `DSP563xx` accumulators.
pub const ACCUMULATOR_BITS: u32 = 56;

const ACCUMULATOR_MASK: i64 = (1_i64 << ACCUMULATOR_BITS) - 1;
const ACCUMULATOR_SIGN_BIT: i64 = 1_i64 << (ACCUMULATOR_BITS - 1);

/// A sign-extended 56-bit DSP accumulator value.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct Accumulator {
    raw: i64,
}

impl Accumulator {
    /// Creates an accumulator by truncating and sign-extending to 56 bits.
    #[must_use]
    pub const fn new(value: i64) -> Self {
        let masked = value & ACCUMULATOR_MASK;
        let raw = if masked & ACCUMULATOR_SIGN_BIT != 0 {
            masked | !ACCUMULATOR_MASK
        } else {
            masked
        };
        Self { raw }
    }

    /// Returns the sign-extended host value.
    #[must_use]
    pub const fn raw(self) -> i64 {
        self.raw
    }

    /// Returns the low 24-bit accumulator word.
    #[must_use]
    pub fn low24(self) -> u32 {
        u32::try_from(self.raw_bits() & 0x00ff_ffff).expect("value is masked to 24 bits")
    }

    /// Returns the middle 24-bit accumulator word.
    #[must_use]
    pub fn middle24(self) -> u32 {
        u32::try_from((self.raw_bits() >> 24) & 0x00ff_ffff).expect("value is masked to 24 bits")
    }

    /// Returns the high 8-bit extension byte.
    #[must_use]
    pub fn extension8(self) -> u8 {
        u8::try_from((self.raw_bits() >> 48) & 0xff).expect("value is masked to 8 bits")
    }

    fn raw_bits(self) -> u64 {
        u64::try_from(self.raw & ACCUMULATOR_MASK).expect("masked accumulator is non-negative")
    }
}

impl From<i64> for Accumulator {
    fn from(value: i64) -> Self {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::Accumulator;

    #[test]
    fn masks_to_56_bits() {
        assert_eq!(Accumulator::new(0x01ff_ffff_ffff_ffff).raw(), -1);
    }

    #[test]
    fn exposes_accumulator_parts() {
        let accumulator = Accumulator::new(0x0012_3456_789a_bcde);
        assert_eq!(accumulator.extension8(), 0x12);
        assert_eq!(accumulator.middle24(), 0x0034_5678);
        assert_eq!(accumulator.low24(), 0x009a_bcde);
    }
}
