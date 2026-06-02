//! Instruction decoding scaffolding.

use crate::{EffectiveAddress, MemorySpaceKind, Word24};

/// A decoded DSP instruction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Instruction {
    /// No operation.
    Nop,
    /// Parallel ALU/move instruction.
    Parallel(ParallelInstruction),
    /// Bit manipulation or bit-test instruction.
    BitManipulation(BitManipulation),
    /// Move data between data/address registers.
    MoveData(MoveData),
    /// Move to/from a control register.
    MoveControl(MoveControl),
    /// Program-control flow instruction.
    ProgramControl(ProgramControl),
    /// Opcode that is not decoded yet.
    Unknown(Word24),
}

/// Decoded parallel ALU/move instruction placeholder.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ParallelInstruction {
    /// ALU operation encoded in bits 7 through 0.
    pub alu: ParallelAlu,
    /// Parallel move class encoded in bits 23 through 20.
    pub move_type: ParallelMoveType,
    /// Decoded parallel data-move side of the instruction.
    pub move_operation: ParallelMoveOperation,
    /// Raw 24-bit opcode retained for later field-specific execution.
    pub opcode: Word24,
}

/// Decoded parallel ALU operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ParallelAlu {
    /// No ALU operation.
    Move,
    /// Transfer one of X0/Y0/X1/Y1 to an accumulator.
    TransferRegister {
        /// Source data-register index following the DSP56300 register table.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Transfer one accumulator to the other.
    TransferAccumulator {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Add one accumulator to another.
    AddAccumulator {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Add the destination accumulator to the source and store in destination.
    AddReverse {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Test an accumulator.
    Test {
        /// Accumulator under test.
        destination: AccumulatorRegister,
    },
    /// Compare one accumulator to another.
    CompareAccumulator {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Subtract reverse accumulator operation.
    SubtractReverse {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Compare accumulator magnitudes.
    CompareMagnitudeAccumulator {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Round an accumulator.
    Round {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Long add between accumulators.
    AddLong {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Clear an accumulator.
    Clear {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Subtract one accumulator from another.
    SubtractAccumulator {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Maximum of accumulators A and B.
    Maximum,
    /// Maximum magnitude of accumulators A and B.
    MaximumMagnitude,
    /// Long subtract between accumulators.
    SubtractLong {
        /// Source accumulator.
        source: AccumulatorRegister,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Bitwise NOT on an accumulator.
    Not {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Add an X/Y register pair to an accumulator.
    AddRegisterPair {
        /// High source register.
        high: u8,
        /// Low source register.
        low: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Add with carry from an X/Y register pair.
    AddCarry {
        /// High source register.
        high: u8,
        /// Low source register.
        low: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Subtract an X/Y register pair from an accumulator.
    SubtractRegisterPair {
        /// High source register.
        high: u8,
        /// Low source register.
        low: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Subtract with carry from an X/Y register pair.
    SubtractCarry {
        /// High source register.
        high: u8,
        /// Low source register.
        low: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Arithmetic shift right.
    ArithmeticShiftRight {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Logical shift right.
    LogicalShiftRight {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Absolute value.
    AbsoluteValue {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Rotate right.
    RotateRight {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Arithmetic shift left.
    ArithmeticShiftLeft {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Logical shift left.
    LogicalShiftLeft {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Negate.
    Negate {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Rotate left.
    RotateLeft {
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Add one of X0/Y0/X1/Y1 to an accumulator.
    AddRegister {
        /// Source data-register index.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Logical AND with one of X0/Y0/X1/Y1.
    AndRegister {
        /// Source data-register index.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Logical OR with one of X0/Y0/X1/Y1.
    OrRegister {
        /// Source data-register index.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Logical EOR with one of X0/Y0/X1/Y1.
    EorRegister {
        /// Source data-register index.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Subtract one of X0/Y0/X1/Y1 from an accumulator.
    SubtractRegister {
        /// Source data-register index.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Compare one of X0/Y0/X1/Y1 with an accumulator.
    CompareRegister {
        /// Source data-register index.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Compare magnitude of one of X0/Y0/X1/Y1 with an accumulator.
    CompareMagnitudeRegister {
        /// Source data-register index.
        source: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Multiply/MAC operation, retained as a placeholder until execution lands.
    MultiplyOperation {
        /// Multiply/MAC kind.
        kind: MultiplyKind,
        /// True when the multiply operand is negated.
        negate: bool,
        /// First source register index.
        source_1: u8,
        /// Second source register index.
        source_2: u8,
        /// Destination accumulator.
        destination: AccumulatorRegister,
    },
    /// Undefined parallel ALU encoding.
    Undefined(u8),
}

/// Parallel multiply/MAC operation kind.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum MultiplyKind {
    /// Multiply.
    Multiply,
    /// Multiply and round.
    MultiplyRound,
    /// Multiply and accumulate.
    MultiplyAccumulate,
    /// Multiply, accumulate, and round.
    MultiplyAccumulateRound,
}

/// Accumulator selector used by decoded instructions.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum AccumulatorRegister {
    /// Accumulator A.
    A,
    /// Accumulator B.
    B,
}

/// Parallel move class.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ParallelMoveType {
    /// Pm0 move class.
    Pm0,
    /// Pm1 move class.
    Pm1,
    /// Pm2 move class.
    Pm2,
    /// Pm3 move class.
    Pm3,
    /// Pm4 move class.
    Pm4,
    /// Pm5/Pm6/Pm7 move class.
    Pm5,
    /// Pm8 through Pm15 move class.
    Pm8,
}

/// Decoded parallel data-move operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ParallelMoveOperation {
    /// No parallel data move.
    None,
    /// X/Y memory effective-address move.
    MemoryEffectiveAddress {
        /// X or Y memory space.
        space: MemorySpaceKind,
        /// True when memory is the source and the register is the destination.
        write_register: bool,
        /// Six-bit register code.
        register: u8,
        /// Effective address field.
        address: EffectiveAddress,
    },
    /// Parallel move form not decoded yet.
    Unknown,
}

/// Decoded bit operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct BitManipulation {
    /// Operation kind.
    pub operation: BitOperation,
    /// Target address form.
    pub target: BitTarget,
    /// Bit number.
    pub bit: u8,
}

/// Bit operation kind.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BitOperation {
    /// Set the selected bit.
    Set,
    /// Clear the selected bit.
    Clear,
    /// Toggle the selected bit.
    Change,
    /// Test the selected bit without modifying the target.
    Test,
}

/// Bit manipulation target.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BitTarget {
    /// Six-bit peripheral-space `qq` address.
    PeripheralQq {
        /// X or Y peripheral space selector.
        space: MemorySpaceKind,
        /// Six-bit offset.
        offset: u8,
    },
}

/// A decoded program-control instruction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ProgramControl {
    /// Branch by a signed 9-bit PC-relative displacement.
    BranchShort {
        /// Signed displacement from the current PC.
        displacement: i16,
    },
    /// Branch by a signed 24-bit extension-word displacement.
    BranchLong,
    /// Return from subroutine using the system stack top.
    ReturnFromSubroutine,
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
    } else if raw == 0x0000_000c {
        Instruction::ProgramControl(ProgramControl::ReturnFromSubroutine)
    } else if raw == 0x000d_10c0 {
        Instruction::ProgramControl(ProgramControl::BranchLong)
    } else if raw & 0x00ff_fc20 == 0x0005_0c00 {
        Instruction::ProgramControl(ProgramControl::BranchShort {
            displacement: sign_extend_9((((raw >> 6) & 0x0f) << 5) | (raw & 0x1f)),
        })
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
    } else if raw & 0x00ff_c0a0 == 0x0001_0000 {
        Instruction::BitManipulation(BitManipulation {
            operation: BitOperation::Clear,
            target: BitTarget::PeripheralQq {
                space: if raw & 0x40 == 0 {
                    MemorySpaceKind::X
                } else {
                    MemorySpaceKind::Y
                },
                offset: ((raw >> 8) & 0x3f) as u8,
            },
            bit: (raw & 0x1f) as u8,
        })
    } else if raw & 0x00ff_c0a0 == 0x0001_0020 {
        Instruction::BitManipulation(BitManipulation {
            operation: BitOperation::Set,
            target: BitTarget::PeripheralQq {
                space: if raw & 0x40 == 0 {
                    MemorySpaceKind::X
                } else {
                    MemorySpaceKind::Y
                },
                offset: ((raw >> 8) & 0x3f) as u8,
            },
            bit: (raw & 0x1f) as u8,
        })
    } else if raw & 0x00ff_c0a0 == 0x0001_4000 {
        Instruction::BitManipulation(BitManipulation {
            operation: BitOperation::Change,
            target: BitTarget::PeripheralQq {
                space: if raw & 0x40 == 0 {
                    MemorySpaceKind::X
                } else {
                    MemorySpaceKind::Y
                },
                offset: ((raw >> 8) & 0x3f) as u8,
            },
            bit: (raw & 0x1f) as u8,
        })
    } else if raw & 0x00ff_c0a0 == 0x0001_4020 {
        Instruction::BitManipulation(BitManipulation {
            operation: BitOperation::Test,
            target: BitTarget::PeripheralQq {
                space: if raw & 0x40 == 0 {
                    MemorySpaceKind::X
                } else {
                    MemorySpaceKind::Y
                },
                offset: ((raw >> 8) & 0x3f) as u8,
            },
            bit: (raw & 0x1f) as u8,
        })
    } else if raw >= 0x0010_0000 {
        Instruction::Parallel(ParallelInstruction {
            alu: decode_parallel_alu((raw & 0xff) as u8),
            move_type: decode_parallel_move_type(((raw >> 20) & 0x0f) as u8),
            move_operation: decode_parallel_move_operation(raw),
            opcode,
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
        }) => 2,
        Instruction::Parallel(ParallelInstruction {
            opcode, move_type, ..
        }) if parallel_uses_extension_word(opcode.raw(), move_type) => 2,
        Instruction::ProgramControl(
            ProgramControl::BranchLong
            | ProgramControl::Jump {
                address: EffectiveAddress::Absolute | EffectiveAddress::Immediate,
            },
        ) => 2,
        _ => 1,
    };

    DecodedInstruction {
        opcode,
        instruction,
        cycles: 1,
        word_count,
    }
}

const fn parallel_uses_extension_word(raw: u32, move_type: ParallelMoveType) -> bool {
    let ea_mode_is_six = ((raw >> 11) & 0x07) == 6;
    match move_type {
        ParallelMoveType::Pm0 | ParallelMoveType::Pm1 => ea_mode_is_six,
        ParallelMoveType::Pm4 | ParallelMoveType::Pm5 => raw & 0x4000 != 0 && ea_mode_is_six,
        _ => false,
    }
}

const fn decode_parallel_move_type(bits: u8) -> ParallelMoveType {
    match bits {
        0 => ParallelMoveType::Pm0,
        1 => ParallelMoveType::Pm1,
        2 => ParallelMoveType::Pm2,
        3 => ParallelMoveType::Pm3,
        4 => ParallelMoveType::Pm4,
        5..=7 => ParallelMoveType::Pm5,
        _ => ParallelMoveType::Pm8,
    }
}

#[allow(clippy::cast_possible_truncation)]
const fn decode_parallel_move_operation(raw: u32) -> ParallelMoveOperation {
    if raw & 0x00ff_ff00 == 0x0020_0000 {
        ParallelMoveOperation::None
    } else if raw & 0x00c8_4000 == 0x0040_4000 {
        ParallelMoveOperation::MemoryEffectiveAddress {
            space: MemorySpaceKind::X,
            write_register: raw & 0x8000 != 0,
            register: (((raw >> 20) & 0x03) << 3 | ((raw >> 16) & 0x07)) as u8,
            address: EffectiveAddress::from_field(((raw >> 8) & 0x3f) as u8),
        }
    } else if raw & 0x00c8_4000 == 0x0048_4000 {
        ParallelMoveOperation::MemoryEffectiveAddress {
            space: MemorySpaceKind::Y,
            write_register: raw & 0x8000 != 0,
            register: (((raw >> 20) & 0x03) << 3 | ((raw >> 16) & 0x07)) as u8,
            address: EffectiveAddress::from_field(((raw >> 8) & 0x3f) as u8),
        }
    } else {
        ParallelMoveOperation::Unknown
    }
}

const fn decode_parallel_alu(bits: u8) -> ParallelAlu {
    if bits == 0 {
        return ParallelAlu::Move;
    }

    if bits & 0x80 != 0 {
        let qqq = (bits >> 4) & 0x07;
        let destination = accumulator_from_bit((bits >> 3) & 1);
        let negate = bits & 0x04 != 0;
        let (source_1, source_2) = multiply_sources(qqq);
        return ParallelAlu::MultiplyOperation {
            kind: multiply_kind(bits & 0x03),
            negate,
            source_1,
            source_2,
            destination,
        };
    }

    let jjj = (bits >> 4) & 0x07;
    let destination = accumulator_from_bit((bits >> 3) & 1);
    let kkk = bits & 0x07;

    if jjj == 0 && kkk == 1 {
        return match kkk {
            1 => ParallelAlu::TransferAccumulator {
                source: opposite_accumulator(destination),
                destination,
            },
            _ => ParallelAlu::Undefined(bits),
        };
    }

    if jjj == 0 {
        let source = opposite_accumulator(destination);
        return match kkk {
            2 => ParallelAlu::AddReverse {
                source,
                destination,
            },
            3 => ParallelAlu::Test { destination },
            5 => ParallelAlu::CompareAccumulator {
                source,
                destination,
            },
            6 => ParallelAlu::SubtractReverse {
                source,
                destination,
            },
            7 => ParallelAlu::CompareMagnitudeAccumulator {
                source,
                destination,
            },
            _ => ParallelAlu::Undefined(bits),
        };
    }

    if jjj == 1 {
        let source = opposite_accumulator(destination);
        return match kkk {
            0 => ParallelAlu::AddAccumulator {
                source,
                destination,
            },
            1 => ParallelAlu::Round { destination },
            2 => ParallelAlu::AddLong {
                source,
                destination,
            },
            3 => ParallelAlu::Clear { destination },
            4 => ParallelAlu::SubtractAccumulator {
                source,
                destination,
            },
            5 if bits == 0x1d => ParallelAlu::Maximum,
            5 if bits == 0x15 => ParallelAlu::MaximumMagnitude,
            6 => ParallelAlu::SubtractLong {
                source,
                destination,
            },
            7 => ParallelAlu::Not { destination },
            _ => ParallelAlu::Undefined(bits),
        };
    }

    if jjj == 2 || jjj == 3 {
        let (high, low) = if jjj == 2 { (0x05, 0x04) } else { (0x07, 0x06) };
        return match (jjj, kkk) {
            (_, 0) => ParallelAlu::AddRegisterPair {
                high,
                low,
                destination,
            },
            (_, 1) => ParallelAlu::AddCarry {
                high,
                low,
                destination,
            },
            (2, 2) => ParallelAlu::ArithmeticShiftRight { destination },
            (2, 3) => ParallelAlu::LogicalShiftRight { destination },
            (_, 4) => ParallelAlu::SubtractRegisterPair {
                high,
                low,
                destination,
            },
            (_, 5) => ParallelAlu::SubtractCarry {
                high,
                low,
                destination,
            },
            (2, 6) => ParallelAlu::AbsoluteValue { destination },
            (2, 7) => ParallelAlu::RotateRight { destination },
            (3, 2) => ParallelAlu::ArithmeticShiftLeft { destination },
            (3, 3) => ParallelAlu::LogicalShiftLeft { destination },
            (3, 6) => ParallelAlu::Negate { destination },
            (3, 7) => ParallelAlu::RotateLeft { destination },
            _ => ParallelAlu::Undefined(bits),
        };
    }

    if jjj >= 4 {
        let source = xy_register_from_jj(jjj & 0x03);
        return match kkk {
            0 => ParallelAlu::AddRegister {
                source,
                destination,
            },
            1 => ParallelAlu::TransferRegister {
                source,
                destination,
            },
            2 => ParallelAlu::OrRegister {
                source,
                destination,
            },
            3 => ParallelAlu::EorRegister {
                source,
                destination,
            },
            4 => ParallelAlu::SubtractRegister {
                source,
                destination,
            },
            5 => ParallelAlu::CompareRegister {
                source,
                destination,
            },
            6 => ParallelAlu::AndRegister {
                source,
                destination,
            },
            7 => ParallelAlu::CompareMagnitudeRegister {
                source,
                destination,
            },
            _ => ParallelAlu::Undefined(bits),
        };
    }

    ParallelAlu::Undefined(bits)
}

const fn opposite_accumulator(accumulator: AccumulatorRegister) -> AccumulatorRegister {
    match accumulator {
        AccumulatorRegister::A => AccumulatorRegister::B,
        AccumulatorRegister::B => AccumulatorRegister::A,
    }
}

const fn accumulator_from_bit(bit: u8) -> AccumulatorRegister {
    if bit == 0 {
        AccumulatorRegister::A
    } else {
        AccumulatorRegister::B
    }
}

const fn xy_register_from_jj(jj: u8) -> u8 {
    match jj & 0x03 {
        0 => 0x04,
        1 => 0x06,
        2 => 0x05,
        _ => 0x07,
    }
}

const fn multiply_sources(qqq: u8) -> (u8, u8) {
    match qqq & 0x07 {
        0 => (0x04, 0x04),
        1 => (0x06, 0x06),
        2 => (0x05, 0x04),
        3 => (0x07, 0x06),
        4 => (0x04, 0x07),
        5 => (0x06, 0x04),
        6 => (0x05, 0x06),
        _ => (0x07, 0x05),
    }
}

const fn multiply_kind(bits: u8) -> MultiplyKind {
    match bits & 0x03 {
        0 => MultiplyKind::Multiply,
        1 => MultiplyKind::MultiplyRound,
        2 => MultiplyKind::MultiplyAccumulate,
        _ => MultiplyKind::MultiplyAccumulateRound,
    }
}

const fn sign_extend_9(value: u32) -> i16 {
    let value = value & 0x01ff;
    if value & 0x0100 == 0 {
        value as i16
    } else {
        (value as i16) | !0x01ff
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AccumulatorRegister, ControlRegister, DataRegister, Instruction, MoveControl, MoveData,
        ParallelAlu, ParallelInstruction, ParallelMoveOperation, ParallelMoveType, ProgramControl,
        decode,
    };
    use crate::{EffectiveAddress, MemorySpaceKind, Word24};

    #[test]
    fn decodes_zero_as_nop() {
        let decoded = decode(Word24::new(0));
        assert_eq!(decoded.instruction, Instruction::Nop);
        assert_eq!(decoded.cycles, 1);
        assert_eq!(decoded.word_count, 1);
    }

    #[test]
    fn preserves_unknown_opcode() {
        let opcode = Word24::new(0x03_49_07);
        let decoded = decode(opcode);
        assert_eq!(decoded.instruction, Instruction::Unknown(opcode));
    }

    #[test]
    fn decodes_rts_form() {
        let decoded = decode(Word24::new(0x00_00_0c));
        assert_eq!(
            decoded.instruction,
            Instruction::ProgramControl(ProgramControl::ReturnFromSubroutine)
        );
        assert_eq!(decoded.word_count, 1);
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
    fn decodes_bra_short_positive_form() {
        let decoded = decode(Word24::new(0x05_0c_01));
        assert_eq!(
            decoded.instruction,
            Instruction::ProgramControl(ProgramControl::BranchShort { displacement: 1 })
        );
        assert_eq!(decoded.word_count, 1);
    }

    #[test]
    fn decodes_bra_short_negative_form() {
        let decoded = decode(Word24::new(0x05_0f_df));
        assert_eq!(
            decoded.instruction,
            Instruction::ProgramControl(ProgramControl::BranchShort { displacement: -1 })
        );
        assert_eq!(decoded.word_count, 1);
    }

    #[test]
    fn decodes_bra_long_as_two_word_instruction() {
        let decoded = decode(Word24::new(0x0d_10_c0));
        assert_eq!(
            decoded.instruction,
            Instruction::ProgramControl(ProgramControl::BranchLong)
        );
        assert_eq!(decoded.word_count, 2);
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

    #[test]
    fn decodes_parallel_transfer_register_placeholder() {
        let opcode = Word24::new(0x49_0a_49);
        let decoded = decode(opcode);

        assert_eq!(
            decoded.instruction,
            Instruction::Parallel(ParallelInstruction {
                alu: ParallelAlu::TransferRegister {
                    source: 4,
                    destination: AccumulatorRegister::B,
                },
                move_type: ParallelMoveType::Pm4,
                move_operation: ParallelMoveOperation::Unknown,
                opcode,
            })
        );
        assert_eq!(decoded.word_count, 1);
    }

    #[test]
    fn decodes_parallel_transfer_accumulator_placeholder() {
        let opcode = Word24::new(0x54_00_01);
        let decoded = decode(opcode);

        assert_eq!(
            decoded.instruction,
            Instruction::Parallel(ParallelInstruction {
                alu: ParallelAlu::TransferAccumulator {
                    source: AccumulatorRegister::B,
                    destination: AccumulatorRegister::A,
                },
                move_type: ParallelMoveType::Pm5,
                move_operation: ParallelMoveOperation::Unknown,
                opcode,
            })
        );
    }

    #[test]
    fn decodes_parallel_x_memory_absolute_move() {
        let opcode = Word24::new(0x54_70_01);
        let decoded = decode(opcode);

        assert_eq!(
            decoded.instruction,
            Instruction::Parallel(ParallelInstruction {
                alu: ParallelAlu::TransferAccumulator {
                    source: AccumulatorRegister::B,
                    destination: AccumulatorRegister::A,
                },
                move_type: ParallelMoveType::Pm5,
                move_operation: ParallelMoveOperation::MemoryEffectiveAddress {
                    space: MemorySpaceKind::X,
                    write_register: false,
                    register: 12,
                    address: EffectiveAddress::Absolute,
                },
                opcode,
            })
        );
        assert_eq!(decoded.word_count, 2);
    }

    #[test]
    fn decodes_bset_qq_placeholder() {
        let decoded = decode(Word24::new(0x01_00_6d));

        assert_eq!(
            decoded.instruction,
            Instruction::BitManipulation(super::BitManipulation {
                operation: super::BitOperation::Set,
                target: super::BitTarget::PeripheralQq {
                    space: crate::MemorySpaceKind::Y,
                    offset: 0,
                },
                bit: 13,
            })
        );
    }

    #[test]
    fn decodes_qq_bit_operations_distinctly() {
        for (opcode, operation) in [
            (0x01_00_0d, super::BitOperation::Clear),
            (0x01_00_2d, super::BitOperation::Set),
            (0x01_40_0d, super::BitOperation::Change),
            (0x01_40_2d, super::BitOperation::Test),
        ] {
            let decoded = decode(Word24::new(opcode));
            assert_eq!(
                decoded.instruction,
                Instruction::BitManipulation(super::BitManipulation {
                    operation,
                    target: super::BitTarget::PeripheralQq {
                        space: crate::MemorySpaceKind::X,
                        offset: 0,
                    },
                    bit: 13,
                })
            );
        }
    }

    #[test]
    fn decodes_parallel_mode6_as_two_word_instruction() {
        let decoded = decode(Word24::new(0x6d_f0_01));

        assert_eq!(decoded.word_count, 2);
    }
}
