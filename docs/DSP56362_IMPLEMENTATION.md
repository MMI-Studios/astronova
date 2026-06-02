# DSP56362 Implementation Plan

This document tracks emulator implementation work that should happen inside the
product-neutral `dsp56362` crate.

## Ground Rules

- Keep the crate independent of Novation and Supernova II behavior.
- Model CPU-visible state first: registers, memory spaces, status bits,
  addressing modes, instruction decoding, and cycle accounting.
- Keep board integration, external EPROM mapping, MIDI, audio codecs, display,
  and control-surface behavior in `astronova-core`.
- Add instruction-level tests before relying on firmware execution as proof.

## Documentation Targets

Before implementing detailed behavior, confirm each area against local reference
material listed in `docs/references/README.md`.

| Area | Status | Notes |
| --- | --- | --- |
| Core register file | Started | Initial register structure exists; CCR bit positions confirmed from the DSP56300 family manual. |
| P/X/Y memory spaces | Started | Basic word-addressed memory exists; address wrapping and special regions still needed. |
| 24-bit data words | Started | `Word24` exists; signed/fractional helpers still needed. |
| Accumulators | Started | 56-bit accumulator scaffolding exists; arithmetic/flag behavior still needed. |
| Address generation unit | Started | Effective-address decoding and linear R/N arithmetic exist for the common register-indirect forms. |
| Modifier/address arithmetic | Started | Linear 24-bit updates exist; modulo/reverse-carry behavior still needs reference-backed implementation. |
| Instruction decoder | Started | Typed decoder skeleton exists with `nop`, compact `movec` register/register, compact `movec` immediate-short/control-register, memory/control `movec`, simple R/N `move`, and unknown opcode handling. |
| Execution trace | Started | Instruction traces include extension words, next PC, primary register change, accumulator-side effects, address-register writeback, and primary memory access. |
| ALU/MAC execution | Started | Simple parallel accumulator/register transfers, `ADD` register, `SUB` accumulator, `MAX`, logical shift-right, and `ParallelAlu::AndRegister` execute; flags, saturation, rounding, MAC, and full parallel move behavior still need work. |
| Program control | Started | `JMP` short/effective-address forms, `BRA` short/long forms, and minimal `RTS` top-of-stack returns execute; conditional branches, loops, interrupts, and exception flow still needed. |
| Peripherals | Not started | DSP56362-specific timers, host/serial interfaces, PLL, bootstrap behavior. |
| Cycle accounting | Not started | Needed for audio timing and peripheral scheduling. |

## Instruction Family Checklist

The exact opcode masks should be filled in only after checking the DSP56300
family manual and DSP56362-specific notes.

| Family | Examples | Status | First Tests To Add |
| --- | --- | --- | --- |
| No-op/control | `nop`, `debug`, stop/wait-style control | Started | PC advance and halted/wait state transitions. |
| Register transfer | `move`, `movec`, `movem`, `movep` | Started | Compact `movec` immediate/control, control/R/N register transfers, X/Y memory/control transfers, short absolute memory/control transfers, and simple R/N `move` register transfers execute. |
| Parallel moves | X/Y/P moves attached to ALU ops | Started | X/Y effective-address move classification exists in traces; execution and latch timing still need implementation. |
| Integer ALU | `add`, `sub`, `cmp`, `neg`, `abs` | Started | Initial parallel `ADD` register, `SUB` accumulator, and `MAX` result behavior exists; carry, overflow, zero, and negative flags still need reference-backed work. |
| Logical ALU | `and`, `or`, `eor`, `not` | Started | Initial `ParallelAlu::AndRegister` result behavior exists; status flag updates and remaining logical operations still need work. |
| Shifts/rotates | `asl`, `asr`, `lsl`, `lsr`, rotate variants | Started | Initial logical shift-right accumulator behavior exists; carry/extension behavior and sign handling still need work. |
| Multiply/MAC | `mpy`, `mac`, `macr`, multiply variants | Not started | Accumulator width, rounding, saturation, flags. |
| Bit manipulation | `bset`, `bclr`, `bchg`, `btst` | Started | Peripheral `qq` targets execute against X/Y shadow registers with carry feedback; memory/register targets still need implementation. |
| Branch/control flow | `jmp`, `jsr`, `rts`, conditional branches | Started | Short/effective-address `JMP`, short/long `BRA`, and minimal `RTS` PC changes execute; fuller stack behavior and condition evaluation still needed. |
| Hardware loops | `do`, `rep`, loop registers | Not started | Loop setup, end address, counter behavior. |
| Interrupt/exception | `rti`, interrupt entry, priority handling | Not started | Status stacking and vector fetch behavior. |
| Bootstrap/peripheral access | boot ROM/peripheral-mapped ops | Started | `astronova-core` recognizes DSP56362 mode-1 byte-wide bootstrap streams; host/peripheral boot paths still needed. |

## Milestones

1. Confirm status register bit positions from the family manual. Done for CCR.
2. Implement and test no-op/control and simple register-transfer instructions. Started with `nop`, compact/memory `movec`, and simple R/N `move` decode/execution forms.
3. Implement address generation modes needed by firmware startup. Started with
   `MMMRRR` effective-address decoding and linear R/N update behavior.
4. Add a trace mode that records PC, opcode, decoded instruction, memory access,
   register changes, and cycle count. Started for next PC, primary register
   writes, address-register writeback, and memory accesses.
5. Revisit Supernova II EPROM boot mapping once the reset/bootstrap behavior is
   grounded in references.

## Confirmed DSP56300 Family Manual Anchors

- `SR` is a 24-bit register split as `EMR:MR:CCR`; `CCR` occupies bits 7 through 0.
- The `CCR` bit order is `S L E U N Z V C` from bit 7 down to bit 0.
- `NOP` is encoded as `0x000000` and leaves condition-code bits unchanged.
- The compact `MOVEC` register/register form uses the fixed pattern
  `00000100W1eeeeee101ddddd`.
- The compact `MOVEC #xx,D1` form uses the fixed pattern
  `00000101iiiiiiii101ddddd`.
- The `MOVEC [X/Y]:ea,D1` and `MOVEC S1,[X/Y]:ea` form uses the fixed
  pattern `00000101W1MMMRRR0S1ddddd`.
- The `MOVEC [X/Y]:aa,D1` and `MOVEC S1,[X/Y]:aa` form uses the fixed
  pattern `00000101W0aaaaaa0S1ddddd`.
- Register-to-register `MOVE` uses `001000eeeeeddddd`; only R/N register
  execution is currently modeled.
- Short `JMP xxx` uses `000011000000aaaaaaaaaaaa`; the 12-bit address is
  zero-extended into the destination PC.
- Effective-address `JMP ea` uses `0000101011MMMRRR10000000`; absolute
  addressing consumes one extension word.
- Short `BRA xxx` uses `00000101000011aaaa0aaaaa`; the 9-bit displacement is
  sign-extended and added to the current PC.
- Long `BRA xxxx` uses `000011010001000011000000` plus a signed 24-bit
  extension-word displacement added to the current PC.
- `RTS` uses `000000000000000000001100`; it loads `PC` from `SSH`,
  decrements `SP`, and leaves `SR` unchanged.
- Table 12-13 defines the common `MMMRRR` effective-address encodings used by
  move forms; the emulator currently resolves their linear R/N behavior only.

## Supernova II ROM Preview

The DSP56362 manual describes mode 1 as a byte-wide external memory bootstrap:
three bytes for word count, three bytes for start address, then three bytes per
24-bit program word, all least-significant byte first. `astronova-core` now
recognizes that stream shape for the Supernova II 1 MiB EPROM dumps.

Observed Supernova II Rack/Keyboard images begin with a mode-1 stream that loads
`0x020000` words starting at `P:0x000014`, but the larger 1 MiB Novation OS
images also contain ASCII product metadata and have an exact whole-file ratio
of eight bytes per declared word. That means we should treat them as full
Supernova II OS EPROM images whose board-level boot path still needs modeling,
not as a raw DSP56362 mode-1 byte stream.

`astronova-core` now keeps large Novation-marked OS images out of direct DSP
execution until the DSP load path is identified. `astronova-rom` prints 32-bit
padded 24-bit word views alongside the original 3-byte views, because the early
ROM bytes include repeated `00 00 03 28` records that the old 3-byte
interpretation turned into rotating pseudo-opcodes such as `0x002803`,
`0x280300`, `0x030000`, and `0x000028`.

`astronova-rom --scan-dsp` also uses a reference decoder in the inspection tool
only to rank candidate 24-bit lanes inside the OS image. The product-neutral
`dsp56362` crate remains independent; the scanner is a discovery aid for finding
the DSP load stream and entry path faster.

The new `astronova-supernova` crate adds a Supernova-specific DSP load-stream
scanner beside that generic instruction-lane scan. It looks for host command
runs shaped like `command/address/size/data...` blocks across 24-bit and
32-bit-padded word views, following the same broad DSP boot/load pattern seen in
Gearmulator's Virus and microQ research. Current hits should be treated as
candidate offsets only until we confirm the Supernova board loader semantics.
The comparison command `npm run rom:compare-supernova` currently finds matching
24-bit big-endian candidate streams across the Rack and Keyboard OS images, and
the standalone target can opt into loading the best candidate for trace analysis
with `--load-dsp-candidate`.

`astronova-rom --decode-window <rom> <offset> <view> <count>` can decode a
specific ROM word lane with the reference decoder. The DSP lane scanner now
also uses the in-tree DSP56362 decoder to penalize windows that contain reserved
parallel-move effective-address fields. For Rack OS V2.0, the scanner currently
prefers cleaner `32be-high24@0` windows around byte `0x00d3c0`; the earlier
`0x009bc0` window remains useful for `BSET Y:qq` and extension-word testing but
contains reserved parallel move forms that make it less likely to be a clean
entry lane.
