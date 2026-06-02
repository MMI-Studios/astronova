//! Core DSP execution state.

use crate::{
    Accumulator, AccumulatorRegister, AddressRegisterUpdate, BitManipulation, BitOperation,
    BitTarget, ControlRegister, DataRegister, DecodedInstruction, DspError, EffectiveAddress,
    EffectiveAddressResolution, Instruction, MemorySpace, MemorySpaceKind, MoveControl, MoveData,
    ParallelAlu, ParallelInstruction, ParallelMoveOperation, ProgramControl, Registers, Result,
    StatusFlag, Word24, decode, resolve_linear,
};

const PERIPHERAL_BASE: u32 = 0x00ff_ff80;
const PERIPHERAL_WORDS: usize = 128;
const ACCUMULATOR_MASK: i64 = (1_i64 << 56) - 1;

/// Configurable memory sizes for a DSP instance.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DspConfig {
    /// Program memory size in 24-bit words.
    pub program_words: usize,
    /// X memory size in 24-bit words.
    pub x_words: usize,
    /// Y memory size in 24-bit words.
    pub y_words: usize,
}

impl Default for DspConfig {
    fn default() -> Self {
        Self {
            program_words: 128 * 1024,
            x_words: 64 * 1024,
            y_words: 64 * 1024,
        }
    }
}

/// A single instruction fetch trace.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct InstructionTrace {
    /// Program counter before the instruction executed.
    pub pc: u32,
    /// Raw fetched opcode word.
    pub opcode: Word24,
    /// Decoded instruction metadata.
    pub decoded: DecodedInstruction,
    /// Optional extension word consumed after the opcode.
    pub extension_word: Option<Word24>,
    /// Program counter after the instruction executed.
    pub next_pc: u32,
    /// Primary register side effect produced by the instruction.
    pub register_change: Option<RegisterChange>,
    /// Primary accumulator side effect produced by the instruction.
    pub accumulator_change: Option<AccumulatorChange>,
    /// Address-register write-back produced by address generation.
    pub address_register_change: Option<RegisterChange>,
    /// Primary memory access produced by the instruction.
    pub memory_access: Option<MemoryAccess>,
    /// Cycles consumed by this instruction.
    pub cycles: u32,
}

/// A single accumulator write caused by an instruction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct AccumulatorChange {
    /// Accumulator that changed.
    pub register: AccumulatorRegister,
    /// Sign-extended 56-bit value before the instruction.
    pub before: i64,
    /// Sign-extended 56-bit value after the instruction.
    pub after: i64,
}

/// A single register write caused by an instruction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct RegisterChange {
    /// Register that changed.
    pub register: RegisterName,
    /// Raw 24-bit value before the instruction.
    pub before: u32,
    /// Raw 24-bit value after the instruction.
    pub after: u32,
}

/// Traceable register names.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum RegisterName {
    /// Program-control side register.
    Control(ControlRegister),
    /// Address register R0-R7.
    Address(u8),
    /// Offset register N0-N7.
    Offset(u8),
}

/// A single memory read or write caused by an instruction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct MemoryAccess {
    /// Memory space touched by the instruction.
    pub space: MemorySpaceKind,
    /// Word address touched by the instruction.
    pub address: u32,
    /// Access direction.
    pub kind: MemoryAccessKind,
    /// Value read or written.
    pub value: Word24,
}

/// Memory access direction.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum MemoryAccessKind {
    /// Memory read.
    Read,
    /// Memory write.
    Write,
}

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
struct ExecutionEffects {
    register_change: Option<RegisterChange>,
    accumulator_change: Option<AccumulatorChange>,
    address_register_change: Option<RegisterChange>,
    memory_access: Option<MemoryAccess>,
    next_pc: Option<u32>,
}

/// Motorola DSP56362 emulator state.
#[derive(Debug, Clone)]
pub struct Dsp56362 {
    registers: Registers,
    program: MemorySpace,
    x: MemorySpace,
    y: MemorySpace,
    peripheral_x: [Word24; PERIPHERAL_WORDS],
    peripheral_y: [Word24; PERIPHERAL_WORDS],
    halted: bool,
}

impl Dsp56362 {
    /// Creates a DSP instance with the supplied memory sizes.
    #[must_use]
    pub fn new(config: DspConfig) -> Self {
        Self {
            registers: Registers::default(),
            program: MemorySpace::new(MemorySpaceKind::Program, config.program_words),
            x: MemorySpace::new(MemorySpaceKind::X, config.x_words),
            y: MemorySpace::new(MemorySpaceKind::Y, config.y_words),
            peripheral_x: [Word24::new(0); PERIPHERAL_WORDS],
            peripheral_y: [Word24::new(0); PERIPHERAL_WORDS],
            halted: false,
        }
    }

    /// Returns immutable register state.
    #[must_use]
    pub const fn registers(&self) -> &Registers {
        &self.registers
    }

    /// Returns mutable register state for board integration and tests.
    pub fn registers_mut(&mut self) -> &mut Registers {
        &mut self.registers
    }

    /// Returns true when the current placeholder decoder has halted.
    #[must_use]
    pub const fn halted(&self) -> bool {
        self.halted
    }

    /// Resets CPU-visible state. Memory contents are preserved.
    pub fn reset(&mut self) {
        self.registers = Registers::default();
        self.halted = false;
    }

    /// Loads program words into P memory.
    pub fn load_program_words(&mut self, start_address: u32, words: &[Word24]) -> Result<()> {
        self.program.load_words(start_address, words)
    }

    /// Clears all program-memory words.
    pub fn clear_program_memory(&mut self) {
        self.program.clear();
    }

    /// Loads big-endian packed 24-bit program bytes into P memory.
    pub fn load_program_bytes(&mut self, start_address: u32, bytes: &[u8]) -> Result<()> {
        if !bytes.len().is_multiple_of(3) {
            return Err(DspError::ProgramImageNotWordAligned { len: bytes.len() });
        }

        let words = bytes
            .chunks_exact(3)
            .map(|chunk| Word24::from_be_bytes([chunk[0], chunk[1], chunk[2]]))
            .collect::<Vec<_>>();
        self.load_program_words(start_address, &words)
    }

    /// Fetches, decodes, and executes one instruction.
    ///
    /// The full DSP56362 decoder is intentionally still open work. For now this
    /// provides a stable stepping surface: fetch the opcode, decode it into a
    /// typed placeholder instruction, and advance PC.
    pub fn step(&mut self) -> Result<InstructionTrace> {
        let pc = self.registers.pc;
        let opcode = self.program.read(pc)?;
        let decoded = decode(opcode);
        let extension_word = if decoded.word_count > 1 {
            Some(self.program.read(pc.wrapping_add(1) & Word24::MASK)?)
        } else {
            None
        };
        let sequential_pc = pc.wrapping_add(u32::from(decoded.word_count)) & Word24::MASK;
        let effects = self.execute(pc, decoded.instruction, extension_word)?;
        self.registers.pc = effects.next_pc.unwrap_or(sequential_pc);
        Ok(InstructionTrace {
            pc,
            opcode,
            decoded,
            extension_word,
            next_pc: self.registers.pc,
            register_change: effects.register_change,
            accumulator_change: effects.accumulator_change,
            address_register_change: effects.address_register_change,
            memory_access: effects.memory_access,
            cycles: decoded.cycles,
        })
    }

    /// Reads program memory.
    pub fn read_program(&self, address: u32) -> Result<Word24> {
        self.program.read(address)
    }

    /// Reads X memory.
    pub fn read_x(&self, address: u32) -> Result<Word24> {
        self.x.read(address)
    }

    /// Writes X memory.
    pub fn write_x(&mut self, address: u32, value: Word24) -> Result<()> {
        self.x.write(address, value)
    }

    /// Reads Y memory.
    pub fn read_y(&self, address: u32) -> Result<Word24> {
        self.y.read(address)
    }

    /// Writes Y memory.
    pub fn write_y(&mut self, address: u32, value: Word24) -> Result<()> {
        self.y.write(address, value)
    }

    fn execute(
        &mut self,
        pc: u32,
        instruction: Instruction,
        extension_word: Option<Word24>,
    ) -> Result<ExecutionEffects> {
        match instruction {
            Instruction::Nop | Instruction::Unknown(_) => Ok(ExecutionEffects::default()),
            Instruction::BitManipulation(bit) => Ok(self.execute_bit_manipulation(bit)),
            Instruction::Parallel(parallel) => self.execute_parallel(parallel),
            Instruction::MoveData(move_data) => self.execute_move(move_data),
            Instruction::MoveControl(move_control) => {
                self.execute_movec(move_control, extension_word)
            }
            Instruction::ProgramControl(program_control) => {
                self.execute_program_control(pc, program_control, extension_word)
            }
        }
    }

    fn execute_bit_manipulation(&mut self, bit: BitManipulation) -> ExecutionEffects {
        match bit.target {
            BitTarget::PeripheralQq { space, offset } => {
                let address = PERIPHERAL_BASE + u32::from(offset);
                let current = self.read_peripheral(space, offset);
                let mask = 1_u32 << u32::from(bit.bit);
                let carry_before = self.registers.sr.raw();
                self.registers
                    .sr
                    .set_flag(StatusFlag::Carry, current.raw() & mask != 0);
                let register_change = Some(RegisterChange {
                    register: RegisterName::Control(ControlRegister::Status),
                    before: carry_before,
                    after: self.registers.sr.raw(),
                });
                let value = match bit.operation {
                    BitOperation::Set => Word24::new(current.raw() | mask),
                    BitOperation::Clear => Word24::new(current.raw() & !mask),
                    BitOperation::Change => Word24::new(current.raw() ^ mask),
                    BitOperation::Test => current,
                };
                let kind = if bit.operation == BitOperation::Test {
                    MemoryAccessKind::Read
                } else {
                    self.write_peripheral(space, offset, value);
                    MemoryAccessKind::Write
                };
                ExecutionEffects {
                    register_change,
                    memory_access: Some(MemoryAccess {
                        space,
                        address,
                        kind,
                        value,
                    }),
                    ..ExecutionEffects::default()
                }
            }
        }
    }

    fn execute_parallel(&mut self, parallel: ParallelInstruction) -> Result<ExecutionEffects> {
        if parallel.move_operation != ParallelMoveOperation::None {
            return Err(DspError::UnsupportedParallelMove);
        }

        Ok(match parallel.alu {
            ParallelAlu::TransferAccumulator {
                source,
                destination,
            } => {
                let value = self.read_accumulator(source);
                ExecutionEffects {
                    accumulator_change: Some(self.write_accumulator(destination, value)),
                    ..ExecutionEffects::default()
                }
            }
            ParallelAlu::TransferRegister {
                source,
                destination,
            } => {
                let value = sign_extend_word24(self.read_alu_register(source));
                ExecutionEffects {
                    accumulator_change: Some(
                        self.write_accumulator(destination, Accumulator::new(value)),
                    ),
                    ..ExecutionEffects::default()
                }
            }
            ParallelAlu::Clear { destination } => ExecutionEffects {
                accumulator_change: Some(self.write_accumulator(destination, Accumulator::new(0))),
                ..ExecutionEffects::default()
            },
            ParallelAlu::AndRegister {
                source,
                destination,
            } => {
                let value =
                    self.read_accumulator(destination).middle24() & self.read_alu_register(source);
                ExecutionEffects {
                    accumulator_change: Some(
                        self.write_accumulator(destination, Accumulator::new(i64::from(value))),
                    ),
                    ..ExecutionEffects::default()
                }
            }
            ParallelAlu::SubtractRegister {
                source,
                destination,
            } => {
                let before = self.read_accumulator(destination).raw();
                let value = before.wrapping_sub(sign_extend_word24(self.read_alu_register(source)));
                ExecutionEffects {
                    accumulator_change: Some(
                        self.write_accumulator(destination, Accumulator::new(value)),
                    ),
                    ..ExecutionEffects::default()
                }
            }
            ParallelAlu::AddRegister { .. }
            | ParallelAlu::SubtractAccumulator { .. }
            | ParallelAlu::Maximum
            | ParallelAlu::LogicalShiftRight { .. } => {
                self.execute_parallel_accumulator_alu(parallel.alu)
            }
            _ => ExecutionEffects::default(),
        })
    }

    fn execute_parallel_accumulator_alu(&mut self, alu: ParallelAlu) -> ExecutionEffects {
        let accumulator_change = match alu {
            ParallelAlu::AddRegister {
                source,
                destination,
            } => {
                let before = self.read_accumulator(destination).raw();
                let value = before.wrapping_add(sign_extend_word24(self.read_alu_register(source)));
                self.write_accumulator(destination, Accumulator::new(value))
            }
            ParallelAlu::SubtractAccumulator {
                source,
                destination,
            } => {
                let value = self
                    .read_accumulator(destination)
                    .raw()
                    .wrapping_sub(self.read_accumulator(source).raw());
                self.write_accumulator(destination, Accumulator::new(value))
            }
            ParallelAlu::Maximum => {
                let a = self.read_accumulator(AccumulatorRegister::A);
                let b = self.read_accumulator(AccumulatorRegister::B);
                self.write_accumulator(
                    AccumulatorRegister::B,
                    if a.raw() > b.raw() { a } else { b },
                )
            }
            ParallelAlu::LogicalShiftRight { destination } => {
                let value = accumulator_bits(self.read_accumulator(destination)) >> 1;
                self.write_accumulator(destination, Accumulator::new(value))
            }
            _ => return ExecutionEffects::default(),
        };

        ExecutionEffects {
            accumulator_change: Some(accumulator_change),
            ..ExecutionEffects::default()
        }
    }

    fn execute_program_control(
        &mut self,
        pc: u32,
        program_control: ProgramControl,
        extension_word: Option<Word24>,
    ) -> Result<ExecutionEffects> {
        match program_control {
            ProgramControl::BranchShort { displacement } => Ok(ExecutionEffects {
                next_pc: Some(pc_relative(pc, i32::from(displacement))),
                ..ExecutionEffects::default()
            }),
            ProgramControl::BranchLong => {
                let displacement = extension_word
                    .ok_or(DspError::MissingExtensionWord { instruction: "BRA" })
                    .map(|word| sign_extend_24(word.raw()))?;
                Ok(ExecutionEffects {
                    next_pc: Some(pc_relative(pc, displacement)),
                    ..ExecutionEffects::default()
                })
            }
            ProgramControl::ReturnFromSubroutine => {
                let before = self.registers.sp & Word24::MASK;
                let after = before.wrapping_sub(1) & Word24::MASK;
                self.registers.sp = after;
                Ok(ExecutionEffects {
                    register_change: Some(RegisterChange {
                        register: RegisterName::Control(ControlRegister::StackPointer),
                        before,
                        after,
                    }),
                    next_pc: Some(self.registers.ssh & Word24::MASK),
                    ..ExecutionEffects::default()
                })
            }
            ProgramControl::JumpShort { address } => Ok(ExecutionEffects {
                next_pc: Some(u32::from(address) & Word24::MASK),
                ..ExecutionEffects::default()
            }),
            ProgramControl::Jump { address } => {
                let resolved = self.resolve_effective_address("JMP", address, extension_word)?;
                Ok(ExecutionEffects {
                    address_register_change: resolved
                        .register_update
                        .map(address_register_update_to_change),
                    next_pc: Some(resolved.address & Word24::MASK),
                    ..ExecutionEffects::default()
                })
            }
        }
    }

    fn execute_move(&mut self, move_data: MoveData) -> Result<ExecutionEffects> {
        match move_data {
            MoveData::Register {
                source,
                destination,
            } => {
                let value = self.read_data_register(source)?;
                Ok(ExecutionEffects {
                    register_change: self.write_data_register(destination, value)?,
                    ..ExecutionEffects::default()
                })
            }
        }
    }

    fn execute_movec(
        &mut self,
        move_control: MoveControl,
        extension_word: Option<Word24>,
    ) -> Result<ExecutionEffects> {
        match move_control {
            MoveControl::ImmediateShort {
                immediate,
                destination,
            } => Ok(ExecutionEffects {
                register_change: self.write_control_register(destination, u32::from(immediate))?,
                ..ExecutionEffects::default()
            }),
            MoveControl::Register {
                write_control,
                extended_register,
                control_register,
            } => {
                if write_control {
                    let value = self.read_extended_register(extended_register)?;
                    Ok(ExecutionEffects {
                        register_change: self.write_control_register(control_register, value)?,
                        ..ExecutionEffects::default()
                    })
                } else {
                    let value = self.read_control_register(control_register)?;
                    Ok(ExecutionEffects {
                        register_change: self.write_extended_register(extended_register, value)?,
                        ..ExecutionEffects::default()
                    })
                }
            }
            MoveControl::Memory {
                write_control,
                space,
                address,
                control_register,
            } => self.execute_movec_memory(
                write_control,
                space,
                address,
                control_register,
                extension_word,
            ),
            MoveControl::MemoryShortAbsolute {
                write_control,
                space,
                address,
                control_register,
            } => self.execute_movec_absolute_memory(
                write_control,
                space,
                u32::from(address),
                control_register,
            ),
        }
    }

    fn execute_movec_memory(
        &mut self,
        write_control: bool,
        space: MemorySpaceKind,
        address: EffectiveAddress,
        control_register: ControlRegister,
        extension_word: Option<Word24>,
    ) -> Result<ExecutionEffects> {
        let resolved = self.resolve_effective_address("MOVEC", address, extension_word)?;
        let address_register_change = resolved
            .register_update
            .map(address_register_update_to_change);

        self.execute_movec_absolute_memory(write_control, space, resolved.address, control_register)
            .map(|mut effects| {
                effects.address_register_change = address_register_change;
                effects
            })
    }

    fn execute_movec_absolute_memory(
        &mut self,
        write_control: bool,
        space: MemorySpaceKind,
        address: u32,
        control_register: ControlRegister,
    ) -> Result<ExecutionEffects> {
        if write_control {
            let value = self.read_memory(space, address)?;
            Ok(ExecutionEffects {
                register_change: self.write_control_register(control_register, value.raw())?,
                memory_access: Some(MemoryAccess {
                    space,
                    address,
                    kind: MemoryAccessKind::Read,
                    value,
                }),
                ..ExecutionEffects::default()
            })
        } else {
            let value = Word24::new(self.read_control_register(control_register)?);
            self.write_memory(space, address, value)?;
            Ok(ExecutionEffects {
                memory_access: Some(MemoryAccess {
                    space,
                    address,
                    kind: MemoryAccessKind::Write,
                    value,
                }),
                ..ExecutionEffects::default()
            })
        }
    }

    fn read_control_register(&self, register: ControlRegister) -> Result<u32> {
        match register {
            ControlRegister::Modifier(index) => Ok(self.registers.m[usize::from(index)]),
            ControlRegister::VectorBaseAddress => Ok(self.registers.vba),
            ControlRegister::SystemStackCounter => Ok(self.registers.sc),
            ControlRegister::SystemStackSize => Ok(self.registers.sz),
            ControlRegister::Status => Ok(self.registers.sr.raw()),
            ControlRegister::OperatingMode => Ok(self.registers.omr),
            ControlRegister::StackPointer => Ok(self.registers.sp),
            ControlRegister::StackHigh => Ok(self.registers.ssh),
            ControlRegister::StackLow => Ok(self.registers.ssl),
            ControlRegister::LoopAddress => Ok(self.registers.la),
            ControlRegister::LoopCounter => Ok(self.registers.lc),
            ControlRegister::ExtensionProgramming => Err(DspError::UnsupportedRegisterTransfer {
                instruction: "MOVEC",
                register: 0x0a,
            }),
            ControlRegister::Reserved(register) => Err(DspError::UnsupportedRegisterTransfer {
                instruction: "MOVEC",
                register,
            }),
        }
    }

    fn write_control_register(
        &mut self,
        register: ControlRegister,
        value: u32,
    ) -> Result<Option<RegisterChange>> {
        let value = value & Word24::MASK;
        let before = self.read_control_register(register)?;
        match register {
            ControlRegister::Modifier(index) => self.registers.m[usize::from(index)] = value,
            ControlRegister::VectorBaseAddress => self.registers.vba = value,
            ControlRegister::SystemStackCounter => self.registers.sc = value,
            ControlRegister::SystemStackSize => self.registers.sz = value,
            ControlRegister::Status => self.registers.sr.set_raw(value),
            ControlRegister::OperatingMode => self.registers.omr = value,
            ControlRegister::StackPointer => self.registers.sp = value,
            ControlRegister::StackHigh => self.registers.ssh = value,
            ControlRegister::StackLow => self.registers.ssl = value,
            ControlRegister::LoopAddress => self.registers.la = value,
            ControlRegister::LoopCounter => self.registers.lc = value,
            ControlRegister::ExtensionProgramming => {
                return Err(DspError::UnsupportedRegisterTransfer {
                    instruction: "MOVEC",
                    register: 0x0a,
                });
            }
            ControlRegister::Reserved(register) => {
                return Err(DspError::UnsupportedRegisterTransfer {
                    instruction: "MOVEC",
                    register,
                });
            }
        }
        Ok(Some(RegisterChange {
            register: RegisterName::Control(register),
            before,
            after: value,
        }))
    }

    fn read_extended_register(&self, register: u8) -> Result<u32> {
        match register {
            0x20..=0x27 => Ok(self.registers.r[usize::from(register - 0x20)]),
            0x30..=0x37 => Ok(self.registers.n[usize::from(register - 0x30)]),
            _ => Err(DspError::UnsupportedRegisterTransfer {
                instruction: "MOVEC",
                register,
            }),
        }
    }

    fn resolve_effective_address(
        &mut self,
        instruction: &'static str,
        address: EffectiveAddress,
        extension_word: Option<Word24>,
    ) -> Result<EffectiveAddressResolution> {
        if address == EffectiveAddress::Absolute {
            return Ok(EffectiveAddressResolution {
                address: extension_word
                    .ok_or(DspError::MissingExtensionWord { instruction })?
                    .raw(),
                register_update: None,
            });
        }

        resolve_linear(address, &mut self.registers.r, &self.registers.n).ok_or(
            DspError::UnsupportedAddressingMode {
                instruction,
                mode: address.label(),
            },
        )
    }

    fn read_data_register(&self, register: DataRegister) -> Result<u32> {
        match register {
            DataRegister::Address(index) => Ok(self.registers.r[usize::from(index)]),
            DataRegister::Offset(index) => Ok(self.registers.n[usize::from(index)]),
            DataRegister::Unsupported(register) => Err(DspError::UnsupportedRegisterTransfer {
                instruction: "MOVE",
                register,
            }),
        }
    }

    fn read_accumulator(&self, register: AccumulatorRegister) -> Accumulator {
        match register {
            AccumulatorRegister::A => self.registers.a,
            AccumulatorRegister::B => self.registers.b,
        }
    }

    fn write_accumulator(
        &mut self,
        register: AccumulatorRegister,
        value: Accumulator,
    ) -> AccumulatorChange {
        let before = self.read_accumulator(register);
        match register {
            AccumulatorRegister::A => self.registers.a = value,
            AccumulatorRegister::B => self.registers.b = value,
        }
        AccumulatorChange {
            register,
            before: before.raw(),
            after: value.raw(),
        }
    }

    fn read_alu_register(&self, register: u8) -> u32 {
        match register {
            0x04 => self.registers.x[0],
            0x05 => self.registers.x[1],
            0x06 => self.registers.y[0],
            0x07 => self.registers.y[1],
            _ => 0,
        }
    }

    fn write_data_register(
        &mut self,
        register: DataRegister,
        value: u32,
    ) -> Result<Option<RegisterChange>> {
        let value = value & Word24::MASK;
        match register {
            DataRegister::Address(index) => {
                let before = self.registers.r[usize::from(index)];
                self.registers.r[usize::from(index)] = value;
                Ok(Some(RegisterChange {
                    register: RegisterName::Address(index),
                    before,
                    after: value,
                }))
            }
            DataRegister::Offset(index) => {
                let before = self.registers.n[usize::from(index)];
                self.registers.n[usize::from(index)] = value;
                Ok(Some(RegisterChange {
                    register: RegisterName::Offset(index),
                    before,
                    after: value,
                }))
            }
            DataRegister::Unsupported(register) => Err(DspError::UnsupportedRegisterTransfer {
                instruction: "MOVE",
                register,
            }),
        }
    }

    fn read_memory(&self, space: MemorySpaceKind, address: u32) -> Result<Word24> {
        match space {
            MemorySpaceKind::Program => self.program.read(address),
            MemorySpaceKind::X => self.x.read(address),
            MemorySpaceKind::Y => self.y.read(address),
        }
    }

    fn read_peripheral(&self, space: MemorySpaceKind, offset: u8) -> Word24 {
        match space {
            MemorySpaceKind::Program | MemorySpaceKind::X => self.peripheral_x[usize::from(offset)],
            MemorySpaceKind::Y => self.peripheral_y[usize::from(offset)],
        }
    }

    fn write_peripheral(&mut self, space: MemorySpaceKind, offset: u8, value: Word24) {
        match space {
            MemorySpaceKind::Program | MemorySpaceKind::X => {
                self.peripheral_x[usize::from(offset)] = value;
            }
            MemorySpaceKind::Y => {
                self.peripheral_y[usize::from(offset)] = value;
            }
        }
    }

    fn write_memory(&mut self, space: MemorySpaceKind, address: u32, value: Word24) -> Result<()> {
        match space {
            MemorySpaceKind::Program => self.program.write(address, value),
            MemorySpaceKind::X => self.x.write(address, value),
            MemorySpaceKind::Y => self.y.write(address, value),
        }
    }

    fn write_extended_register(
        &mut self,
        register: u8,
        value: u32,
    ) -> Result<Option<RegisterChange>> {
        let value = value & Word24::MASK;
        match register {
            0x20..=0x27 => {
                let index = register - 0x20;
                let before = self.registers.r[usize::from(index)];
                self.registers.r[usize::from(index)] = value;
                Ok(Some(RegisterChange {
                    register: RegisterName::Address(index),
                    before,
                    after: value,
                }))
            }
            0x30..=0x37 => {
                let index = register - 0x30;
                let before = self.registers.n[usize::from(index)];
                self.registers.n[usize::from(index)] = value;
                Ok(Some(RegisterChange {
                    register: RegisterName::Offset(index),
                    before,
                    after: value,
                }))
            }
            _ => Err(DspError::UnsupportedRegisterTransfer {
                instruction: "MOVEC",
                register,
            }),
        }
    }
}

fn address_register_update_to_change(update: AddressRegisterUpdate) -> RegisterChange {
    RegisterChange {
        register: RegisterName::Address(update.register),
        before: update.before,
        after: update.after,
    }
}

fn pc_relative(pc: u32, displacement: i32) -> u32 {
    pc.wrapping_add_signed(displacement) & Word24::MASK
}

fn sign_extend_24(value: u32) -> i32 {
    let value = value & Word24::MASK;
    if value & 0x0080_0000 == 0 {
        value.cast_signed()
    } else {
        value.cast_signed() | !0x00ff_ffff
    }
}

fn sign_extend_word24(value: u32) -> i64 {
    let value = value & Word24::MASK;
    if value & 0x0080_0000 == 0 {
        i64::from(value)
    } else {
        i64::from(value) | !0x00ff_ffff_i64
    }
}

fn accumulator_bits(value: Accumulator) -> i64 {
    value.raw() & ACCUMULATOR_MASK
}

impl Default for Dsp56362 {
    fn default() -> Self {
        Self::new(DspConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AccumulatorChange, Dsp56362, DspConfig, ExecutionEffects, MemoryAccess, MemoryAccessKind,
        RegisterChange, RegisterName,
    };

    fn execute_parallel_without_move(
        dsp: &mut Dsp56362,
        alu: crate::ParallelAlu,
    ) -> ExecutionEffects {
        dsp.execute_parallel(crate::ParallelInstruction {
            alu,
            move_type: crate::ParallelMoveType::Pm0,
            move_operation: crate::ParallelMoveOperation::None,
            opcode: crate::Word24::new(0),
        })
        .unwrap()
    }

    #[test]
    fn loads_program_bytes_and_steps() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 4,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_bytes(0, &[0x00, 0x00, 0x00]).unwrap();

        let trace = dsp.step().unwrap();
        assert_eq!(trace.pc, 0);
        assert_eq!(trace.opcode.raw(), 0);
        assert_eq!(trace.cycles, 1);
        assert_eq!(dsp.registers().pc, 1);
    }

    #[test]
    fn clears_program_memory() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 2,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(1, &[crate::Word24::new(0x12_34_56)])
            .unwrap();

        dsp.clear_program_memory();

        assert_eq!(dsp.read_program(1).unwrap(), crate::Word24::default());
    }

    #[test]
    fn decodes_nop_during_step() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });

        let trace = dsp.step().unwrap();
        assert_eq!(trace.decoded.instruction, crate::Instruction::Nop);
        assert_eq!(trace.next_pc, 1);
        assert_eq!(trace.register_change, None);
        assert_eq!(trace.accumulator_change, None);
    }

    #[test]
    fn executes_movec_immediate_short_to_omr() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(0, &[crate::Word24::new(0x05_2a_ba)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().omr, 0x2a);
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Control(crate::ControlRegister::OperatingMode),
                before: 0,
                after: 0x2a,
            })
        );
    }

    #[test]
    fn executes_movec_immediate_short_to_sr() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(0, &[crate::Word24::new(0x05_ff_b9)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().sr.ccr(), 0xff);
        assert!(dsp.registers().sr.flag(crate::StatusFlag::Scaling));
        assert!(dsp.registers().sr.flag(crate::StatusFlag::Carry));
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Control(crate::ControlRegister::Status),
                before: 0,
                after: 0xff,
            })
        );
    }

    #[test]
    fn executes_movec_control_to_address_register() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().m[3] = 0x12_34_56;
        dsp.load_program_words(0, &[crate::Word24::new(0x04_63_a3)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().r[3], 0x12_34_56);
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Address(3),
                before: 0,
                after: 0x12_34_56,
            })
        );
    }

    #[test]
    fn executes_movec_address_register_to_control() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().r[3] = 0x65_43_21;
        dsp.load_program_words(0, &[crate::Word24::new(0x04_e3_bf)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().lc, 0x65_43_21);
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Control(crate::ControlRegister::LoopCounter),
                before: 0,
                after: 0x65_43_21,
            })
        );
    }

    #[test]
    fn executes_movec_x_memory_to_control_register() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 4,
            y_words: 1,
        });
        dsp.registers_mut().r[4] = 2;
        dsp.write_x(2, crate::Word24::new(0x12_34_56)).unwrap();
        dsp.load_program_words(0, &[crate::Word24::new(0x05_e4_39)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().sr.raw(), 0x12_34_56);
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Control(crate::ControlRegister::Status),
                before: 0,
                after: 0x12_34_56,
            })
        );
        assert_eq!(trace.address_register_change, None);
        assert_eq!(
            trace.memory_access,
            Some(MemoryAccess {
                space: crate::MemorySpaceKind::X,
                address: 2,
                kind: MemoryAccessKind::Read,
                value: crate::Word24::new(0x12_34_56),
            })
        );
    }

    #[test]
    fn executes_movec_control_register_to_y_memory_with_address_update() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 4,
        });
        dsp.registers_mut().omr = 0x42;
        dsp.registers_mut().r[5] = 1;
        dsp.registers_mut().n[5] = 2;
        dsp.load_program_words(0, &[crate::Word24::new(0x05_4d_7a)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.read_y(1).unwrap().raw(), 0x42);
        assert_eq!(dsp.registers().r[5], 3);
        assert_eq!(trace.register_change, None);
        assert_eq!(
            trace.address_register_change,
            Some(RegisterChange {
                register: RegisterName::Address(5),
                before: 1,
                after: 3,
            })
        );
        assert_eq!(
            trace.memory_access,
            Some(MemoryAccess {
                space: crate::MemorySpaceKind::Y,
                address: 1,
                kind: MemoryAccessKind::Write,
                value: crate::Word24::new(0x42),
            })
        );
    }

    #[test]
    fn executes_movec_short_absolute_x_memory_to_control_register() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 16,
            y_words: 1,
        });
        dsp.write_x(12, crate::Word24::new(0x00_ab_cd)).unwrap();
        dsp.load_program_words(0, &[crate::Word24::new(0x05_8c_39)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().sr.raw(), 0x00_ab_cd);
        assert_eq!(trace.next_pc, 1);
        assert_eq!(trace.extension_word, None);
        assert_eq!(
            trace.memory_access,
            Some(MemoryAccess {
                space: crate::MemorySpaceKind::X,
                address: 12,
                kind: MemoryAccessKind::Read,
                value: crate::Word24::new(0x00_ab_cd),
            })
        );
    }

    #[test]
    fn consumes_extension_word_for_movec_long_absolute() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 2,
            x_words: 16,
            y_words: 1,
        });
        dsp.write_x(10, crate::Word24::new(0x00_12_34)).unwrap();
        dsp.load_program_words(
            0,
            &[
                crate::Word24::new(0x05_f0_39),
                crate::Word24::new(0x00_00_0a),
            ],
        )
        .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().sr.raw(), 0x00_12_34);
        assert_eq!(trace.next_pc, 2);
        assert_eq!(trace.extension_word, Some(crate::Word24::new(0x00_00_0a)));
    }

    #[test]
    fn leaves_pc_on_faulting_instruction_when_execution_fails() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(0, &[crate::Word24::new(0x05_12_a8)])
            .unwrap();

        let error = dsp.step().unwrap_err();

        assert!(matches!(
            error,
            crate::DspError::UnsupportedRegisterTransfer {
                instruction: "MOVEC",
                register: 8,
            }
        ));
        assert_eq!(dsp.registers().pc, 0);
    }

    #[test]
    fn executes_move_register_to_register_for_address_registers() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().r[0] = 0x00_ca_fe;
        dsp.load_program_words(0, &[crate::Word24::new(0x20_02_11)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(dsp.registers().r[1], 0x00_ca_fe);
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Address(1),
                before: 0,
                after: 0x00_ca_fe,
            })
        );
    }

    #[test]
    fn executes_jmp_short() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(0, &[crate::Word24::new(0x0c_03_28)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.next_pc, 0x328);
        assert_eq!(dsp.registers().pc, 0x328);
        assert_eq!(trace.register_change, None);
        assert_eq!(trace.address_register_change, None);
    }

    #[test]
    fn executes_bra_short_positive_displacement() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().pc = 0x100;
        dsp.load_program_words(0x100, &[crate::Word24::new(0x05_0c_02)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.next_pc, 0x102);
        assert_eq!(dsp.registers().pc, 0x102);
        assert_eq!(trace.register_change, None);
    }

    #[test]
    fn executes_bra_short_negative_displacement() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().pc = 0x100;
        dsp.load_program_words(0x100, &[crate::Word24::new(0x05_0f_df)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.next_pc, 0x0ff);
        assert_eq!(dsp.registers().pc, 0x0ff);
    }

    #[test]
    fn executes_bra_long_with_extension_word() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().pc = 0x100;
        dsp.load_program_words(
            0x100,
            &[
                crate::Word24::new(0x0d_10_c0),
                crate::Word24::new(0xff_ff_fe),
            ],
        )
        .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.extension_word, Some(crate::Word24::new(0xff_ff_fe)));
        assert_eq!(trace.next_pc, 0x0fe);
        assert_eq!(dsp.registers().pc, 0x0fe);
    }

    #[test]
    fn executes_rts_from_system_stack_high() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().ssh = 0x123;
        dsp.registers_mut().sp = 2;
        dsp.registers_mut().sr = crate::StatusRegister::new(0x00_ab_cd);
        dsp.load_program_words(0, &[crate::Word24::new(0x00_00_0c)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.next_pc, 0x123);
        assert_eq!(dsp.registers().pc, 0x123);
        assert_eq!(dsp.registers().sp, 1);
        assert_eq!(dsp.registers().sr.raw(), 0x00_ab_cd);
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Control(crate::ControlRegister::StackPointer),
                before: 2,
                after: 1,
            })
        );
    }

    #[test]
    fn executes_rts_with_wrapping_stack_pointer_decrement() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().ssh = 0x123;
        dsp.load_program_words(0, &[crate::Word24::new(0x00_00_0c)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.next_pc, 0x123);
        assert_eq!(dsp.registers().sp, crate::Word24::MASK);
        assert_eq!(
            trace.register_change,
            Some(RegisterChange {
                register: RegisterName::Control(crate::ControlRegister::StackPointer),
                before: 0,
                after: crate::Word24::MASK,
            })
        );
    }

    #[test]
    fn executes_jmp_register_indirect() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().r[4] = 0x123;
        dsp.load_program_words(0, &[crate::Word24::new(0x0a_e4_80)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.next_pc, 0x123);
        assert_eq!(dsp.registers().pc, 0x123);
        assert_eq!(trace.address_register_change, None);
    }

    #[test]
    fn executes_jmp_absolute_with_extension_word() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 0x400,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(
            0,
            &[
                crate::Word24::new(0x0a_f0_80),
                crate::Word24::new(0x00_02_34),
            ],
        )
        .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(trace.extension_word, Some(crate::Word24::new(0x00_02_34)));
        assert_eq!(trace.next_pc, 0x234);
        assert_eq!(dsp.registers().pc, 0x234);
    }

    #[test]
    fn executes_parallel_accumulator_transfer() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().b = crate::Accumulator::new(0x1234);

        let effects = execute_parallel_without_move(
            &mut dsp,
            crate::ParallelAlu::TransferAccumulator {
                source: crate::AccumulatorRegister::B,
                destination: crate::AccumulatorRegister::A,
            },
        );

        assert_eq!(dsp.registers().a.raw(), 0x1234);
        assert_eq!(
            effects.accumulator_change,
            Some(AccumulatorChange {
                register: crate::AccumulatorRegister::A,
                before: 0,
                after: 0x1234,
            })
        );
    }

    #[test]
    fn executes_parallel_register_transfer() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().x[0] = 0x00_12_34;

        let effects = execute_parallel_without_move(
            &mut dsp,
            crate::ParallelAlu::TransferRegister {
                source: 4,
                destination: crate::AccumulatorRegister::B,
            },
        );

        assert_eq!(dsp.registers().b.raw(), 0x1234);
        assert_eq!(
            effects.accumulator_change,
            Some(AccumulatorChange {
                register: crate::AccumulatorRegister::B,
                before: 0,
                after: 0x1234,
            })
        );
    }

    #[test]
    fn executes_parallel_add_register() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().a = crate::Accumulator::new(4);
        dsp.registers_mut().x[0] = 3;

        let effects = execute_parallel_without_move(
            &mut dsp,
            crate::ParallelAlu::AddRegister {
                source: 4,
                destination: crate::AccumulatorRegister::A,
            },
        );

        assert_eq!(dsp.registers().a.raw(), 7);
        assert_eq!(
            effects.accumulator_change,
            Some(AccumulatorChange {
                register: crate::AccumulatorRegister::A,
                before: 4,
                after: 7,
            })
        );
    }

    #[test]
    fn executes_parallel_subtract_accumulator() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().a = crate::Accumulator::new(3);
        dsp.registers_mut().b = crate::Accumulator::new(10);

        let effects = execute_parallel_without_move(
            &mut dsp,
            crate::ParallelAlu::SubtractAccumulator {
                source: crate::AccumulatorRegister::A,
                destination: crate::AccumulatorRegister::B,
            },
        );

        assert_eq!(dsp.registers().b.raw(), 7);
        assert_eq!(effects.accumulator_change.unwrap().after, 7);
    }

    #[test]
    fn executes_parallel_maximum_into_b() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().a = crate::Accumulator::new(11);
        dsp.registers_mut().b = crate::Accumulator::new(7);

        let effects = execute_parallel_without_move(&mut dsp, crate::ParallelAlu::Maximum);

        assert_eq!(dsp.registers().b.raw(), 11);
        assert_eq!(effects.accumulator_change.unwrap().after, 11);
    }

    #[test]
    fn executes_parallel_logical_shift_right() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().b = crate::Accumulator::new(-1);

        let effects = execute_parallel_without_move(
            &mut dsp,
            crate::ParallelAlu::LogicalShiftRight {
                destination: crate::AccumulatorRegister::B,
            },
        );

        assert_eq!(dsp.registers().b.raw(), 0x007f_ffff_ffff_ffff);
        assert_eq!(
            effects.accumulator_change.unwrap().after,
            0x007f_ffff_ffff_ffff
        );
    }

    #[test]
    fn rejects_parallel_moves_until_execution_is_implemented() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.registers_mut().b = crate::Accumulator::new(0x1234);
        dsp.load_program_words(0, &[crate::Word24::new(0x54_00_01)])
            .unwrap();

        let error = dsp.step().unwrap_err();

        assert_eq!(error, crate::DspError::UnsupportedParallelMove);
        assert_eq!(dsp.registers().a.raw(), 0);
        assert_eq!(dsp.registers().pc, 0);
    }

    #[test]
    fn executes_bset_qq_peripheral_write() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 1,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(0, &[crate::Word24::new(0x01_00_6d)])
            .unwrap();

        let trace = dsp.step().unwrap();

        assert_eq!(
            trace.memory_access,
            Some(MemoryAccess {
                space: crate::MemorySpaceKind::Y,
                address: 0x00ff_ff80,
                kind: MemoryAccessKind::Write,
                value: crate::Word24::new(1 << 13),
            })
        );
        assert!(!dsp.registers().sr.flag(crate::StatusFlag::Carry));
    }

    #[test]
    fn executes_qq_bit_operations_with_carry_feedback() {
        let mut dsp = Dsp56362::new(DspConfig {
            program_words: 4,
            x_words: 1,
            y_words: 1,
        });
        dsp.load_program_words(
            0,
            &[
                crate::Word24::new(0x01_00_2d),
                crate::Word24::new(0x01_00_0d),
                crate::Word24::new(0x01_40_0d),
                crate::Word24::new(0x01_40_2d),
            ],
        )
        .unwrap();

        let set_trace = dsp.step().unwrap();
        assert_eq!(set_trace.memory_access.unwrap().value.raw(), 1 << 13);
        assert!(!dsp.registers().sr.flag(crate::StatusFlag::Carry));

        let clear_trace = dsp.step().unwrap();
        assert_eq!(clear_trace.memory_access.unwrap().value.raw(), 0);
        assert!(dsp.registers().sr.flag(crate::StatusFlag::Carry));

        let change_trace = dsp.step().unwrap();
        assert_eq!(change_trace.memory_access.unwrap().value.raw(), 1 << 13);
        assert!(!dsp.registers().sr.flag(crate::StatusFlag::Carry));

        let test_trace = dsp.step().unwrap();
        assert_eq!(
            test_trace.memory_access.unwrap().kind,
            MemoryAccessKind::Read
        );
        assert_eq!(test_trace.memory_access.unwrap().value.raw(), 1 << 13);
        assert!(dsp.registers().sr.flag(crate::StatusFlag::Carry));
    }
}
