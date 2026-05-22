# Local Reference Manifest

This manifest tracks local-only PDF references used to implement the DSP56362
emulator and Supernova II integration. The files listed here are intentionally
not committed unless their licenses explicitly permit redistribution.

## Local PDFs

| File | Size | Likely Contents | Current Use | Status |
| --- | ---: | --- | --- | --- |
| `56300fm.pdf` | 9,012,865 bytes | DSP56300 Family Manual | Core architecture, instruction set, addressing modes, status bits, interrupt flow, cycle behavior. | Identified; needs section mapping |
| `DSP56362UM.pdf` | 4,623,606 bytes | DSP56362 User Manual | DSP56362-specific memory map, boot modes, peripherals, host interface, timers, reset behavior. | Identified; needs section mapping |
| `DSP56362.PDF` | 2,999,793 bytes | DSP56362 datasheet/reference mirrored by Alldatasheet | Device block diagram, pins/signals, external memory expansion, interrupt/mode control, serial audio, timer, host interface. | Identified; cross-check against user manual |
| `DSP56362P.pdf` | 268,152 bytes | DSP56362 product brief | Quick feature overview, block diagram, surround decoder functionality. | Identified; use for overview only |
| `314-68865.pdf` | 434,067 bytes | DSPD56362EVM User's Manual | Evaluation module setup, upgrade/demo instructions, EVM-specific context. | Identified; lower priority |
| `f80405.pdf` | 1,698,148 bytes | Novation Supernova II document from Manualslib | Supernova II user-facing reference; may help identify front-panel/MIDI behavior but probably not low-level board wiring. | Identified; lower priority |

## Current Inspector Findings

`npm run docs:inspect -- 500` currently finds:

- `56300fm.pdf`: strong hits for instruction, interrupt, ESSI, DSP56300, PLL,
  addressing, boot/bootstrap, and status-register sections.
- `DSP56362UM.pdf`: strong hits for timer, interrupt, serial, boot/bootstrap,
  host interface, ESSI, PLL, reset-register tables, and HI08 interrupt
  structure.
- `DSP56362.PDF`: hits for DSP56362 block diagram, enhanced serial audio
  interface, timer, external address bus, serial host interface, and
  interrupt/mode control.

## Extraction Notes

Use the local docs inspection command to extract concise, uncommitted summaries:

```powershell
npm run docs:inspect
```

The command reads PDFs from `docs/references/local/` by default and scans for
PDF metadata strings, readable embedded ASCII/UTF-16 text, keyword hits, and a
short preview. Full text extraction or OCR is still needed if a document stores
page text in compressed streams or scanned images.

## Review Checklist

- Identify exact title, revision, and date for each PDF.
- Mark redistribution permission as allowed, denied, or unknown.
- Map relevant sections into `docs/DSP56362_IMPLEMENTATION.md`.
- Add opcode masks and decode priorities only after confirming them from the
  family manual.
- Add DSP56362 boot mode and peripheral notes before implementing Supernova II
  EPROM boot mapping.
