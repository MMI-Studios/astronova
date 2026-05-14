//! Motorola DSP56362 emulation core.
//!
//! This crate is intentionally product-agnostic. It models DSP56362-visible CPU
//! state and memory, while board integration crates decide how firmware,
//! peripherals, audio, MIDI, and host I/O are connected.

mod core;
mod error;
mod memory;
mod registers;
mod word;

pub use crate::core::{Dsp56362, DspConfig, InstructionTrace};
pub use crate::error::{DspError, Result};
pub use crate::memory::{MemorySpace, MemorySpaceKind};
pub use crate::registers::Registers;
pub use crate::word::Word24;
