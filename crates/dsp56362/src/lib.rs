//! Motorola DSP56362 emulation core.
//!
//! This crate is intentionally product-agnostic. It models DSP56362-visible CPU
//! state and memory, while board integration crates decide how firmware,
//! peripherals, audio, MIDI, and host I/O are connected.

mod accumulator;
mod addressing;
mod core;
mod error;
mod instruction;
mod memory;
mod registers;
mod status;
mod word;

pub use crate::accumulator::{ACCUMULATOR_BITS, Accumulator};
pub use crate::addressing::{
    AddressRegisterUpdate, EffectiveAddress, EffectiveAddressResolution, resolve_linear,
};
pub use crate::core::{
    Dsp56362, DspConfig, InstructionTrace, MemoryAccess, MemoryAccessKind, RegisterChange,
    RegisterName,
};
pub use crate::error::{DspError, Result};
pub use crate::instruction::{
    ControlRegister, DataRegister, DecodedInstruction, Instruction, MoveControl, MoveData,
    ProgramControl, decode,
};
pub use crate::memory::{MemorySpace, MemorySpaceKind};
pub use crate::registers::Registers;
pub use crate::status::{StatusFlag, StatusRegister};
pub use crate::word::Word24;
