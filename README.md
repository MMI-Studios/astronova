# Astronova

![Static Badge](https://img.shields.io/badge/Version-0.1.3-orange)

Astronova is a Rust workspace for building a Novation Supernova II emulator around a distributable Motorola DSP56362 emulation crate.

The project does not include firmware ROMs. End users must provide their own legally obtained Supernova II firmware image at runtime.

## License

Astronova is licensed under the GNU General Public License, version 3 or later.
See `COPYING` for the full license text.

This project may directly port or adapt DSP56300-family emulator behavior from
Gearmulator by The Usual Suspects. Gearmulator is GPLv3 licensed and available
at <https://github.com/dsp56300/gearmulator>. See `NOTICE.md` for attribution
and third-party reference notes.

## Workspace

- `crates/dsp56362`: standalone Motorola DSP56362 emulation crate.
- `crates/astronova-core`: Supernova II runtime that loads firmware and owns the DSP instance.
- `crates/astronova-standalone`: command-line/standalone executable target.
- `crates/astronova-plugin`: plugin binary crate boundary for DAW-facing formats.
- `crates/astronova-rom`: firmware ROM characterization command.
- `crates/astronova-docs`: local reference PDF inspection command.

## Current Status

This is an architectural scaffold, not a finished synthesizer emulator. The DSP crate currently provides typed 24-bit words, Harvard memory spaces, register state, firmware program loading, reset, and instruction stepping hooks. The core crate detects byte-wide EPROM dumps separately from packed 24-bit program images. The next major body of work is implementing the DSP56362 instruction decoder, peripherals, timing, boot mapping, and Supernova II-specific board integration.

## Build

```powershell
cargo build --workspace
```

Or use the root npm scripts:

```powershell
npm run build
npm test
npm run verify
```

## Run

```powershell
cargo run -p astronova-standalone -- --rom .\firmware\supernova2.bin --steps 16
```

With npm:

```powershell
npm run run -- --rom .\firmware\supernova2.bin --steps 16
```

## ROM Inspection

Use the ROM inspection tool to characterize a user-provided firmware image before
implementing boot mapping or instruction decoding:

```powershell
npm run rom:inspect -- ".\firmware\Supernova II Rack OS V2.0 0x03CEE713.BIN"
```

The report includes size, checksums, entropy, common byte values, repeated byte
runs, candidate 24-bit word views, and printable ASCII strings. The binary also
accepts explicit flags when run directly through Cargo:

```powershell
cargo run -p astronova-rom -- --rom ".\firmware\Supernova II Rack OS V2.0 0x03CEE713.BIN" --words 16
```

## DSP56362 Work Plan

Reference needs and implementation status for the DSP emulator are tracked in
`docs/DSP56362_IMPLEMENTATION.md` and `docs/references/README.md`.

Local reference PDFs can be inspected with:

```powershell
npm run docs:inspect
```

## Versioning

The root `package.json` version drives every tracked project version:

```powershell
npm run version
```

With no argument, this bumps the patch version, for example `0.1.0` to `0.1.1`,
then updates `package-lock.json`, `workspace.package.version`, and the README
badge. You can also set an exact version or choose the bump size:

```powershell
npm run version 0.2.0
npm run version:minor
npm run version:major
```

To resync tracked files without incrementing, run:

```powershell
npm run version:sync
```

## Plugin Target

The `astronova-plugin` crate is intentionally thin for now. It builds as an `rlib` and `cdylib`, giving the project a stable place to add CLAP/VST3 wrappers without coupling plugin framework code to the DSP emulator crate.
