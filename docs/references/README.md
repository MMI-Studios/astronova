# Reference Material

This directory is reserved for local reference notes and source manifests used
while implementing the DSP56362 and Supernova II board model.

Do not commit copyrighted manuals, firmware dumps, schematics, or service
documents unless their license explicitly permits redistribution. Prefer adding
short notes that identify the source, revision, and which emulator behavior it
informs.

Local PDFs can be placed in `docs/references/local/`. That directory is ignored
by git except for `.gitkeep`; track document identity and implementation use in
`docs/references/MANIFEST.md`.

## Needed References

| ------------------------------------------------------------------------------------------------------------------------- |
| Reference                                       | Purpose                                                  | Local Status |
| ----------------------------------------------- | -------------------------------------------------------- | ------------ |
| Motorola DSP56300 Family Manual                 | Core architecture, instruction set, addressing           | Needed       |
|                                                 | modes, status bits, interrupt flow, and cycle behavior.  |              |
| ------------------------------------------------------------------------------------------------------------------------- |
| Motorola DSP56362 Technical Data / User Manual  | DSP56362-specific memory map, peripherals, boot modes,   | Needed       |
|                                                 | and electrical integration details.                      |              |
| ------------------------------------------------------------------------------------------------------------------------- |
| Novation Supernova II service or hardware notes | External ROM wiring, board memory map, codec/DAC path,   | Needed       |
|                                                 | MIDI/control surface integration, and glue logic.        |              |
| ------------------------------------------------------------------------------------------------------------------------- |
| Supernova II firmware EPROM pack notes          | Firmware version identification and checksum convention. | Present      |
| ------------------------------------------------------------------------------------------------------------------------- |

See `MANIFEST.md` for the current local PDF inventory.

To inspect local PDFs without committing extracted text, run:

```powershell
npm run docs:inspect
```

## Source Note Template

```text
Source:
Revision/date:
Redistribution allowed: yes/no/unknown
Relevant sections:
Notes:
```
