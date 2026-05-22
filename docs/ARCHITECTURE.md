# Architecture

Astronova is split into crates so the DSP56362 emulator can evolve and ship on
its own, while the Supernova II integration and binary targets stay separate.

## Crate Boundaries

`dsp56362` owns CPU-visible behavior only:

- 24-bit word representation.
- Program, X, and Y memory spaces.
- Register file and reset state.
- Instruction fetch, decode, and execution hooks.
- Reference-backed implementation status is tracked in
  `docs/DSP56362_IMPLEMENTATION.md`.

It must not know about Novation products, ROM file paths, audio plugins, UI, or
host-specific concerns.

`astronova-core` owns Supernova II machine behavior:

- Firmware image loading and validation.
- Mapping firmware into DSP program memory.
- Retaining byte-wide EPROM dumps until the Supernova II boot path is modeled.
- Future board-level memory maps, peripherals, DAC/audio routing, MIDI, and UI
  control surfaces.

`astronova-standalone` is an executable host for debugging and eventual desktop
use.

`astronova-rom` is a firmware characterization tool. It reports checksums,
entropy, byte distributions, repeated byte runs, candidate 24-bit word views,
and printable strings from user-provided ROM files.

`astronova-plugin` is the DAW-facing crate. Plugin format dependencies should be
kept here so the emulator crate remains reusable in other projects.

## Firmware Policy

No firmware should be committed to this repository. Runtime binaries should
require the user to provide their own ROM image.
