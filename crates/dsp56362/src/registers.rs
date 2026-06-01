//! DSP register file.

use crate::{Accumulator, StatusRegister};

/// CPU register state needed to begin decoding and executing DSP56362 code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registers {
    /// Program counter.
    pub pc: u32,
    /// Operating mode register.
    pub omr: u32,
    /// Vector base address register.
    pub vba: u32,
    /// Status register.
    pub sr: StatusRegister,
    /// System stack counter register.
    pub sc: u32,
    /// System stack size register.
    pub sz: u32,
    /// System stack pointer.
    pub sp: u32,
    /// System stack high register.
    pub ssh: u32,
    /// System stack low register.
    pub ssl: u32,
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
    /// X data registers X0-X1.
    pub x: [u32; 2],
    /// Y data registers Y0-Y1.
    pub y: [u32; 2],
    /// Accumulator A.
    pub a: Accumulator,
    /// Accumulator B.
    pub b: Accumulator,
}

impl Default for Registers {
    fn default() -> Self {
        Self {
            pc: 0,
            omr: 0,
            vba: 0,
            sr: StatusRegister::default(),
            sc: 0,
            sz: 0,
            sp: 0,
            ssh: 0,
            ssl: 0,
            la: 0,
            lc: 0,
            r: [0; 8],
            n: [0; 8],
            m: [0x00ff_ffff; 8],
            x: [0; 2],
            y: [0; 2],
            a: Accumulator::default(),
            b: Accumulator::default(),
        }
    }
}
