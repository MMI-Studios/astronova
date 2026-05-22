//! Local reference document inspection command.

use std::{
    collections::HashSet,
    env,
    error::Error,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

const DEFAULT_REFERENCE_DIR: &str = "docs/references/local";
const DEFAULT_PREVIEW_CHARS: usize = 800;
const KEYWORDS: &[&str] = &[
    "DSP56300",
    "DSP56362",
    "instruction",
    "addressing",
    "bootstrap",
    "boot",
    "interrupt",
    "exception",
    "PLL",
    "Host Interface",
    "Serial",
    "ESSI",
    "SCI",
    "Timer",
];

#[derive(Debug)]
struct Args {
    path: PathBuf,
    preview_chars: usize,
}

#[derive(Debug)]
struct PdfReport {
    path: PathBuf,
    size: u64,
    extracted_strings: usize,
    likely_title: Option<String>,
    preview_lines: Vec<String>,
    keyword_hits: Vec<KeywordHit>,
}

#[derive(Debug, PartialEq, Eq)]
struct KeywordHit {
    keyword: &'static str,
    count: usize,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = parse_args(env::args().skip(1))?;
    let pdfs = collect_pdfs(&args.path)?;

    if pdfs.is_empty() {
        return Err(format!("no PDF files found under {}", args.path.display()).into());
    }

    println!("Astronova reference inspection");
    println!("Path: {}", args.path.display());
    println!("PDFs: {}", pdfs.len());
    println!();

    for pdf in pdfs {
        match inspect_pdf(&pdf, args.preview_chars) {
            Ok(report) => print_report(&report),
            Err(error) => {
                println!("{}", pdf.display());
                println!("  Error: {error}");
                println!();
            }
        }
    }

    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, Box<dyn Error>> {
    let mut path = PathBuf::from(DEFAULT_REFERENCE_DIR);
    let mut preview_chars = DEFAULT_PREVIEW_CHARS;
    let mut positional = Vec::new();
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--path" => {
                let value = iter.next().ok_or("--path requires a file or directory")?;
                path = PathBuf::from(value);
            }
            "--chars" => {
                let value = iter.next().ok_or("--chars requires a count")?;
                preview_chars = value.parse()?;
            }
            "--help" | "-h" => {
                print_usage();
                std::process::exit(0);
            }
            _ if arg.starts_with('-') => return Err(format!("unrecognized argument: {arg}").into()),
            _ => positional.push(arg),
        }
    }

    if let Some(value) = positional.first() {
        if let Ok(parsed) = value.parse() {
            preview_chars = parsed;
        } else {
            path = PathBuf::from(value);
        }
    }

    if let Some(value) = positional.get(1) {
        preview_chars = value.parse()?;
    }

    Ok(Args {
        path,
        preview_chars,
    })
}

fn print_usage() {
    println!("Usage: astronova-docs [path] [preview-chars]");
    println!("       astronova-docs --path <file-or-dir> [--chars <count>]");
}

fn collect_pdfs(path: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    if path.is_file() {
        return Ok(if is_pdf(path) {
            vec![path.to_owned()]
        } else {
            Vec::new()
        });
    }

    let mut pdfs = fs::read_dir(path)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_pdf(path))
        .collect::<Vec<_>>();

    pdfs.sort_by_key(|path| file_name(path));
    Ok(pdfs)
}

fn is_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

fn inspect_pdf(path: &Path, preview_chars: usize) -> Result<PdfReport, Box<dyn Error>> {
    let size = fs::metadata(path)?.len();
    let bytes = fs::read(path)?;
    let strings = extract_pdf_strings(&bytes);
    let text = strings.join("\n");
    let lines = meaningful_lines(&text);
    let preview_lines = preview_lines(&interesting_lines(&lines), preview_chars);
    let likely_title = title_from_strings(&strings).or_else(|| lines.first().cloned());
    let keyword_hits = keyword_hits(&text, KEYWORDS);

    Ok(PdfReport {
        path: path.to_owned(),
        size,
        extracted_strings: strings.len(),
        likely_title,
        preview_lines,
        keyword_hits,
    })
}

fn print_report(report: &PdfReport) {
    println!("{}", report.path.display());
    println!("  Size: {} bytes", report.size);
    println!("  Extracted strings: {}", report.extracted_strings);

    match &report.likely_title {
        Some(title) => println!("  Likely title: {title}"),
        None => println!("  Likely title: <none extracted>"),
    }

    if report.keyword_hits.is_empty() {
        println!("  Keyword hits: none");
    } else {
        println!("  Keyword hits:");
        for hit in &report.keyword_hits {
            println!("    {}: {}", hit.keyword, hit.count);
        }
    }

    if !report.preview_lines.is_empty() {
        println!("  Preview:");
        for line in &report.preview_lines {
            println!("    {line}");
        }
    }

    println!();
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_owned()
}

fn meaningful_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(clean_line)
        .filter(|line| is_meaningful_line(line))
        .collect()
}

fn clean_line(line: &str) -> String {
    line.chars()
        .filter(|char| !char.is_control() || char.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_meaningful_line(line: &str) -> bool {
    line.len() >= 4
        && line.chars().filter(|char| char.is_alphabetic()).count() >= 2
        && line_quality(line) >= 0.85
}

fn title_from_strings(strings: &[String]) -> Option<String> {
    find_pdf_info_value(strings, "Title").or_else(|| {
        strings
            .iter()
            .find(|line| is_title_candidate(line))
            .cloned()
    })
}

fn find_pdf_info_value(strings: &[String], key: &str) -> Option<String> {
    let prefix = format!("/{key}");
    strings.iter().find_map(|line| {
        line.strip_prefix(&prefix)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(clean_line)
    })
}

fn extract_pdf_strings(bytes: &[u8]) -> Vec<String> {
    let mut strings = extract_literal_strings(bytes);
    strings.extend(extract_ascii_runs(bytes));
    strings.extend(extract_utf16be_runs(bytes));
    dedup_preserving_order(strings)
}

fn dedup_preserving_order(strings: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    strings
        .into_iter()
        .filter(|value| seen.insert(value.clone()))
        .collect()
}

fn extract_ascii_runs(bytes: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();
    let mut start = None;

    for (index, byte) in bytes.iter().copied().enumerate() {
        if is_pdf_ascii(byte) {
            start.get_or_insert(index);
        } else if let Some(run_start) = start.take() {
            push_ascii_run(bytes, &mut strings, run_start, index);
        }
    }

    if let Some(run_start) = start {
        push_ascii_run(bytes, &mut strings, run_start, bytes.len());
    }

    strings
}

fn push_ascii_run(bytes: &[u8], strings: &mut Vec<String>, start: usize, end: usize) {
    let len = end - start;
    if (4..=240).contains(&len) {
        let value = String::from_utf8_lossy(&bytes[start..end]).into_owned();
        let value = clean_line(&value);
        if is_reference_text(&value) {
            strings.push(value);
        }
    }
}

fn extract_literal_strings(bytes: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'(' {
            let mut value = Vec::new();
            let mut escaped = false;
            index += 1;

            while index < bytes.len() {
                let byte = bytes[index];
                index += 1;

                if escaped {
                    value.push(byte);
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b')' {
                    break;
                } else {
                    value.push(byte);
                }
            }

            if (4..=240).contains(&value.len()) {
                let value = String::from_utf8_lossy(&value).into_owned();
                let value = clean_line(&value);
                if is_reference_text(&value) {
                    strings.push(value);
                }
            }
        } else {
            index += 1;
        }
    }

    strings
}

fn extract_utf16be_runs(bytes: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();
    let mut index = 0;

    while index + 1 < bytes.len() {
        if bytes[index] == 0 && is_pdf_ascii(bytes[index + 1]) {
            let start = index;
            let mut chars = Vec::new();

            while index + 1 < bytes.len() && bytes[index] == 0 && is_pdf_ascii(bytes[index + 1]) {
                chars.push(bytes[index + 1]);
                index += 2;
            }

            if chars.len() >= 4 {
                let value = String::from_utf8_lossy(&chars).into_owned();
                let value = clean_line(&value);
                if is_reference_text(&value) {
                    strings.push(value);
                }
            }

            if index == start {
                index += 1;
            }
        } else {
            index += 1;
        }
    }

    strings
}

fn is_pdf_ascii(byte: u8) -> bool {
    matches!(byte, 0x09 | 0x0a | 0x0d | 0x20..=0x7e)
}

fn is_reference_text(value: &str) -> bool {
    if !is_meaningful_line(value) {
        return false;
    }

    let lowercase = value.to_ascii_lowercase();
    let structural_noise = [
        " endobj", " obj ", "/type /", "/subtype", "/length", "/filter", "/dest [", "/parent ",
        " xref", " trailer",
    ];

    !structural_noise
        .iter()
        .any(|marker| lowercase.contains(marker))
}

fn line_quality(value: &str) -> f64 {
    let mut total = 0_u32;
    let mut clean = 0_u32;

    for char in value.chars() {
        total += 1;
        if char == '\u{fffd}' || char.is_control() && !char.is_whitespace() {
            continue;
        }
        if char.is_ascii() || char.is_alphanumeric() || char.is_whitespace() {
            clean += 1;
        }
    }

    if total == 0 {
        0.0
    } else {
        f64::from(clean) / f64::from(total)
    }
}

fn interesting_lines(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|line| is_interesting_line(line))
        .cloned()
        .collect()
}

fn is_title_candidate(line: &str) -> bool {
    let lowercase = line.to_ascii_lowercase();
    line.len() <= 140
        && line.contains(' ')
        && ["manual", "dsp56300", "dsp56362", "motorola", "freescale"]
            .iter()
            .any(|term| lowercase.contains(term))
}

fn is_interesting_line(line: &str) -> bool {
    let lowercase = line.to_ascii_lowercase();
    [
        "manual",
        "dsp56300",
        "dsp56362",
        "motorola",
        "freescale",
        "instruction",
        "register",
        "bootstrap",
        "boot",
        "interrupt",
        "memory",
        "address",
        "peripheral",
        "serial",
        "timer",
        "host interface",
        "contents",
        "chapter",
        "section",
    ]
    .iter()
    .any(|term| lowercase.contains(term))
}

fn preview_lines(lines: &[String], max_chars: usize) -> Vec<String> {
    let mut total = 0;
    let mut preview = Vec::new();

    for line in lines {
        let next_total = total + line.chars().count();
        if next_total > max_chars && !preview.is_empty() {
            break;
        }

        total = next_total;
        preview.push(truncate_chars(line, 140));
    }

    preview
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let truncated = chars.by_ref().take(max_chars).collect::<String>();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

fn keyword_hits(text: &str, keywords: &'static [&'static str]) -> Vec<KeywordHit> {
    let lowercase = text.to_lowercase();
    let mut hits = keywords
        .iter()
        .filter_map(|keyword| {
            let count = lowercase.matches(&keyword.to_lowercase()).count();
            (count > 0).then_some(KeywordHit { keyword, count })
        })
        .collect::<Vec<_>>();

    hits.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.keyword.cmp(b.keyword)));
    hits
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        KEYWORDS, extract_literal_strings, extract_pdf_strings, interesting_lines, is_pdf,
        keyword_hits, line_quality, meaningful_lines, preview_lines, title_from_strings,
        truncate_chars,
    };

    #[test]
    fn detects_pdf_extensions_case_insensitively() {
        assert!(is_pdf(Path::new("DSP56362.PDF")));
        assert!(is_pdf(Path::new("manual.pdf")));
        assert!(!is_pdf(Path::new("manual.txt")));
    }

    #[test]
    fn cleans_meaningful_lines() {
        let lines = meaningful_lines(" \n  DSP56362   User   Manual \n  123 \n");
        assert_eq!(lines, ["DSP56362 User Manual"]);
    }

    #[test]
    fn strips_non_whitespace_control_chars_when_cleaning_lines() {
        assert_eq!(
            super::clean_line("\u{1b}[31m DSP56362\tUser\nManual \u{7}"),
            "[31m DSP56362 User Manual"
        );
    }

    #[test]
    fn limits_preview_by_character_budget() {
        let lines = vec!["first line".to_owned(), "second line".to_owned()];
        assert_eq!(preview_lines(&lines, 12), ["first line"]);
    }

    #[test]
    fn truncates_long_lines() {
        assert_eq!(truncate_chars("abcdef", 3), "abc...");
        assert_eq!(truncate_chars("abc", 3), "abc");
    }

    #[test]
    fn counts_keywords_case_insensitively() {
        let hits = keyword_hits("DSP56362 boot BOOT instruction", KEYWORDS);
        assert!(
            hits.iter()
                .any(|hit| hit.keyword == "boot" && hit.count == 2)
        );
        assert!(
            hits.iter()
                .any(|hit| hit.keyword == "DSP56362" && hit.count == 1)
        );
    }

    #[test]
    fn accepts_single_positional_number_as_preview_chars() {
        let args = super::parse_args(["500".to_owned()]).unwrap();
        assert_eq!(
            args.path,
            std::path::PathBuf::from(super::DEFAULT_REFERENCE_DIR)
        );
        assert_eq!(args.preview_chars, 500);
    }

    #[test]
    fn extracts_ascii_and_utf16be_strings() {
        let mut bytes = b"/Title DSP56362 User Manual".to_vec();
        bytes.extend([
            0, b'D', 0, b'S', 0, b'P', 0, b'5', 0, b'6', 0, b'3', 0, b'6', 0, b'2',
        ]);
        let strings = extract_pdf_strings(&bytes);
        assert!(
            strings
                .iter()
                .any(|value| value.contains("DSP56362 User Manual"))
        );
        assert!(strings.iter().any(|value| value == "DSP56362"));
    }

    #[test]
    fn finds_title_from_pdf_info_string() {
        let strings = vec!["/Title DSP56362 User Manual".to_owned()];
        assert_eq!(
            title_from_strings(&strings),
            Some("DSP56362 User Manual".to_owned())
        );
    }

    #[test]
    fn extracts_pdf_literal_strings() {
        let strings = extract_literal_strings(br"<< /Title (DSP56300 Family Manual) >>");
        assert_eq!(strings, ["DSP56300 Family Manual"]);
    }

    #[test]
    fn rejects_binary_looking_text() {
        assert!(line_quality("DSP56362 User Manual") > 0.95);
        assert!(line_quality("DSP56362 \u{fffd}\u{fffd}\u{fffd}") < 0.85);
    }

    #[test]
    fn keeps_only_interesting_preview_lines() {
        let lines = vec![
            "!xqz".to_owned(),
            "DSP56362 User Manual".to_owned(),
            "Timer module register map".to_owned(),
        ];
        assert_eq!(
            interesting_lines(&lines),
            ["DSP56362 User Manual", "Timer module register map"]
        );
    }
}
