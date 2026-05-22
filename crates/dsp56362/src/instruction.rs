//! Instruction decoding scaffolding.

use crate::{EffectiveAddress, MemorySpaceKind, Word24};

/// A decoded DSP instruction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Instruction {
    /// No operation.
    Nop,
    /// Move data between data/address registers.
    MoveData(MoveData),
    /// Move to/from a control register.
    MoveControl(MoveControl),
    /// Program-control flow instruction.
    ProgramControl(ProgramControl),
    /// Opcode that is not decoded yet.
    Unknown(Word24),
}

/// A decoded program-control instruction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ProgramControl {
    /// Jump to a 12-bit zero-extended program address.
    JumpShort {
        /// Destination program address.
        address: u16,
    },
    /// Jump to an effective program address.
    Jump {
        /// Effective address naming the destination.
        address: EffectiveAddress,
    },
}

/// A decoded MOVE form.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum MoveData {
    /// Register-to-register data move.
    Register {
        /// Source data register.
        source: DataRegister,
        /// Destination data register.
        destination: DataRegister,
    },
}

/// Data-register references supported by early MOVE execution.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DataRegister {
    /// Address register R0-R7.
    Address(u8),
    /// Offset register N0-N7.
    Offset(u8),
    /// Unsupported or currently unmodeled five-bit data-register code.
    Unsupported(u8),
}

impl DataRegister {
    const fn from_field(field: u8) -> Self {
        match field {
            0b10000..=0b10111 => Self::Address(field & 0x07),
            0b11000..=0b11111 => Self::Offset(field & 0x07),
            _ => Self::Unsupported(field),
        }
    }
}

/// A decoded MOVEC form.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum MoveControl {
    /// Register-to-register MOVEC form.
    Register {
        /// True when the W field requests a write to the control-register side.
        write_control: bool,
        /// Six-bit S2/D2 field, naming an on-chip register.
        extended_register: u8,
        /// Five-bit S1/D1 field, naming a program-control register.
        control_register: ControlRegister,
    },
    /// Eight-bit immediate short data moved to a program-control register.
    ImmediateShort {
        /// Immediate value carried in the opcode.
        immediate: u8,
        /// Destination program-control register.
        destination: ControlRegister,
    },
    /// Memory/control-register MOVEC form.
    Memory {
        /// True when the W field requests a write to the control-register side.
        write_control: bool,
        /// X or Y memory space.
        space: MemorySpaceKind,
        /// Effective address field.
        address: EffectiveAddress,
        /// Program-control register.
        control_register: ControlRegister,
    },
    /// Short absolute memory/control-register MOVEC form.
    MemoryShortAbsolute {
        /// True when the W field requests a write to the control-register side.
        write_control: bool,
        /// X or Y memory space.
        space: MemorySpaceKind,
        /// Six-bit absolute short address.
        address: u8,
        /// Program-control register.
        control_register: ControlRegister,
    },
}

/// Five-bit program-control register references used by compact MOVEC forms.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ControlRegister {
    /// Address modifier register M0-M7.
    Modifier(u8),
    /// Extension programming register.
    ExtensionProgramming,
    /// Vector base address register.
    VectorBaseAddress,
    /// System stack counter register.
    SystemStackCounter,
    /// System stack size register.
    SystemStackSize,
    /// Status register.
    Status,
    /// Operating mode register.
    OperatingMode,
    /// System stack pointer.
    StackPointer,
    /// System stack high.
    StackHigh,
    /// System stack low.
    StackLow,
    /// Loop address register.
    LoopAddress,
    /// Loop counter.
    LoopCounter,
    /// Reserved or currently unassigned five-bit control-register code.
    Reserved(u8),
}

impl ControlRegister {
    const fn from_field(field: u8) -> Self {
        match field {
            0..=7 => Self::Modifier(field),
            0b01010 => Self::ExtensionProgramming,
            0b10000 => Self::VectorBaseAddress,
            0b10001 => Self::SystemStackCounter,
            0b11000 => Self::SystemStackSize,
            0b11001 => Self::Status,
            0b11010 => Self::OperatingMode,
            0b11011 => Self::StackPointer,
            0b11100 => Self::StackHigh,
            0b11101 => Self::StackLow,
            0b11110 => Self::LoopAddress,
            0b11111 => Self::LoopCounter,
            _ => Self::Reserved(field),
        }
    }
}

/// A decoded instruction plus execution metadata.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DecodedInstruction {
    /// Raw opcode word.
    pub opcode: Word24,
    /// Decoded instruction family.
    pub instruction: Instruction,
    /// Placeholder cycle count for the decoded operation.
    pub cycles: u32,
    /// Number of 24-bit program words consumed by this instruction.
    pub word_count: u8,
}

/// Decodes one 24-bit opcode.
#[must_use]
pub const fn decode(opcode: Word24) -> DecodedInstruction {
    let raw = opcode.raw();
    let instruction = if raw == 0 {
        Instruction::Nop
    } else if raw & 0x00ff_f000 == 0x000c_0000 {
        Instruction::ProgramControl(ProgramControl::JumpShort {
            address: (raw & 0x0fff) as u16,
        })
    } else if raw & 0x00ff_c0ff == 0x000a_c080 {
        Instruction::ProgramControl(ProgramControl::Jump {
            address: EffectiveAddress::from_field(((raw >> 8) & 0x3f) as u8),
        })
    } else if raw & 0x00fc_0000 == 0x0020_0000 {
        Instruction::MoveData(MoveData::Register {
            source: DataRegister::from_field(((raw >> 5) & 0x1f) as u8),
            destination: DataRegister::from_field((raw & 0x1f) as u8),
        })
    } else if raw & 0x00ff_40e0 == 0x0004_40a0 {
        Instruction::MoveControl(MoveControl::Register {
            write_control: raw & 0x0000_8000 != 0,
            extended_register: ((raw >> 8) & 0x3f) as u8,
            control_register: ControlRegister::from_field((raw & 0x1f) as u8),
        })
    } else if raw & 0x00ff_40a0 == 0x0005_4020 {
        Instruction::MoveControl(MoveControl::Memory {
            write_control: raw & 0x0000_8000 != 0,
            space: if raw & 0x0000_0040 == 0 {
                MemorySpaceKind::X
            } else {
                MemorySpaceKind::Y
            },
            address: EffectiveAddress::from_field(((raw >> 8) & 0x3f) as u8),
            control_register: ControlRegister::from_field((raw & 0x1f) as u8),
        })
    } else if raw & 0x00ff_40a0 == 0x0005_0020 {
        Instruction::MoveControl(MoveControl::MemoryShortAbsolute {
            write_control: raw & 0x0000_8000 != 0,
            space: if raw & 0x0000_0040 == 0 {
                MemorySpaceKind::X
            } else {
                MemorySpaceKind::Y
            },
            address: ((raw >> 8) & 0x3f) as u8,
            control_register: ControlRegister::from_field((raw & 0x1f) as u8),
        })
    } else if raw & 0x00ff_00e0 == 0x0005_00a0 {
        Instruction::MoveControl(MoveControl::ImmediateShort {
            immediate: ((raw >> 8) & 0xff) as u8,
            destination: ControlRegister::from_field((raw & 0x1f) as u8),
        })
    } else {
        Instruction::Unknown(opcode)
    };

    let word_count = match instruction {
        Instruction::MoveControl(MoveControl::Memory {
            address: EffectiveAddress::Absolute | EffectiveAddress::Immediate,
            ..
        })
        | Instruction::ProgramControl(ProgramControl::Jump {
            address: EffectiveAddress::Absolute | EffectiveAddress::Immediate,
        }) => 2,
        _ => 1,
    };

    DecodedInstruction {
        opcode,
        instruction,
        cycles: 1,
        word_count,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ControlRegister, DataRegister, Instruction, MoveControl, MoveData, ProgramControl, decode,
    };
    use crate::Word24;

    #[test]
    fn decodes_zero_as_nop() {
        let decoded = decode(Word24::new(0));
        assert_eq!(decoded.instruction, Instruction::Nop);
        assert_eq!(decoded.cycles, 1);
        assert_eq!(decoded.word_count, 1);
    }

    #[test]
    fn preserves_unknown_opcode() {
        let opcode = Word24::new(0x12_34_56);
        let decoded = decode(opcode);
        assert_eq!(decoded.instruction, Instruction::Unknown(opcode));
    }

    #[test]
    fn decodes_movec_register_form() {
        let decoded = decode(Word24::new(0x04_53_b9));
        assert_eq!(
            decoded.instruction,
            Instruction::MoveControl(MoveControl::Register {
                write_control: false,
                extended_register: 0x13,
                control_register: ControlRegister::Status,
            })
        );
    }

    #[test]
    fn decodes_jmp_short_form() {
        let decoded = decode(Word24::new(0x0c_03_28));
        assert_eq!(
            decoded.instruction,
            Instruction::ProgramControl(ProgramControl::JumpShort { address: 0x328 })
        );
        assert_eq!(decoded.word_count, 1);
    }

    #[test]
    fn decodes_jmp_effective_address_form() {
        let decoded = decode(Word24::new(0x0a_e4_80));
        assert_eq!(
            decoded.instruction,
            Instruction::ProgramControl(ProgramControl::Jump {
                address: crate::EffectiveAddress::RegisterIndirect(4),
            })
        );
        assert_eq!(decoded.word_count, 1);
    }

    #[test]
    fn decodes_jmp_absolute_as_two_word_instruction() {
        let decoded = decode(Word24::new(0x0a_f0_80));
        assert_eq!(
            decoded.instruction,
            Instruction::ProgramControl(ProgramControl::Jump {
                address: crate::EffectiveAddress::Absolute,
            })
        );
        assert_eq!(decoded.word_count, 2);
    }

    #[test]
    fn decodes_movec_immediate_short_form() {
        let decoded = decode(Word24::new(0x05_2a_ba));
        assert_eq!(
            decoded.instruction,
            Instruction::MoveControl(MoveControl::ImmediateShort {
                immediate: 0x2a,
                destination: ControlRegister::OperatingMode,
            })
        );
    }

    #[test]
    fn decodes_movec_memory_to_control_form() {
        let decoded = decode(Word24::new(0x05_e4_39));
        assert_eq!(
            decoded.instruction,
            Instruction::MoveControl(MoveControl::Memory {
                write_control: true,
                space: crate::MemorySpaceKind::X,
                address: crate::EffectiveAddress::RegisterIndirect(4),
                control_register: ControlRegister::Status,
            })
        );
    }

    #[test]
    fn decodes_movec_control_to_memory_form() {
        let decoded = decode(Word24::new(0x05_4d_7a));
        assert_eq!(
            decoded.instruction,
            Instruction::MoveControl(MoveControl::Memory {
                write_control: false,
                space: crate::MemorySpaceKind::Y,
                address: crate::EffectiveAddress::PostAddOffset(5),
                control_register: ControlRegister::OperatingMode,
            })
        );
    }

    #[test]
    fn decodes_movec_short_absolute_memory_form() {
        let decoded = decode(Word24::new(0x05_8c_39));
        assert_eq!(
            decoded.instruction,
            Instruction::MoveControl(MoveControl::MemoryShortAbsolute {
                write_control: true,
                space: crate::MemorySpaceKind::X,
                address: 12,
                control_register: ControlRegister::Status,
            })
        );
    }

    #[test]
    fn decodes_movec_long_absolute_as_two_word_instruction() {
        let decoded = decode(Word24::new(0x05_f0_39));
        assert_eq!(
            decoded.instruction,
            Instruction::MoveControl(MoveControl::Memory {
                write_control: true,
                space: crate::MemorySpaceKind::X,
                address: crate::EffectiveAddress::Absolute,
                control_register: ControlRegister::Status,
            })
        );
        assert_eq!(decoded.word_count, 2);
    }

    #[test]
    fn decodes_move_register_form_for_address_registers() {
        let decoded = decode(Word24::new(0x20_02_11));
        assert_eq!(
            decoded.instruction,
            Instruction::MoveData(MoveData::Register {
                source: DataRegister::Address(0),
                destination: DataRegister::Address(1),
            })
        );
    }
}
