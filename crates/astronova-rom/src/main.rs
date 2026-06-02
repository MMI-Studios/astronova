//! ROM inspection command for Astronova firmware characterization.

use std::{
    env,
    error::Error,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

const DEFAULT_STRING_MIN: usize = 6;
const DEFAULT_RUN_MIN: usize = 32;
const DEFAULT_WORD_COUNT: usize = 12;
const DSP_SCAN_WINDOW_WORDS: usize = 128;
const DSP_SCAN_STEP_WORDS: usize = 16;
const DSP_SCAN_RESULTS: usize = 8;

#[derive(Debug)]
struct Args {
    rom: Option<PathBuf>,
    compare_supernova: Option<PathBuf>,
    decode_words: Vec<u32>,
    decode_windows: Vec<DecodeWindow>,
    string_min: usize,
    run_min: usize,
    word_count: usize,
    scan_dsp: bool,
}

#[derive(Debug)]
struct DecodeWindow {
    rom: PathBuf,
    byte_offset: usize,
    view: WordView,
    count: usize,
}

#[derive(Debug, Clone, Copy)]
struct WordView {
    stride: usize,
    offset: usize,
    format: WordFormat,
}

#[derive(Debug, Clone, Copy)]
enum WordFormat {
    BigEndian24,
    LittleEndian24,
    BigEndian32Low24,
    BigEndian32High24,
}

#[derive(Debug, Clone, Copy)]
struct DspScanHit {
    view: WordView,
    byte_offset: usize,
    score: usize,
    known_count: usize,
    nonzero_count: usize,
    invalid_parallel_moves: usize,
}

#[derive(Debug, Clone, Copy)]
struct Run {
    value: u8,
    start: usize,
    len: usize,
}

#[derive(Debug, Clone)]
struct AsciiString {
    start: usize,
    value: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = parse_args(env::args().skip(1))?;

    if let Some(path) = &args.compare_supernova {
        print_supernova_comparison(path)?;
    }

    if !args.decode_words.is_empty() {
        print_decoded_words(&args.decode_words);
    }

    for window in &args.decode_windows {
        print_decoded_window(window)?;
    }

    if let Some(rom) = &args.rom {
        let bytes = fs::read(rom)?;
        print_report(&args, rom, &bytes);
    }

    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, Box<dyn Error>> {
    let mut rom = None;
    let mut compare_supernova = None;
    let mut decode_words = Vec::new();
    let mut decode_windows = Vec::new();
    let mut string_min = DEFAULT_STRING_MIN;
    let mut run_min = DEFAULT_RUN_MIN;
    let mut word_count = DEFAULT_WORD_COUNT;
    let mut scan_dsp = false;
    let mut positional = Vec::new();
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--rom" => {
                let value = iter.next().ok_or("--rom requires a path")?;
                rom = Some(PathBuf::from(value));
            }
            "--strings-min" => {
                let value = iter.next().ok_or("--strings-min requires a byte count")?;
                string_min = value.parse()?;
            }
            "--runs-min" => {
                let value = iter.next().ok_or("--runs-min requires a byte count")?;
                run_min = value.parse()?;
            }
            "--words" => {
                let value = iter.next().ok_or("--words requires a count")?;
                word_count = value.parse()?;
            }
            "--scan-dsp" => {
                scan_dsp = true;
            }
            "--compare-supernova" => {
                let value = iter.next().ok_or("--compare-supernova requires a path")?;
                compare_supernova = Some(PathBuf::from(value));
            }
            "--decode-word" => {
                let value = iter.next().ok_or("--decode-word requires a 24-bit word")?;
                decode_words.push(parse_word24(&value)?);
            }
            "--decode-window" => {
                let path = PathBuf::from(iter.next().ok_or("--decode-window requires a ROM path")?);
                let byte_offset =
                    parse_usize(&iter.next().ok_or("--decode-window requires an offset")?)?;
                let view = parse_word_view(&iter.next().ok_or("--decode-window requires a view")?)?;
                let count = parse_usize(&iter.next().ok_or("--decode-window requires a count")?)?;
                decode_windows.push(DecodeWindow {
                    rom: path,
                    byte_offset,
                    view,
                    count,
                });
            }
            "--help" | "-h" => {
                print_usage();
                std::process::exit(0);
            }
            _ if arg.starts_with('-') => return Err(format!("unrecognized argument: {arg}").into()),
            _ => positional.push(arg),
        }
    }

    if rom.is_none() {
        rom = positional.first().map(PathBuf::from);
    }

    if let Some(value) = positional.get(1) {
        word_count = value.parse()?;
    }

    if let Some(value) = positional.get(2) {
        string_min = value.parse()?;
    }

    if let Some(value) = positional.get(3) {
        run_min = value.parse()?;
    }

    if rom.is_none()
        && compare_supernova.is_none()
        && decode_words.is_empty()
        && decode_windows.is_empty()
    {
        print_usage();
        return Err("--rom is required".into());
    }

    Ok(Args {
        rom,
        compare_supernova,
        decode_words,
        decode_windows,
        string_min,
        run_min,
        word_count,
        scan_dsp,
    })
}

fn print_usage() {
    println!(
        "Usage: astronova-rom --rom <path> [--strings-min <bytes>] [--runs-min <bytes>] [--words <count>] [--scan-dsp]"
    );
    println!("       astronova-rom --compare-supernova <firmware-dir>");
    println!("       astronova-rom --decode-word <hex-or-decimal-word>");
    println!("       astronova-rom --decode-window <rom> <byte-offset> <view> <count>");
    println!("       astronova-rom <path> [words] [strings-min] [runs-min]");
}

fn parse_word24(value: &str) -> Result<u32, Box<dyn Error>> {
    let word = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16)?
    } else {
        value.parse()?
    };
    Ok(word & 0x00ff_ffff)
}

fn print_decoded_words(words: &[u32]) {
    println!("DSP56300 reference decode");
    for word in words {
        println!("  0x{word:06x}: {:?}", dsp56300_core::decode::decode(*word));
    }
    println!();
}

fn print_decoded_window(window: &DecodeWindow) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(&window.rom)?;
    let words = view_words(&bytes, window.view, window.byte_offset, window.count);

    println!("DSP56300 reference decode window");
    println!(
        "ROM: {} byte=0x{:06x} view={} count={}",
        window.rom.display(),
        window.byte_offset,
        describe_view(window.view),
        window.count
    );
    for (index, word) in words.iter().copied().enumerate() {
        println!(
            "  P:+0x{index:04x} byte=0x{byte_offset:06x} word=0x{word:06x} {:?}",
            dsp56300_core::decode::decode(word),
            byte_offset = window.byte_offset + index * window.view.stride
        );
    }
    println!();
    Ok(())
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

fn print_report(args: &Args, rom: &Path, bytes: &[u8]) {
    println!("Astronova ROM inspection");
    println!("ROM: {}", rom.display());
    println!("File name: {}", file_name(rom));
    println!();

    print_summary(bytes);
    print_dsp56362_bootstrap(bytes);
    print_byte_distribution(bytes);
    print_runs(bytes, args.run_min);
    print_candidate_words(bytes, args.word_count);
    if args.scan_dsp {
        print_dsp_scan(bytes);
    }
    print_strings(bytes, args.string_min);
}

fn print_supernova_comparison(path: &Path) -> Result<(), Box<dyn Error>> {
    println!("Supernova DSP load-stream comparison");
    println!("Firmware directory: {}", path.display());
    println!();

    let mut roms = fs::read_dir(path)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("bin"))
        })
        .collect::<Vec<_>>();
    roms.sort();

    if roms.is_empty() {
        println!("  No .BIN files found");
        println!();
        return Ok(());
    }

    for rom in roms {
        let bytes = fs::read(&rom)?;
        let hits = astronova_supernova::scan_dsp_load_candidates(&bytes, 3);
        println!("{}", file_name(&rom));

        if hits.is_empty() {
            println!("  No command-stream candidates found");
            continue;
        }

        for hit in hits {
            println!(
                "  {} stride={} offset={} byte=0x{:06x}..0x{:06x} blocks={} data_words={} score={}",
                hit.view.format.label(),
                hit.view.stride,
                hit.view.offset,
                hit.byte_offset,
                hit.end_byte_offset(),
                hit.block_count,
                hit.data_word_count,
                hit.score
            );
            for preview in astronova_supernova::preview_candidate_blocks(&bytes, &hit, 3)
                .iter()
                .take(2)
            {
                println!(
                    "    {:?} addr=0x{:06x} words={} data=0x{:06x} first={}",
                    preview.space,
                    preview.address,
                    preview.word_count,
                    preview.data_byte_offset,
                    format_words(&preview.first_words)
                );
            }
            if let Some(image) = astronova_supernova::extract_candidate_image(&bytes, &hit) {
                println!(
                    "    extracted_writes={} extracted_words={} entry={}",
                    image.writes.len(),
                    image.data_word_count(),
                    format_optional_word(image.entry_point)
                );
            }
        }
    }

    println!();
    Ok(())
}

fn print_summary(bytes: &[u8]) {
    println!("Summary");
    println!(
        "  Size: {} bytes ({})",
        bytes.len(),
        describe_size(bytes.len())
    );
    println!(
        "  Divisible by 3: {}",
        yes_no(bytes.len().is_multiple_of(3))
    );
    println!("  Additive u32: 0x{:08x}", additive_u32(bytes));
    println!("  CRC32: 0x{:08x}", crc32(bytes));
    println!("  FNV-1a 64: 0x{:016x}", fnv1a64(bytes));
    println!("  Entropy: {:.4} bits/byte", shannon_entropy(bytes));
    if looks_like_novation_system_rom(bytes) {
        println!("  Image hint: large Novation Supernova OS EPROM image");
    }
    println!();
}

fn print_dsp56362_bootstrap(bytes: &[u8]) {
    println!("DSP56362 bootstrap candidate");

    if bytes.len() < 6 {
        println!("  Not enough bytes for a mode-1 bootstrap header");
        println!();
        return;
    }

    let word_count = read_le24(&bytes[0..3]);
    let start_address = read_le24(&bytes[3..6]);
    let Some(payload_len) = usize::try_from(word_count)
        .ok()
        .and_then(|count| count.checked_mul(3))
    else {
        println!("  Header word count does not fit on this host");
        println!();
        return;
    };
    let Some(expected_len) = 6usize.checked_add(payload_len) else {
        println!("  Header word count overflows expected stream length");
        println!();
        return;
    };

    println!("  Header word count: 0x{word_count:06x} ({word_count})");
    println!("  Header start address: P:0x{start_address:06x}");
    println!("  Contiguous stream bytes: {expected_len}");
    if expected_len <= bytes.len() {
        println!(
            "  Trailing bytes after stream: {}",
            bytes.len() - expected_len
        );
        println!(
            "  First boot words: {}",
            format_words(&bootstrap_words(bytes, expected_len, 8))
        );
    } else {
        println!(
            "  Stream is incomplete: needs {} more bytes",
            expected_len - bytes.len()
        );
    }

    if word_count != 0
        && bytes
            .len()
            .is_multiple_of(usize::try_from(word_count).unwrap_or(1))
    {
        let stride = bytes.len() / usize::try_from(word_count).unwrap_or(1);
        println!("  Whole-file bytes per declared word: {stride}");
        if stride > 3 && looks_like_novation_system_rom(bytes) {
            println!(
                "  Note: this looks like a full Supernova OS image, not a raw mode-1 DSP stream"
            );
        }
    }

    println!();
}

fn print_byte_distribution(bytes: &[u8]) {
    let counts = byte_counts(bytes);
    let mut ranked = counts
        .iter()
        .copied()
        .enumerate()
        .map(|(value, count)| (value as u8, count))
        .collect::<Vec<_>>();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    println!("Byte distribution");
    println!("  0x00: {}", counts[0x00]);
    println!("  0xff: {}", counts[0xff]);
    println!("  Most common:");
    for (value, count) in ranked.into_iter().take(8) {
        let percent = percentage(count, bytes.len());
        println!("    0x{value:02x}: {count} ({percent:.2}%)");
    }
    println!();
}

fn print_runs(bytes: &[u8], min_len: usize) {
    let mut runs = repeated_runs(bytes, min_len);
    runs.sort_by(|a, b| b.len.cmp(&a.len).then_with(|| a.start.cmp(&b.start)));

    println!("Repeated byte runs");
    if runs.is_empty() {
        println!("  No runs >= {min_len} bytes");
    } else {
        for run in runs.into_iter().take(12) {
            println!(
                "  0x{start:06x}..0x{end:06x}: 0x{value:02x} repeated {len} bytes",
                start = run.start,
                end = run.start + run.len - 1,
                value = run.value,
                len = run.len
            );
        }
    }
    println!();
}

fn print_candidate_words(bytes: &[u8], word_count: usize) {
    println!("Candidate 24-bit word views");

    for offset in 0..3 {
        if offset >= bytes.len() {
            continue;
        }
        let words = words_be(bytes, offset, word_count);
        println!("  Big-endian offset {offset}: {}", format_words(&words));
    }

    for offset in 0..3 {
        if offset >= bytes.len() {
            continue;
        }
        let words = words_le(bytes, offset, word_count);
        println!("  Little-endian offset {offset}: {}", format_words(&words));
    }

    for offset in 0..4 {
        if offset >= bytes.len() {
            continue;
        }
        let words = words_be32_low24(bytes, offset, word_count);
        println!(
            "  32-bit BE low24 offset {offset}: {}",
            format_words(&words)
        );
    }

    println!();
}

fn print_dsp_scan(bytes: &[u8]) {
    print_supernova_load_scan(bytes);

    let mut hits = dsp_scan_hits(bytes);
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.invalid_parallel_moves.cmp(&b.invalid_parallel_moves))
            .then_with(|| b.known_count.cmp(&a.known_count))
            .then_with(|| b.nonzero_count.cmp(&a.nonzero_count))
            .then_with(|| a.byte_offset.cmp(&b.byte_offset))
    });

    println!("DSP instruction-lane scan");
    if hits.is_empty() {
        println!("  No candidate windows found");
        println!();
        return;
    }

    for hit in hits.into_iter().take(DSP_SCAN_RESULTS) {
        println!(
            "  {} byte=0x{:06x} score={} known={}/{} nonzero={} invalid_moves={} first={}",
            describe_view(hit.view),
            hit.byte_offset,
            hit.score,
            hit.known_count,
            DSP_SCAN_WINDOW_WORDS,
            hit.nonzero_count,
            hit.invalid_parallel_moves,
            format_words(&view_words(bytes, hit.view, hit.byte_offset, 8))
        );
    }
    println!();
}

fn print_supernova_load_scan(bytes: &[u8]) {
    let hits = astronova_supernova::scan_dsp_load_candidates(
        bytes,
        astronova_supernova::DEFAULT_CANDIDATE_LIMIT,
    );

    println!("Supernova DSP load-stream scan");
    if hits.is_empty() {
        println!("  No command-stream candidates found");
        println!();
        return;
    }

    for hit in hits {
        println!(
            "  {} stride={} offset={} byte=0x{:06x} blocks={} data_words={} score={}",
            hit.view.format.label(),
            hit.view.stride,
            hit.view.offset,
            hit.byte_offset,
            hit.block_count,
            hit.data_word_count,
            hit.score
        );
        for block in hit.blocks.iter().take(4) {
            println!(
                "    0x{:06x}: cmd=0x{:06x} {:?} addr=0x{:06x} words={}",
                block.byte_offset, block.command, block.space, block.address, block.word_count
            );
        }
        if hit.blocks.len() > 4 {
            println!("    ... {} more blocks", hit.blocks.len() - 4);
        }
    }
    println!();
}

fn print_strings(bytes: &[u8], min_len: usize) {
    let strings = ascii_strings(bytes, min_len);

    println!("Printable ASCII strings");
    if strings.is_empty() {
        println!("  No strings >= {min_len} bytes");
    } else {
        for string in strings.iter().take(24) {
            println!("  0x{:06x}: {}", string.start, string.value);
        }
        if strings.len() > 24 {
            println!("  ... {} more", strings.len() - 24);
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<unknown>")
        .to_owned()
}

fn describe_size(size: usize) -> String {
    const KIB: usize = 1024;
    const MIB: usize = 1024 * KIB;

    if size.is_multiple_of(MIB) {
        format!("{} MiB", size / MIB)
    } else if size.is_multiple_of(KIB) {
        format!("{} KiB", size / KIB)
    } else {
        "not a whole KiB".to_owned()
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn additive_u32(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0_u32, |sum, byte| sum.wrapping_add(u32::from(*byte)))
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;

    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = 0_u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }

    !crc
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    bytes.iter().fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

fn shannon_entropy(bytes: &[u8]) -> f64 {
    if bytes.is_empty() {
        return 0.0;
    }

    byte_counts(bytes)
        .into_iter()
        .filter(|count| *count > 0)
        .map(|count| {
            let probability = count as f64 / bytes.len() as f64;
            -probability * probability.log2()
        })
        .sum()
}

fn byte_counts(bytes: &[u8]) -> [usize; 256] {
    let mut counts = [0; 256];
    for byte in bytes {
        counts[usize::from(*byte)] += 1;
    }
    counts
}

fn percentage(count: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        count as f64 * 100.0 / total as f64
    }
}

fn read_le24(bytes: &[u8]) -> u32 {
    u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16)
}

fn bootstrap_words(bytes: &[u8], expected_len: usize, count: usize) -> Vec<u32> {
    let data_end = expected_len.min(bytes.len());
    bytes[6..data_end]
        .chunks_exact(3)
        .take(count)
        .map(read_le24)
        .collect()
}

fn repeated_runs(bytes: &[u8], min_len: usize) -> Vec<Run> {
    if bytes.is_empty() {
        return Vec::new();
    }

    let mut runs = Vec::new();
    let mut start = 0;
    let mut current = bytes[0];

    for (index, byte) in bytes.iter().copied().enumerate().skip(1) {
        if byte != current {
            let len = index - start;
            if len >= min_len {
                runs.push(Run {
                    value: current,
                    start,
                    len,
                });
            }
            start = index;
            current = byte;
        }
    }

    let len = bytes.len() - start;
    if len >= min_len {
        runs.push(Run {
            value: current,
            start,
            len,
        });
    }

    runs
}

fn words_be(bytes: &[u8], offset: usize, count: usize) -> Vec<u32> {
    bytes[offset..]
        .chunks_exact(3)
        .take(count)
        .map(|chunk| (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]))
        .collect()
}

fn words_le(bytes: &[u8], offset: usize, count: usize) -> Vec<u32> {
    bytes[offset..]
        .chunks_exact(3)
        .take(count)
        .map(|chunk| (u32::from(chunk[2]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[0]))
        .collect()
}

fn words_be32_low24(bytes: &[u8], offset: usize, count: usize) -> Vec<u32> {
    bytes[offset..]
        .chunks_exact(4)
        .take(count)
        .map(|chunk| (u32::from(chunk[1]) << 16) | (u32::from(chunk[2]) << 8) | u32::from(chunk[3]))
        .collect()
}

fn dsp_scan_hits(bytes: &[u8]) -> Vec<DspScanHit> {
    let mut hits = Vec::new();

    for view in word_views() {
        let word_capacity = bytes.len().saturating_sub(view.offset) / view.stride;
        if word_capacity < DSP_SCAN_WINDOW_WORDS {
            continue;
        }

        for base_word in (0..=word_capacity - DSP_SCAN_WINDOW_WORDS).step_by(DSP_SCAN_STEP_WORDS) {
            let byte_offset = view.offset + base_word * view.stride;
            let words = view_words(bytes, view, byte_offset, DSP_SCAN_WINDOW_WORDS);
            let nonzero_count = words.iter().filter(|word| **word != 0).count();
            if nonzero_count < DSP_SCAN_WINDOW_WORDS / 4 {
                continue;
            }

            let quality = dsp_scan_quality(&words);
            let known_count = quality.known_count;
            if known_count >= DSP_SCAN_WINDOW_WORDS * 3 / 4 {
                hits.push(DspScanHit {
                    view,
                    byte_offset,
                    score: quality.score,
                    known_count,
                    nonzero_count,
                    invalid_parallel_moves: quality.invalid_parallel_moves,
                });
            }
        }
    }

    hits
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DspScanQuality {
    score: usize,
    known_count: usize,
    invalid_parallel_moves: usize,
}

fn dsp_scan_quality(words: &[u32]) -> DspScanQuality {
    let mut known_count = 0_usize;
    let mut invalid_parallel_moves = 0_usize;

    for word in words {
        if reference_decodes(*word) {
            known_count += 1;
        }
        if has_invalid_parallel_move(*word) {
            invalid_parallel_moves += 1;
        }
    }

    let score = known_count
        .saturating_mul(4)
        .saturating_sub(invalid_parallel_moves.saturating_mul(3));

    DspScanQuality {
        score,
        known_count,
        invalid_parallel_moves,
    }
}

fn has_invalid_parallel_move(word: u32) -> bool {
    matches!(
        dsp56362::decode(dsp56362::Word24::new(word)).instruction,
        dsp56362::Instruction::Parallel(dsp56362::ParallelInstruction {
            move_operation: dsp56362::ParallelMoveOperation::MemoryEffectiveAddress {
                address: dsp56362::EffectiveAddress::Reserved(_),
                ..
            },
            ..
        })
    )
}

fn word_views() -> impl Iterator<Item = WordView> {
    [
        WordView {
            stride: 3,
            offset: 0,
            format: WordFormat::BigEndian24,
        },
        WordView {
            stride: 3,
            offset: 1,
            format: WordFormat::BigEndian24,
        },
        WordView {
            stride: 3,
            offset: 2,
            format: WordFormat::BigEndian24,
        },
        WordView {
            stride: 3,
            offset: 0,
            format: WordFormat::LittleEndian24,
        },
        WordView {
            stride: 3,
            offset: 1,
            format: WordFormat::LittleEndian24,
        },
        WordView {
            stride: 3,
            offset: 2,
            format: WordFormat::LittleEndian24,
        },
        WordView {
            stride: 4,
            offset: 0,
            format: WordFormat::BigEndian32Low24,
        },
        WordView {
            stride: 4,
            offset: 1,
            format: WordFormat::BigEndian32Low24,
        },
        WordView {
            stride: 4,
            offset: 2,
            format: WordFormat::BigEndian32Low24,
        },
        WordView {
            stride: 4,
            offset: 3,
            format: WordFormat::BigEndian32Low24,
        },
        WordView {
            stride: 4,
            offset: 0,
            format: WordFormat::BigEndian32High24,
        },
        WordView {
            stride: 4,
            offset: 1,
            format: WordFormat::BigEndian32High24,
        },
        WordView {
            stride: 4,
            offset: 2,
            format: WordFormat::BigEndian32High24,
        },
        WordView {
            stride: 4,
            offset: 3,
            format: WordFormat::BigEndian32High24,
        },
    ]
    .into_iter()
}

fn view_words(bytes: &[u8], view: WordView, byte_offset: usize, count: usize) -> Vec<u32> {
    if byte_offset >= bytes.len() {
        return Vec::new();
    }

    bytes[byte_offset..]
        .chunks_exact(view.stride)
        .take(count)
        .map(|chunk| view_word(chunk, view.format))
        .collect()
}

fn view_word(chunk: &[u8], format: WordFormat) -> u32 {
    match format {
        WordFormat::BigEndian24 | WordFormat::BigEndian32High24 => be24(chunk),
        WordFormat::LittleEndian24 => {
            (u32::from(chunk[2]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[0])
        }
        WordFormat::BigEndian32Low24 => {
            (u32::from(chunk[1]) << 16) | (u32::from(chunk[2]) << 8) | u32::from(chunk[3])
        }
    }
}

fn be24(chunk: &[u8]) -> u32 {
    (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2])
}

fn reference_decodes(word: u32) -> bool {
    !matches!(
        dsp56300_core::decode::decode(word),
        dsp56300_core::Instruction::Unknown { .. }
    )
}

fn describe_view(view: WordView) -> String {
    let format = match view.format {
        WordFormat::BigEndian24 => "24be",
        WordFormat::LittleEndian24 => "24le",
        WordFormat::BigEndian32Low24 => "32be-low24",
        WordFormat::BigEndian32High24 => "32be-high24",
    };
    format!("{format} stride={} offset={}", view.stride, view.offset)
}

fn looks_like_novation_system_rom(bytes: &[u8]) -> bool {
    bytes.len() >= 512 * 1024
        && bytes
            .windows(b"NOVATION".len())
            .any(|window| window == b"NOVATION")
}

fn format_words(words: &[u32]) -> String {
    let mut output = String::new();
    for (index, word) in words.iter().enumerate() {
        if index > 0 {
            output.push(' ');
        }
        write!(output, "0x{word:06x}").expect("writing to a String cannot fail");
    }
    output
}

fn format_optional_word(word: Option<u32>) -> String {
    word.map_or_else(|| "<none>".to_owned(), |word| format!("0x{word:06x}"))
}

fn ascii_strings(bytes: &[u8], min_len: usize) -> Vec<AsciiString> {
    let mut strings = Vec::new();
    let mut start = None;

    for (index, byte) in bytes.iter().copied().enumerate() {
        if is_printable_ascii(byte) {
            start.get_or_insert(index);
        } else if let Some(run_start) = start.take() {
            push_ascii_string(bytes, min_len, &mut strings, run_start, index);
        }
    }

    if let Some(run_start) = start {
        push_ascii_string(bytes, min_len, &mut strings, run_start, bytes.len());
    }

    strings
}

fn push_ascii_string(
    bytes: &[u8],
    min_len: usize,
    strings: &mut Vec<AsciiString>,
    start: usize,
    end: usize,
) {
    if end - start >= min_len {
        let value = String::from_utf8_lossy(&bytes[start..end]).into_owned();
        strings.push(AsciiString { start, value });
    }
}

fn is_printable_ascii(byte: u8) -> bool {
    matches!(byte, 0x20..=0x7e)
}

#[cfg(test)]
mod tests {
    use super::{
        WordFormat, WordView, ascii_strings, crc32, dsp_scan_quality, parse_word24, repeated_runs,
        view_word, view_words, words_be, words_be32_low24, words_le,
    };

    #[test]
    fn computes_standard_crc32() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn finds_repeated_runs() {
        let runs = repeated_runs(&[1, 1, 1, 2, 3, 3], 2);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].start, 0);
        assert_eq!(runs[0].len, 3);
        assert_eq!(runs[1].value, 3);
    }

    #[test]
    fn reads_candidate_words() {
        let bytes = [
            0x12, 0x34, 0x56, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
        ];
        assert_eq!(words_be(&bytes, 0, 2), [0x12_34_56, 0xab_cd_ef]);
        assert_eq!(words_le(&bytes, 0, 2), [0x56_34_12, 0xef_cd_ab]);
        assert_eq!(words_be32_low24(&bytes, 0, 2), [0x34_56_ab, 0xef_01_23]);
    }

    #[test]
    fn reads_view_words() {
        assert_eq!(
            view_word(&[0x12, 0x34, 0x56], WordFormat::BigEndian24),
            0x12_34_56
        );
        assert_eq!(
            view_word(&[0x12, 0x34, 0x56], WordFormat::LittleEndian24),
            0x56_34_12
        );
        assert_eq!(
            view_word(&[0x12, 0x34, 0x56, 0xab], WordFormat::BigEndian32Low24),
            0x34_56_ab
        );
        assert_eq!(
            view_word(&[0x12, 0x34, 0x56, 0xab], WordFormat::BigEndian32High24),
            0x12_34_56
        );
    }

    #[test]
    fn returns_no_view_words_for_offsets_at_or_past_eof() {
        let view = WordView {
            stride: 3,
            offset: 0,
            format: WordFormat::BigEndian24,
        };
        let bytes = [0x12, 0x34, 0x56];

        assert!(view_words(&bytes, view, bytes.len(), 1).is_empty());
        assert!(view_words(&bytes, view, bytes.len() + 1, 1).is_empty());
    }

    #[test]
    fn penalizes_invalid_parallel_move_windows() {
        let quality = dsp_scan_quality(&[0x6d_f1_01, 0x54_70_01]);

        assert_eq!(quality.known_count, 2);
        assert_eq!(quality.invalid_parallel_moves, 1);
        assert_eq!(quality.score, 5);
    }

    #[test]
    fn reads_bootstrap_words() {
        let bytes = [
            0x02, 0x00, 0x00, 0x14, 0x00, 0x00, 0x56, 0x34, 0x12, 0xef, 0xcd, 0xab,
        ];
        assert_eq!(super::read_le24(&bytes[0..3]), 2);
        assert_eq!(super::read_le24(&bytes[3..6]), 0x14);
        assert_eq!(
            super::bootstrap_words(&bytes, bytes.len(), 4),
            [0x12_34_56, 0xab_cd_ef]
        );
    }

    #[test]
    fn extracts_printable_strings() {
        let strings = ascii_strings(b"\0NOVATION\0SNII", 4);
        assert_eq!(strings.len(), 2);
        assert_eq!(strings[0].start, 1);
        assert_eq!(strings[0].value, "NOVATION");
    }

    #[test]
    fn accepts_positional_arguments() {
        let args = super::parse_args([
            "rom.bin".to_owned(),
            "8".to_owned(),
            "9".to_owned(),
            "10".to_owned(),
        ])
        .unwrap();

        assert_eq!(args.rom, Some(std::path::PathBuf::from("rom.bin")));
        assert_eq!(args.word_count, 8);
        assert_eq!(args.string_min, 9);
        assert_eq!(args.run_min, 10);
    }

    #[test]
    fn accepts_supernova_comparison_without_rom() {
        let args =
            super::parse_args(["--compare-supernova".to_owned(), "firmware".to_owned()]).unwrap();

        assert_eq!(args.rom, None);
        assert_eq!(
            args.compare_supernova,
            Some(std::path::PathBuf::from("firmware"))
        );
    }

    #[test]
    fn accepts_decode_word_without_rom() {
        let args = super::parse_args([
            "--decode-word".to_owned(),
            "0x034907".to_owned(),
            "--decode-word".to_owned(),
            "7".to_owned(),
        ])
        .unwrap();

        assert_eq!(args.rom, None);
        assert_eq!(args.decode_words, [0x03_49_07, 7]);
    }

    #[test]
    fn accepts_decode_window_without_rom_report() {
        let args = super::parse_args([
            "--decode-window".to_owned(),
            "rom.bin".to_owned(),
            "0x100".to_owned(),
            "32be-high24@0".to_owned(),
            "8".to_owned(),
        ])
        .unwrap();

        assert_eq!(args.rom, None);
        assert_eq!(args.decode_windows.len(), 1);
        assert_eq!(args.decode_windows[0].byte_offset, 0x100);
        assert_eq!(args.decode_windows[0].view.stride, 4);
        assert_eq!(args.decode_windows[0].count, 8);
    }

    #[test]
    fn parses_word24_values() {
        assert_eq!(parse_word24("0x123456").unwrap(), 0x12_34_56);
        assert_eq!(parse_word24("0x1123456").unwrap(), 0x12_34_56);
    }

    #[test]
    fn parses_word_views() {
        let view = super::parse_word_view("24be@2").unwrap();
        assert_eq!(view.stride, 3);
        assert_eq!(view.offset, 2);
        assert!(matches!(view.format, WordFormat::BigEndian24));
    }
}
