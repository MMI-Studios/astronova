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

    if engine.firmware_mapping() == FirmwareMapping::ByteWideBootstrap {
        println!(
            "Boot stream loaded {} words at P:0x{:06x}",
            engine.boot_word_count().unwrap_or(0),
            engine.boot_start_address().unwrap_or(0)
        );
        println!(
            "Boot stream consumed {} bytes; {} trailing bytes remain in the firmware image",
            engine.boot_consumed_bytes().unwrap_or(0),
            engine.boot_trailing_bytes().unwrap_or(0)
        );
    }

    if engine.firmware_mapping() == FirmwareMapping::ExternalBootRom && args.steps > 0 {
        println!(
            "External EPROM boot mapping is not implemented yet; previewing raw EPROM bytes as packed 24-bit words."
        );
        let preview_words = (firmware.bytes().len() / 3).min(128 * 1024);
        let preview_len = preview_words * 3;
        engine
            .dsp_mut()
            .load_program_bytes(0, &firmware.bytes()[..preview_len])?;
        engine.dsp_mut().reset();
    }

    for _ in 0..args.steps {
        let trace = engine.step_instruction()?;
        println!(
            "pc=0x{:06x} opcode=0x{:06x} next=0x{:06x} decoded={:?} ext={:?} reg={:?} addr={:?} mem={:?}",
            trace.pc,
            trace.opcode.raw(),
            trace.next_pc,
            trace.decoded.instruction,
            trace.extension_word,
            trace.register_change,
            trace.address_register_change,
            trace.memory_access
        );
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
        FirmwareMapping::ByteWideBootstrap => "DSP56362 byte-wide bootstrap stream",
        FirmwareMapping::ExternalBootRom => "external EPROM image",
    }
}
