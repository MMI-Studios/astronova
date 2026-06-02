//! Standalone Astronova executable.

use std::{env, error::Error, path::PathBuf};

use astronova_core::{FirmwareImage, FirmwareMapping, SupernovaEngine};
use astronova_supernova::{WordFormat, WordView};

#[derive(Debug, Default)]
struct Args {
    rom: Option<PathBuf>,
    steps: usize,
    load_dsp_candidate: bool,
    load_window: Option<LoadWindow>,
}

#[derive(Debug)]
struct LoadWindow {
    byte_offset: usize,
    view: WordView,
    words: usize,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = parse_args(env::args().skip(1))?;
    let Some(rom_path) = &args.rom else {
        print_usage();
        return Ok(());
    };

    let firmware = FirmwareImage::from_path(rom_path)?;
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
    if let Some(candidate) = engine.supernova_dsp_load_candidate() {
        println!(
            "Best Supernova DSP load candidate: 0x{:06x}..0x{:06x}, blocks={}, data_words={}, score={}, extracted_writes={}, extracted_words={}, entry={}",
            candidate.byte_offset,
            candidate.end_byte_offset,
            candidate.block_count,
            candidate.data_word_count,
            candidate.score,
            candidate.extracted_write_count,
            candidate.extracted_word_count,
            format_entry(candidate.entry_point)
        );
    }

    if args.steps > 0 && !prepare_analysis_program(&args, &firmware, &mut engine)? {
        return Ok(());
    }

    for _ in 0..args.steps {
        let trace = engine.step_instruction()?;
        println!(
            "pc=0x{:06x} opcode=0x{:06x} next=0x{:06x} decoded={:?} ext={:?} reg={:?} acc={:?} addr={:?} mem={:?}",
            trace.pc,
            trace.opcode.raw(),
            trace.next_pc,
            trace.decoded.instruction,
            trace.extension_word,
            trace.register_change,
            trace.accumulator_change,
            trace.address_register_change,
            trace.memory_access
        );
    }

    Ok(())
}

fn prepare_analysis_program(
    args: &Args,
    firmware: &FirmwareImage,
    engine: &mut SupernovaEngine,
) -> Result<bool, Box<dyn Error>> {
    if let Some(window) = &args.load_window {
        let words = astronova_supernova::extract_view_words(
            firmware.bytes(),
            window.view,
            window.byte_offset,
            window.words,
        )
        .into_iter()
        .map(dsp56362::Word24::new)
        .collect::<Vec<_>>();
        engine.dsp_mut().clear_program_memory();
        engine.dsp_mut().load_program_words(0, &words)?;
        engine.dsp_mut().reset();
        println!(
            "Loaded ROM window byte=0x{:06x} view={} words={} into DSP P:0 for analysis.",
            window.byte_offset,
            describe_view(window.view),
            words.len()
        );
        return Ok(true);
    }

    match engine.firmware_mapping() {
        FirmwareMapping::ExternalBootRom => {
            println!(
                "External EPROM boot mapping is not implemented yet; previewing raw EPROM bytes as packed 24-bit words."
            );
            let preview_words = (firmware.bytes().len() / 3).min(128 * 1024);
            let preview_len = preview_words * 3;
            engine
                .dsp_mut()
                .load_program_bytes(0, &firmware.bytes()[..preview_len])?;
            engine.dsp_mut().reset();
            Ok(true)
        }
        FirmwareMapping::SupernovaOsImage if args.load_dsp_candidate => {
            if engine
                .load_supernova_dsp_candidate_for_analysis()?
                .is_some()
            {
                println!(
                    "Loaded best Supernova DSP candidate into DSP memory for analysis; stream is not yet a confirmed board boot path."
                );
                Ok(true)
            } else {
                println!("No Supernova DSP candidate available for analysis tracing.");
                Ok(false)
            }
        }
        FirmwareMapping::SupernovaOsImage => {
            println!(
                "Supernova OS images need the board DSP boot/load path before DSP instruction tracing; skipping trace."
            );
            Ok(false)
        }
        _ => Ok(true),
    }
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
            "--load-dsp-candidate" => {
                parsed.load_dsp_candidate = true;
            }
            "--load-window" => {
                let byte_offset =
                    parse_usize(&iter.next().ok_or("--load-window requires an offset")?)?;
                let view = parse_word_view(&iter.next().ok_or("--load-window requires a view")?)?;
                let words =
                    parse_usize(&iter.next().ok_or("--load-window requires a word count")?)?;
                parsed.load_window = Some(LoadWindow {
                    byte_offset,
                    view,
                    words,
                });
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
    println!(
        "Usage: astronova-standalone --rom <path-to-firmware> [--steps <count>] [--load-dsp-candidate] [--load-window <byte-offset> <view> <words>]"
    );
}

fn mapping_label(mapping: FirmwareMapping) -> &'static str {
    match mapping {
        FirmwareMapping::PackedProgramWords => "packed 24-bit program image",
        FirmwareMapping::ByteWideBootstrap => "DSP56362 byte-wide bootstrap stream",
        FirmwareMapping::SupernovaOsImage => "Supernova II OS EPROM image",
        FirmwareMapping::ExternalBootRom => "external EPROM image",
    }
}

fn format_entry(entry: Option<u32>) -> String {
    entry.map_or_else(|| "<none>".to_owned(), |entry| format!("0x{entry:06x}"))
}

fn parse_usize(value: &str) -> Result<usize, Box<dyn Error>> {
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        Ok(usize::from_str_radix(hex, 16)?)
    } else {
        Ok(value.parse()?)
    }
}

fn parse_word_view(value: &str) -> Result<WordView, Box<dyn Error>> {
    let Some((format, rest)) = value.split_once('@') else {
        return Err("view must look like 24be@0, 24le@1, 32be-low24@2, or 32be-high24@3".into());
    };
    let offset = parse_usize(rest)?;
    let (stride, format) = match format {
        "24be" => (3, WordFormat::BigEndian24),
        "24le" => (3, WordFormat::LittleEndian24),
        "32be-low24" => (4, WordFormat::BigEndian32Low24),
        "32be-high24" => (4, WordFormat::BigEndian32High24),
        _ => return Err(format!("unknown view format: {format}").into()),
    };
    if offset >= stride {
        return Err(format!("view offset {offset} must be less than stride {stride}").into());
    }
    Ok(WordView {
        stride,
        offset,
        format,
    })
}

fn describe_view(view: WordView) -> String {
    format!(
        "{} stride={} offset={}",
        view.format.label(),
        view.stride,
        view.offset
    )
}
