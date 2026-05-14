//! Error types for the DSP core.

/// Result alias used by the DSP core.
pub type Result<T> = core::result::Result<T, DspError>;

/// Errors produced by DSP memory and execution operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DspError {
    /// An address was outside the selected memory space.
    AddressOutOfRange {
        /// Memory space name.
        space: &'static str,
        /// Requested word address.
        address: u32,
        /// Number of addressable words in the space.
        len: usize,
    },
    /// Program bytes must be whole 24-bit words.
    ProgramImageNotWordAligned {
        /// Byte length supplied by the caller.
        len: usize,
    },
}

impl core::fmt::Display for DspError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::AddressOutOfRange {
                space,
                address,
                len,
            } => write!(
                f,
                "{space} memory address 0x{address:06x} is outside {len} words"
            ),
            Self::ProgramImageNotWordAligned { len } => {
                write!(f, "program image length {len} is not divisible by 3")
            }
        }
    }
}

impl std::error::Error for DspError {}
