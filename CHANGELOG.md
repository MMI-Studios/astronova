# Changelog

All notable changes to Astronova will be documented in this file.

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
