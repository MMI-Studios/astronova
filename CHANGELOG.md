# Changelog

All notable changes to Astronova will be documented in this file.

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
