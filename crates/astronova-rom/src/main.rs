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

#[derive(Debug)]
struct Args {
    rom: PathBuf,
    string_min: usize,
    run_min: usize,
    word_count: usize,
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
    let bytes = fs::read(&args.rom)?;

    print_report(&args, &bytes);

    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, Box<dyn Error>> {
    let mut rom = None;
    let mut string_min = DEFAULT_STRING_MIN;
    let mut run_min = DEFAULT_RUN_MIN;
    let mut word_count = DEFAULT_WORD_COUNT;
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

    let Some(rom) = rom else {
        print_usage();
        return Err("--rom is required".into());
    };

    Ok(Args {
        rom,
        string_min,
        run_min,
        word_count,
    })
}

fn print_usage() {
    println!(
        "Usage: astronova-rom --rom <path> [--strings-min <bytes>] [--runs-min <bytes>] [--words <count>]"
    );
    println!("       astronova-rom <path> [words] [strings-min] [runs-min]");
}

fn print_report(args: &Args, bytes: &[u8]) {
    println!("Astronova ROM inspection");
    println!("ROM: {}", args.rom.display());
    println!("File name: {}", file_name(&args.rom));
    println!();

    print_summary(bytes);
    print_dsp56362_bootstrap(bytes);
    print_byte_distribution(bytes);
    print_runs(bytes, args.run_min);
    print_candidate_words(bytes, args.word_count);
    print_strings(bytes, args.string_min);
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
    use super::{ascii_strings, crc32, repeated_runs, words_be, words_le};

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
        let bytes = [0x12, 0x34, 0x56, 0xab, 0xcd, 0xef];
        assert_eq!(words_be(&bytes, 0, 2), [0x12_34_56, 0xab_cd_ef]);
        assert_eq!(words_le(&bytes, 0, 2), [0x56_34_12, 0xef_cd_ab]);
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

        assert_eq!(args.rom, std::path::PathBuf::from("rom.bin"));
        assert_eq!(args.word_count, 8);
        assert_eq!(args.string_min, 9);
        assert_eq!(args.run_min, 10);
    }
}
