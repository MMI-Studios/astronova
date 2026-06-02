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
    /// The instruction is decoded, but its register operands are not supported yet.
    UnsupportedRegisterTransfer {
        /// Instruction family name.
        instruction: &'static str,
        /// Register field that is not implemented yet.
        register: u8,
    },
    /// The instruction uses an addressing mode not supported by execution yet.
    UnsupportedAddressingMode {
        /// Instruction family name.
        instruction: &'static str,
        /// Encoded addressing mode name.
        mode: &'static str,
    },
    /// The instruction needs an extension word, but none was fetched.
    MissingExtensionWord {
        /// Instruction family name.
        instruction: &'static str,
    },
    /// An operation does not support the selected memory-space encoding yet.
    UnsupportedMemorySpace {
        /// Operation that encountered the unsupported memory space.
        operation: &'static str,
        /// Memory-space name.
        space: &'static str,
    },
    /// A decoded parallel move cannot be executed yet.
    UnsupportedParallelMove,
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
            Self::UnsupportedRegisterTransfer {
                instruction,
                register,
            } => write!(
                f,
                "{instruction} register field 0x{register:02x} is not implemented yet"
            ),
            Self::UnsupportedAddressingMode { instruction, mode } => {
                write!(
                    f,
                    "{instruction} addressing mode {mode} is not implemented yet"
                )
            }
            Self::MissingExtensionWord { instruction } => {
                write!(f, "{instruction} expected an extension word")
            }
            Self::UnsupportedMemorySpace { operation, space } => {
                write!(f, "{operation} memory space {space} is not implemented yet")
            }
            Self::UnsupportedParallelMove => {
                write!(f, "parallel move execution is not implemented yet")
            }
        }
    }
}

impl std::error::Error for DspError {}
