//! DSP register file.

/// CPU register state needed to begin decoding and executing DSP56362 code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registers {
    /// Program counter.
    pub pc: u32,
    /// Operating mode register.
    pub omr: u32,
    /// Status register.
    pub sr: u32,
    /// Loop address register.
    pub la: u32,
    /// Loop counter.
    pub lc: u32,
    /// Address registers R0-R7.
    pub r: [u32; 8],
    /// Offset registers N0-N7.
    pub n: [u32; 8],
    /// Modifier registers M0-M7.
    pub m: [u32; 8],
    /// Accumulator A, represented as an extended host integer for now.
    pub a: i64,
    /// Accumulator B, represented as an extended host integer for now.
    pub b: i64,
}

impl Default for Registers {
    fn default() -> Self {
        Self {
            pc: 0,
            omr: 0,
            sr: 0,
            la: 0,
            lc: 0,
            r: [0; 8],
            n: [0; 8],
            m: [0x00ff_ffff; 8],
            a: 0,
            b: 0,
        }
    }
}
