//! Standalone Astronova executable.

use std::{env, error::Error, path::PathBuf};

use astronova_core::{FirmwareImage, FirmwareMapping, SupernovaEngine};

#[derive(Debug, Default)]
struct Args {
    rom: Option<PathBuf>,
    steps: usize,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = parse_args(env::args().skip(1))?;
    let Some(rom_path) = args.rom else {
        print_usage();
        return Ok(());
    };

    let firmware = FirmwareImage::from_path(&rom_path)?;
    let mut engine = SupernovaEngine::from_firmware(&firmware)?;

    println!(
        "Loaded {} bytes of user-provided firmware from {} ({})",
        engine.firmware_size(),
        rom_path.display(),
        mapping_label(engine.firmware_mapping())
    );

    if engine.firmware_mapping() == FirmwareMapping::ExternalBootRom && args.steps > 0 {
        println!(
            "External EPROM boot mapping is not implemented yet; stepping the reset DSP image."
        );
    }

    for _ in 0..args.steps {
        let trace = engine.step_instruction()?;
        println!("pc=0x{:06x} opcode=0x{:06x}", trace.pc, trace.opcode.raw());
    }

    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, Box<dyn Error>> {
    let mut parsed = Args::default();
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--rom" => {
                let value = iter.next().ok_or("--rom requires a path")?;
                parsed.rom = Some(PathBuf::from(value));
            }
            "--steps" => {
                let value = iter.next().ok_or("--steps requires a count")?;
                parsed.steps = value.parse()?;
            }
            "--help" | "-h" => {
                print_usage();
            }
            _ => return Err(format!("unrecognized argument: {arg}").into()),
        }
    }

    Ok(parsed)
}

fn print_usage() {
    println!("Usage: astronova-standalone --rom <path-to-firmware> [--steps <count>]");
}

fn mapping_label(mapping: FirmwareMapping) -> &'static str {
    match mapping {
        FirmwareMapping::PackedProgramWords => "packed 24-bit program image",
        FirmwareMapping::ExternalBootRom => "external EPROM image",
    }
}
