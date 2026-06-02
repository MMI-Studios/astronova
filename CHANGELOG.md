# Changelog

All notable changes to Astronova will be documented in this file.

## 0.1.4 - 2026-06-01

### Fixed

- Rejected unimplemented packed X/Y Supernova DSP analysis loads instead of silently writing their payloads as plain Y memory.
- Prevented ROM word-window inspection from panicking when a requested byte offset is at or past the end of the image.
- Cleared DSP program memory before standalone ROM-window analysis loads so traces cannot inherit stale firmware words.
- Prevented shared Supernova ROM-window extraction from panicking when standalone analysis receives an offset at or past EOF.
- Rejected decoded DSP parallel moves until their memory and address-register side effects are implemented.
- Corrected the DSP56362 implementation matrix to reflect accumulator tracing and initial logical `AND` execution.

## 0.1.3 - 2026-05-23

### Added

- Added DSP56300-backed `bra` short/long decoding and PC-relative execution.
- Added DSP56300-backed `rts` decoding and minimal `SSH`/`SP` return execution.
- Added large Novation Supernova OS image classification so full hardware firmware is not misloaded as a raw DSP bootstrap stream.
- Added 32-bit padded 24-bit word views to ROM inspection output for embedded firmware layout work.
- Added a reference-decoder-backed DSP lane scanner to `astronova-rom` for locating likely instruction regions inside Supernova OS images.
- Added a Supernova-specific firmware scanner crate for locating plausible host-fed DSP load command streams in OS EPROM images.
- Added Supernova DSP load candidate extraction previews and firmware-directory comparison output.
- Added runtime-facing reporting of the best Supernova DSP load candidate when loading OS EPROM images.
- Added an opt-in standalone analysis path for loading the best Supernova DSP candidate into DSP memory before tracing.
- Added ROM reference decode helpers plus initial typed placeholders for DSP parallel ALU/move and `bset qq` instruction forms seen in Supernova instruction-lane candidates.
- Added standalone analysis loading for arbitrary ROM word windows so strong instruction-lane candidates can be traced directly.
- Added X0/X1/Y0/Y1 register scaffolding, accumulator-change tracing, and first execution behavior for simple parallel accumulator/register ALU transfers.
- Added reference-backed parallel instruction extension-word length detection for mode-6 move forms.
- Added peripheral shadow execution for DSP `BSET`/`BCLR`/`BCHG`/`BTST` `qq` bit operations with carry flag feedback.
- Added richer parallel X/Y effective-address move classification in DSP traces.
- Added ROM instruction-lane scoring that penalizes invalid DSP56362 parallel move effective-address fields.
- Added initial accumulator execution for parallel `ADD` register, `SUB` accumulator, `MAX`, and logical shift-right forms.
- Added GPL-3.0-or-later licensing and attribution notices to allow direct Gearmulator-derived Rust ports.

## 0.1.2 - 2026-05-22

### Fixed

- Stripped non-whitespace control characters from `astronova-docs` extracted reference text before whitespace normalization.
- Guarded DSP56362 linear effective-address resolution against out-of-range direct register variants.
- Preserved the faulting DSP program counter when instruction execution returns an error.
- Fixed the local reference README table so standard Markdown renderers display it correctly.

## 0.1.1 - 2026-05-22

### Added

- Added `astronova-rom` for firmware ROM characterization.
- Added DSP56362 reference tracking and implementation checklist documentation.
- Added a local reference manifest for DSP56362 and Supernova II PDF sources.
- Added `astronova-docs` for local PDF reference inspection.
- Added DSP status register helpers, accumulator scaffolding, and a typed instruction decoder skeleton.
- Confirmed DSP56300 CCR bit positions and added typed `nop`/compact `movec` decoder cases.
- Added execution for compact `movec` immediate/control and control/R/N register transfers.
- Added instruction trace metadata for next PC and primary register writes.
- Added effective-address decoding and linear R/N address-generation helpers.
- Added decode and execution support for X/Y memory-control `movec` forms with memory-access and address-writeback tracing.
- Added short absolute memory-control `movec`, extension-word fetch tracing, simple R/N register `move`, and standalone raw EPROM preview tracing.
- Added DSP56362 mode-1 byte-wide bootstrap stream mapping for Supernova II EPROM images.
- Added bootstrap stream byte accounting to the standalone target and DSP56362 bootstrap header reporting to `astronova-rom`.
- Added DSP56300-backed `jmp` short/effective-address decoding and PC-changing execution.

## 0.1.0 - 2026-05-13

### Added

- Created the Rust workspace layout for the Astronova emulator project.
- Added the distributable `dsp56362` crate for the Motorola DSP56362 emulation core.
- Added `astronova-core` for Supernova II firmware loading and machine-level integration.
- Added `astronova-standalone` for the standalone executable target.
- Added `astronova-plugin` as the DAW/plugin binary boundary.
- Added firmware handling that requires user-provided ROM images and keeps firmware files out of source control.
- Added npm scripts for workspace build, test, check, format, clippy, run, and version management.
- Added version synchronization across `package.json`, `package-lock.json`, Cargo workspace metadata, and the README badge.
- Added project architecture documentation.
