//! Novation Supernova II board and firmware helpers.
//!
//! This crate owns Supernova-specific firmware discovery and board integration
//! behavior so the `dsp56362` crate can stay product-neutral.

/// Maximum number of DSP load candidates returned by the scanner.
pub const DEFAULT_CANDIDATE_LIMIT: usize = 12;

const MIN_BLOCKS: usize = 2;
const MAX_BLOCKS: usize = 64;
const MAX_WORDS_PER_BLOCK: u32 = 0x20_000;
const MAX_ADDRESS: u32 = 0xff_ffff;

/// A packed-word view used while scanning a byte image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordView {
    /// Number of source bytes consumed for each candidate word.
    pub stride: usize,
    /// Initial byte offset for this view.
    pub offset: usize,
    /// How bytes in each stride are converted to a 24-bit word.
    pub format: WordFormat,
}

/// 24-bit word packing format used by a [`WordView`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordFormat {
    /// Three source bytes, most significant byte first.
    BigEndian24,
    /// Three source bytes, least significant byte first.
    LittleEndian24,
    /// Four source bytes, ignoring the first byte.
    BigEndian32Low24,
    /// Four source bytes, ignoring the last byte.
    BigEndian32High24,
}

/// DSP memory space inferred from a firmware load command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspMemorySpace {
    /// Program memory.
    Program,
    /// X data memory.
    X,
    /// Y data memory.
    Y,
    /// Packed or paired X/Y data memory.
    PackedXY,
    /// Jump/start command.
    Jump,
}

/// A block parsed from a plausible DSP load stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DspLoadBlock {
    /// Command word.
    pub command: u32,
    /// Memory space implied by the command.
    pub space: DspMemorySpace,
    /// Target address or jump destination.
    pub address: u32,
    /// Number of data words following the command header.
    pub word_count: u32,
    /// Byte offset of the command word.
    pub byte_offset: usize,
}

/// Preview of data carried by one parsed load block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspLoadBlockPreview {
    /// Memory space implied by the command.
    pub space: DspMemorySpace,
    /// Target address or jump destination.
    pub address: u32,
    /// Number of data words declared by the block.
    pub word_count: u32,
    /// Source byte offset where block data begins.
    pub data_byte_offset: usize,
    /// First data words extracted from the block.
    pub first_words: Vec<u32>,
}

/// Reconstructed memory writes from a candidate DSP load stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspLoadImage {
    /// Memory writes in stream order.
    pub writes: Vec<DspMemoryWrite>,
    /// Optional execution entry point from a jump/start command.
    pub entry_point: Option<u32>,
}

/// One reconstructed memory write from a DSP load stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspMemoryWrite {
    /// Destination memory space.
    pub space: DspMemorySpace,
    /// Destination start address.
    pub address: u32,
    /// Data words written by the block.
    pub words: Vec<u32>,
}

impl DspLoadImage {
    /// Number of data words reconstructed across all writes.
    #[must_use]
    pub fn data_word_count(&self) -> usize {
        self.writes.iter().map(|write| write.words.len()).sum()
    }
}

/// A plausible embedded DSP load stream inside a Supernova II OS image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspLoadCandidate {
    /// Word view that produced the candidate.
    pub view: WordView,
    /// Byte offset where the candidate stream begins.
    pub byte_offset: usize,
    /// Number of command blocks in the candidate.
    pub block_count: usize,
    /// Total data words loaded by the candidate.
    pub data_word_count: u32,
    /// Heuristic confidence score.
    pub score: u32,
    /// Parsed block preview.
    pub blocks: Vec<DspLoadBlock>,
}

impl DspLoadCandidate {
    /// Source byte offset immediately after the parsed stream.
    #[must_use]
    pub fn end_byte_offset(&self) -> usize {
        self.blocks
            .last()
            .map_or(self.byte_offset, |block| block.end_byte_offset(self.view))
    }

    /// Number of bytes consumed by the parsed stream.
    #[must_use]
    pub fn stream_byte_len(&self) -> usize {
        self.end_byte_offset().saturating_sub(self.byte_offset)
    }
}

impl DspLoadBlock {
    /// Source byte offset where data begins.
    #[must_use]
    pub const fn data_byte_offset(self, view: WordView) -> usize {
        let header_words = if matches!(self.space, DspMemorySpace::Jump) {
            2
        } else {
            3
        };
        self.byte_offset + header_words * view.stride
    }

    /// Source byte offset immediately after this block.
    #[must_use]
    pub fn end_byte_offset(self, view: WordView) -> usize {
        let header_words = if matches!(self.space, DspMemorySpace::Jump) {
            2
        } else {
            3
        };
        let data_words = usize::try_from(self.word_count).unwrap_or(usize::MAX - header_words);
        self.byte_offset + (header_words + data_words) * view.stride
    }
}

impl WordFormat {
    /// Short display label for reports.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::BigEndian24 => "24be",
            Self::LittleEndian24 => "24le",
            Self::BigEndian32Low24 => "32be-low24",
            Self::BigEndian32High24 => "32be-high24",
        }
    }
}

/// Scans a Supernova II OS image for plausible host-fed DSP load streams.
#[must_use]
pub fn scan_dsp_load_candidates(bytes: &[u8], limit: usize) -> Vec<DspLoadCandidate> {
    let mut candidates = Vec::new();

    for view in word_views() {
        let word_capacity = bytes.len().saturating_sub(view.offset) / view.stride;
        if word_capacity < MIN_BLOCKS * 4 {
            continue;
        }

        for base_word in 0..word_capacity {
            let byte_offset = view.offset + base_word * view.stride;
            if let Some(candidate) = parse_candidate(bytes, view, byte_offset) {
                candidates.push(candidate);
            }
        }
    }

    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.block_count.cmp(&a.block_count))
            .then_with(|| b.data_word_count.cmp(&a.data_word_count))
            .then_with(|| a.byte_offset.cmp(&b.byte_offset))
    });
    candidates.dedup_by(|a, b| {
        a.byte_offset == b.byte_offset && a.view == b.view && a.block_count == b.block_count
    });
    candidates.truncate(limit);
    candidates
}

/// Extracts data previews from a candidate stream.
#[must_use]
pub fn preview_candidate_blocks(
    bytes: &[u8],
    candidate: &DspLoadCandidate,
    word_limit: usize,
) -> Vec<DspLoadBlockPreview> {
    candidate
        .blocks
        .iter()
        .map(|block| {
            let data_byte_offset = block.data_byte_offset(candidate.view);
            let first_words = if block.space == DspMemorySpace::Jump {
                Vec::new()
            } else {
                (0..usize::try_from(block.word_count)
                    .unwrap_or(0)
                    .min(word_limit))
                    .filter_map(|index| {
                        view_word_at(
                            bytes,
                            candidate.view,
                            data_byte_offset + index * candidate.view.stride,
                        )
                    })
                    .collect()
            };

            DspLoadBlockPreview {
                space: block.space,
                address: block.address,
                word_count: block.word_count,
                data_byte_offset,
                first_words,
            }
        })
        .collect()
}

/// Extracts 24-bit words from a byte image using a specific packed-word view.
#[must_use]
pub fn extract_view_words(
    bytes: &[u8],
    view: WordView,
    byte_offset: usize,
    count: usize,
) -> Vec<u32> {
    if byte_offset >= bytes.len() {
        return Vec::new();
    }

    bytes[byte_offset..]
        .chunks_exact(view.stride)
        .take(count)
        .map(|chunk| view_word(chunk, view.format))
        .collect()
}

/// Reconstructs memory writes from a candidate stream.
#[must_use]
pub fn extract_candidate_image(bytes: &[u8], candidate: &DspLoadCandidate) -> Option<DspLoadImage> {
    let mut writes = Vec::new();
    let mut entry_point = None;

    for block in &candidate.blocks {
        if block.space == DspMemorySpace::Jump {
            entry_point = Some(block.address);
            continue;
        }

        let data_byte_offset = block.data_byte_offset(candidate.view);
        let word_count = usize::try_from(block.word_count).ok()?;
        let mut words = Vec::with_capacity(word_count);
        for index in 0..word_count {
            words.push(view_word_at(
                bytes,
                candidate.view,
                data_byte_offset + index * candidate.view.stride,
            )?);
        }

        writes.push(DspMemoryWrite {
            space: block.space,
            address: block.address,
            words,
        });
    }

    Some(DspLoadImage {
        writes,
        entry_point,
    })
}

fn parse_candidate(bytes: &[u8], view: WordView, byte_offset: usize) -> Option<DspLoadCandidate> {
    let mut cursor = byte_offset;
    let mut blocks = Vec::new();
    let mut data_word_count = 0_u32;
    let mut score = 0_u32;

    while blocks.len() < MAX_BLOCKS {
        let Some(command) = view_word_at(bytes, view, cursor) else {
            break;
        };
        let Some(space) = command_space(command) else {
            break;
        };

        let Some(address) = view_word_at(bytes, view, cursor + view.stride) else {
            break;
        };
        if address > MAX_ADDRESS {
            break;
        }

        let header_words = if space == DspMemorySpace::Jump { 2 } else { 3 };
        let word_count = if space == DspMemorySpace::Jump {
            0
        } else {
            let Some(word_count) = view_word_at(bytes, view, cursor + view.stride * 2) else {
                break;
            };
            word_count
        };

        if space != DspMemorySpace::Jump && (word_count == 0 || word_count > MAX_WORDS_PER_BLOCK) {
            break;
        }

        let block_words = header_words + usize::try_from(word_count).ok()?;
        let block_bytes = block_words.checked_mul(view.stride)?;
        if cursor.checked_add(block_bytes)? > bytes.len() {
            break;
        }

        score = score
            .saturating_add(command_score(space))
            .saturating_add(address_score(address))
            .saturating_add(size_score(word_count));
        data_word_count = data_word_count.saturating_add(word_count);
        blocks.push(DspLoadBlock {
            command,
            space,
            address,
            word_count,
            byte_offset: cursor,
        });
        cursor += block_bytes;

        if space == DspMemorySpace::Jump {
            break;
        }
    }

    if blocks.len() < MIN_BLOCKS || data_word_count < 8 {
        return None;
    }

    score = score.saturating_add(candidate_shape_score(&blocks));

    Some(DspLoadCandidate {
        view,
        byte_offset,
        block_count: blocks.len(),
        data_word_count,
        score,
        blocks,
    })
}

fn command_space(command: u32) -> Option<DspMemorySpace> {
    match command {
        0 => Some(DspMemorySpace::Program),
        1 => Some(DspMemorySpace::X),
        2 => Some(DspMemorySpace::Y),
        3 => Some(DspMemorySpace::PackedXY),
        4 => Some(DspMemorySpace::Jump),
        _ => None,
    }
}

fn command_score(space: DspMemorySpace) -> u32 {
    match space {
        DspMemorySpace::Program => 10,
        DspMemorySpace::X | DspMemorySpace::Y => 8,
        DspMemorySpace::PackedXY => 6,
        DspMemorySpace::Jump => 12,
    }
}

fn address_score(address: u32) -> u32 {
    if address <= 0x00_ffff {
        8
    } else if address <= 0x03_ffff {
        4
    } else {
        1
    }
}

fn size_score(word_count: u32) -> u32 {
    match word_count {
        0 => 0,
        1..=16 => 2,
        17..=1024 => 6,
        _ => 10,
    }
}

fn candidate_shape_score(blocks: &[DspLoadBlock]) -> u32 {
    let mut score = 0_u32;
    let has_jump = blocks
        .iter()
        .any(|block| block.space == DspMemorySpace::Jump);
    let has_non_program_data = blocks.iter().any(|block| {
        matches!(
            block.space,
            DspMemorySpace::X | DspMemorySpace::Y | DspMemorySpace::PackedXY
        )
    });
    let has_nonzero_address = blocks.iter().any(|block| block.address != 0);
    let has_varied_addresses = blocks
        .windows(2)
        .any(|window| window[0].address != window[1].address);
    let monotonic_addresses = blocks
        .windows(2)
        .all(|window| window[0].address <= window[1].address);
    let repeated_zero_program_blocks = blocks
        .iter()
        .filter(|block| block.space == DspMemorySpace::Program && block.address == 0)
        .count();

    if has_jump {
        score = score.saturating_add(80);
    }
    if has_non_program_data {
        score = score.saturating_add(24);
    }
    if has_nonzero_address {
        score = score.saturating_add(20);
    }
    if has_varied_addresses {
        score = score.saturating_add(20);
    }
    if monotonic_addresses {
        score = score.saturating_add(12);
    }
    if repeated_zero_program_blocks > 1 {
        score = score.saturating_sub(40);
    }

    score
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

fn view_word_at(bytes: &[u8], view: WordView, byte_offset: usize) -> Option<u32> {
    let end = byte_offset.checked_add(view.stride)?;
    let chunk = bytes.get(byte_offset..end)?;
    Some(view_word(chunk, view.format))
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

#[cfg(test)]
mod tests {
    use super::{
        DspMemorySpace, WordFormat, WordView, extract_view_words, scan_dsp_load_candidates,
    };

    #[test]
    fn finds_big_endian_command_stream() {
        let bytes = [
            0, 0, 0, // write P
            0, 1, 0, // P:$100
            0, 0, 2, // two words
            0x12, 0x34, 0x56, 0xab, 0xcd, 0xef, 0, 0, 1, // write X
            0, 2, 0, // X:$200
            0, 0, 8, // eight words
            1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8,
        ];

        let hits = scan_dsp_load_candidates(&bytes, 4);

        assert!(!hits.is_empty());
        assert_eq!(hits[0].byte_offset, 0);
        assert_eq!(hits[0].view.format, WordFormat::BigEndian24);
        assert_eq!(hits[0].blocks[0].space, DspMemorySpace::Program);
        assert_eq!(hits[0].blocks[1].space, DspMemorySpace::X);
    }

    #[test]
    fn ignores_single_tiny_block() {
        let bytes = [
            0, 0, 0, // write P
            0, 1, 0, // P:$100
            0, 0, 1, // one word
            0x12, 0x34, 0x56,
        ];

        assert!(scan_dsp_load_candidates(&bytes, 4).is_empty());
    }

    #[test]
    fn previews_candidate_block_words() {
        let bytes = [
            0, 0, 0, // write P
            0, 1, 0, // P:$100
            0, 0, 2, // two words
            0x12, 0x34, 0x56, 0xab, 0xcd, 0xef, 0, 0, 1, // write X
            0, 2, 0, // X:$200
            0, 0, 8, // eight words
            1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8,
        ];
        let hits = scan_dsp_load_candidates(&bytes, 1);
        let previews = super::preview_candidate_blocks(&bytes, &hits[0], 2);

        assert_eq!(hits[0].stream_byte_len(), bytes.len());
        assert_eq!(previews[0].first_words, [0x12_34_56, 0xab_cd_ef]);
        assert_eq!(previews[1].first_words, [0x01_01_01, 0x02_02_02]);
    }

    #[test]
    fn extracts_candidate_memory_image() {
        let bytes = [
            0, 0, 0, // write P
            0, 1, 0, // P:$100
            0, 0, 8, // eight words
            0x12, 0x34, 0x56, 0xab, 0xcd, 0xef, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6,
            6, 0, 0, 4, // jump
            0, 1, 0, // entry P:$100
        ];

        let hits = scan_dsp_load_candidates(&bytes, 1);
        let image = super::extract_candidate_image(&bytes, &hits[0]).unwrap();

        assert_eq!(image.entry_point, Some(0x100));
        assert_eq!(image.data_word_count(), 8);
        assert_eq!(image.writes[0].space, DspMemorySpace::Program);
        assert_eq!(image.writes[0].address, 0x100);
        assert_eq!(image.writes[0].words[0..2], [0x12_34_56, 0xab_cd_ef]);
    }

    #[test]
    fn extracts_no_view_words_for_offsets_at_or_past_eof() {
        let view = WordView {
            stride: 3,
            offset: 0,
            format: WordFormat::BigEndian24,
        };
        let bytes = [0x12, 0x34, 0x56];

        assert!(extract_view_words(&bytes, view, bytes.len(), 1).is_empty());
        assert!(extract_view_words(&bytes, view, bytes.len() + 1, 1).is_empty());
    }
}
