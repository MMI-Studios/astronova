//! Status register helpers.

use crate::Word24;

/// Status register flag masks for the low-byte Condition Code Register.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum StatusFlag {
    /// Scaling flag.
    Scaling,
    /// Limit flag.
    Limit,
    /// Extension flag.
    Extension,
    /// Unnormalized flag.
    Unnormalized,
    /// Negative flag.
    Negative,
    /// Zero flag.
    Zero,
    /// Overflow flag.
    Overflow,
    /// Carry flag.
    Carry,
}

impl StatusFlag {
    const fn mask(self) -> u32 {
        match self {
            Self::Scaling => 1 << 7,
            Self::Limit => 1 << 6,
            Self::Extension => 1 << 5,
            Self::Unnormalized => 1 << 4,
            Self::Negative => 1 << 3,
            Self::Zero => 1 << 2,
            Self::Overflow => 1 << 1,
            Self::Carry => 1 << 0,
        }
    }
}

/// Typed wrapper around the DSP status register.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct StatusRegister {
    raw: u32,
}

impl StatusRegister {
    /// Mask for the low-byte Condition Code Register.
    pub const CCR_MASK: u32 = 0x0000_00ff;
    /// Mask for the middle-byte Mode Register.
    pub const MR_MASK: u32 = 0x0000_ff00;
    /// Mask for the high-byte Extended Mode Register.
    pub const EMR_MASK: u32 = 0x00ff_0000;

    /// Creates a status register from raw bits.
    #[must_use]
    pub const fn new(raw: u32) -> Self {
        Self {
            raw: raw & Word24::MASK,
        }
    }

    /// Returns the raw status register value.
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.raw
    }

    /// Returns the Condition Code Register byte.
    #[must_use]
    pub const fn ccr(self) -> u8 {
        (self.raw & Self::CCR_MASK) as u8
    }

    /// Returns the Mode Register byte.
    #[must_use]
    pub const fn mr(self) -> u8 {
        ((self.raw & Self::MR_MASK) >> 8) as u8
    }

    /// Returns the Extended Mode Register byte.
    #[must_use]
    pub const fn emr(self) -> u8 {
        ((self.raw & Self::EMR_MASK) >> 16) as u8
    }

    /// Returns true if the flag is set.
    #[must_use]
    pub const fn flag(self, flag: StatusFlag) -> bool {
        self.raw & flag.mask() != 0
    }

    /// Sets or clears a flag.
    pub fn set_flag(&mut self, flag: StatusFlag, value: bool) {
        if value {
            self.raw |= flag.mask();
        } else {
            self.raw &= !flag.mask();
        }
    }

    /// Replaces all status bits.
    pub fn set_raw(&mut self, raw: u32) {
        self.raw = raw & Word24::MASK;
    }
}

impl From<u32> for StatusRegister {
    fn from(value: u32) -> Self {
        Self::new(value)
    }
}

impl From<StatusRegister> for u32 {
    fn from(value: StatusRegister) -> Self {
        value.raw()
    }
}

#[cfg(test)]
mod tests {
    use super::{StatusFlag, StatusRegister};

    #[test]
    fn sets_and_clears_flags() {
        let mut status = StatusRegister::default();
        status.set_flag(StatusFlag::Zero, true);
        assert!(status.flag(StatusFlag::Zero));
        status.set_flag(StatusFlag::Zero, false);
        assert!(!status.flag(StatusFlag::Zero));
    }

    #[test]
    fn preserves_raw_bits() {
        let status = StatusRegister::new(0x1234);
        assert_eq!(status.raw(), 0x1234);
    }
}
