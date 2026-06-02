# Gearmulator Reference Notes

`https://github.com/dsp56300/gearmulator.git` is useful prior art for DSP56300
family synth emulation. Astronova is now GPL-3.0-or-later, so direct Rust ports
or adaptations can be used when they preserve applicable notices and attribution.

Initial reference points checked:

- The Waldorf microQ notes describe a 68k-managed DSP56362 boot path: a small
  boot program is loaded via HDI08, then command words load P/X/Y memory blocks,
  and a non-load command starts firmware execution.
- The Virus loader separates a boot ROM block from a command stream, copies the
  boot block into DSP P memory, feeds command words through HDI08 RX, then sets
  the DSP PC to the boot block offset.
- These examples support modeling Supernova II OS images as hardware firmware
  that must drive a DSP boot/load path, not as raw DSP program-memory images.

Near-term Astronova implications:

- Add an explicit Supernova OS image inspection path that searches for DSP load
  streams and command-like chunks across all provided OS BINs.
- Model enough HDI08 receive/transmit behavior for host-to-DSP boot loading.
- Keep `dsp56362` product-neutral where possible; Supernova-specific OS parsing
  and boot logic belongs in `astronova-core` or ROM tooling.
