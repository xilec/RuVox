//! The binary word dictionary of the stress stage.
//!
//! The file is read-only and is looked up without parsing: a word is a
//! sequence of letter codes, blocks are front-coded, and the search walks the
//! block index and then the block itself. The format (version 1, integers
//! little-endian):
//!
//! ```text
//! header, 24 bytes:
//!   char[4] "GEWD"
//!   u32     version
//!   u32     words
//!   u32     blocks
//!   u32     words in a block (the last block may hold fewer)
//!   u32     bytes of the block data
//! u32 x blocks    where each block starts in the block data
//! block data      the words in ascending letter-code order, block after
//!                 block; a word is
//!   u8      letters shared with the previous word of the block
//!   u8      letters that follow
//!   u8 x n  letter codes: 1 '-', 2..7 'а'..'е', 8 'ё', 9..34 'ж'..'я'
//!   u8 x n  marked letters, n >= 1: a position 0..126, bit 7 set on all
//!           but the last
//! u32       Adler-32 of all the bytes before it
//! ```
//!
//! A word is at most 127 letters.

use std::path::Path;

use crate::error::{Error, Result};

/// The longest word the dictionary can hold.
pub(crate) const MAX_LETTERS: usize = 127;

const HEADER_SIZE: usize = 24;
const CHECKSUM_SIZE: usize = 4;
const VERSION: u32 = 1;
const MORE_MARKS: u8 = 0x80;
const MAGIC: &[u8; 4] = b"GEWD";

/// The marked letters of a word: a bit per letter of the dictionary key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Marks {
    bits: u128,
}

impl Marks {
    pub(crate) fn test(&self, letter: usize) -> bool {
        letter < 128 && (self.bits >> letter) & 1 == 1
    }

    fn set(&mut self, letter: usize) {
        if letter < 128 {
            self.bits |= 1 << letter;
        }
    }

    pub(crate) fn reset(&mut self, letter: usize) {
        if letter < 128 {
            self.bits &= !(1 << letter);
        }
    }
}

/// A parsed word dictionary over the whole file.
#[derive(Debug)]
pub struct StressDict {
    data: Vec<u8>,
    words: usize,
    blocks: usize,
    data_size: usize,
}

impl StressDict {
    /// Read and validate a dictionary file.
    pub(crate) fn load(path: &Path, name: &str, verify: bool) -> Result<Self> {
        let data = std::fs::read(path)
            .map_err(|e| Error::BundleCorrupt(format!("cannot read {}: {e}", path.display())))?;
        Self::from_bytes(name, data, verify)
    }

    /// Validate `data` as a dictionary named `name`.
    pub(crate) fn from_bytes(name: &str, data: Vec<u8>, verify: bool) -> Result<Self> {
        let fail = |what: String| Error::BundleCorrupt(format!("word dictionary '{name}': {what}"));
        if data.len() < HEADER_SIZE + CHECKSUM_SIZE {
            return Err(fail(format!("the file is truncated: {} bytes", data.len())));
        }
        if &data[..4] != MAGIC {
            return Err(fail("not a word dictionary".to_string()));
        }
        let version = read_u32(&data, 4);
        if version != VERSION {
            return Err(fail(format!(
                "unsupported version {version}, expected {VERSION}"
            )));
        }
        let words = read_u32(&data, 8) as usize;
        let blocks = read_u32(&data, 12) as usize;
        let block_words = read_u32(&data, 16) as u64;
        let data_size = read_u32(&data, 20) as usize;
        let expected =
            HEADER_SIZE as u64 + 4 * blocks as u64 + data_size as u64 + CHECKSUM_SIZE as u64;
        if expected != data.len() as u64 {
            return Err(fail(format!(
                "the file is truncated or damaged: {} bytes, the header describes {expected}",
                data.len()
            )));
        }
        if block_words == 0 || (words as u64).div_ceil(block_words) != blocks as u64 {
            return Err(fail("the header is damaged".to_string()));
        }
        if verify {
            let stored = read_u32(&data, data.len() - CHECKSUM_SIZE);
            let computed = adler32(&data[..data.len() - CHECKSUM_SIZE]);
            if stored != computed {
                return Err(fail("the file is damaged: wrong checksum".to_string()));
            }
        }
        Ok(Self {
            data,
            words,
            blocks,
            data_size,
        })
    }

    /// The marked letters of a word of lower-case Russian letters and
    /// hyphens, if the dictionary has it.
    pub(crate) fn find(&self, word: &str) -> Option<Marks> {
        let mut key = [0u8; MAX_LETTERS];
        let mut key_size = 0;
        for ch in word.chars() {
            let code = letter_code(ch);
            if code == 0 || key_size == MAX_LETTERS {
                return None;
            }
            key[key_size] = code;
            key_size += 1;
        }

        let (mut low, mut high) = (0usize, self.blocks);
        while low < high {
            let middle = low + (high - low) / 2;
            let block = self.block(middle);
            if block.len() < 2 || block[1] as usize > block.len() - 2 {
                return None;
            }
            let first = &block[2..2 + block[1] as usize];
            if compare(first, &key[..key_size]) != std::cmp::Ordering::Greater {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if low == 0 {
            return None;
        }

        let block = self.block(low - 1);
        let mut current = [0u8; MAX_LETTERS];
        let mut current_size = 0;
        let mut pos = 0;
        while block.len() - pos >= 2 {
            let shared = block[pos] as usize;
            let rest = block[pos + 1] as usize;
            pos += 2;
            if shared > current_size || shared + rest > MAX_LETTERS || rest >= block.len() - pos {
                return None;
            }
            current[shared..shared + rest].copy_from_slice(&block[pos..pos + rest]);
            current_size = shared + rest;
            pos += rest;
            let mut marks = Marks::default();
            loop {
                if pos == block.len() {
                    return None;
                }
                let byte = block[pos];
                pos += 1;
                marks.set((byte & !MORE_MARKS) as usize);
                if byte & MORE_MARKS == 0 {
                    break;
                }
            }
            let order = compare(&current[..current_size], &key[..key_size]);
            match order {
                std::cmp::Ordering::Equal => return Some(marks),
                std::cmp::Ordering::Greater => break,
                std::cmp::Ordering::Less => {}
            }
        }
        None
    }

    /// The number of words in the dictionary.
    pub fn len(&self) -> usize {
        self.words
    }

    /// Whether the dictionary has no words.
    pub fn is_empty(&self) -> bool {
        self.words == 0
    }

    fn block(&self, index: usize) -> &[u8] {
        let offsets = HEADER_SIZE;
        let blocks_data = offsets + 4 * self.blocks;
        let begin = read_u32(&self.data, offsets + 4 * index) as usize;
        let end = if index + 1 < self.blocks {
            read_u32(&self.data, offsets + 4 * (index + 1)) as usize
        } else {
            self.data_size
        };
        if begin > end || end > self.data_size {
            return &[];
        }
        &self.data[blocks_data + begin..blocks_data + end]
    }
}

/// The letter code of a word symbol; 0 for a symbol outside the alphabet.
fn letter_code(ch: char) -> u8 {
    match ch {
        '-' => 1,
        'ё' => 8,
        'а'..='е' => 2 + (ch as u32 - 'а' as u32) as u8,
        'ж'..='я' => 9 + (ch as u32 - 'ж' as u32) as u8,
        _ => 0,
    }
}

fn read_u32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

fn compare(left: &[u8], right: &[u8]) -> std::cmp::Ordering {
    left.cmp(right)
}

/// Adler-32 as zlib computes it.
fn adler32(data: &[u8]) -> u32 {
    const MODULO: u32 = 65521;
    const MAX_CHUNK: usize = 5552;
    let mut low: u32 = 1;
    let mut high: u32 = 0;
    for chunk in data.chunks(MAX_CHUNK) {
        for byte in chunk {
            low += *byte as u32;
            high += low;
        }
        low %= MODULO;
        high %= MODULO;
    }
    (high << 16) | low
}
/// The dictionary encoder of the unit tests.
#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// Encode one dictionary file; `words` are `(word, marked letters)`.
    pub(crate) fn encode(words: &[(&str, &[usize])], block_words: usize) -> Vec<u8> {
        let blocks = words.len().div_ceil(block_words);
        let mut offsets = Vec::with_capacity(blocks);
        let mut block_data = Vec::new();
        for block in words.chunks(block_words) {
            offsets.push(block_data.len() as u32);
            let mut previous: Vec<u8> = Vec::new();
            for (word, marks) in block {
                let codes: Vec<u8> = word.chars().map(letter_code).collect();
                let shared = codes
                    .iter()
                    .zip(previous.iter())
                    .take_while(|(left, right)| left == right)
                    .count();
                block_data.push(shared as u8);
                block_data.push((codes.len() - shared) as u8);
                block_data.extend_from_slice(&codes[shared..]);
                for (index, mark) in marks.iter().enumerate() {
                    let more = if index + 1 < marks.len() {
                        MORE_MARKS
                    } else {
                        0
                    };
                    block_data.push(*mark as u8 | more);
                }
                previous = codes;
            }
        }
        let mut file = Vec::new();
        file.extend_from_slice(MAGIC);
        file.extend_from_slice(&VERSION.to_le_bytes());
        file.extend_from_slice(&(words.len() as u32).to_le_bytes());
        file.extend_from_slice(&(blocks as u32).to_le_bytes());
        file.extend_from_slice(&(block_words as u32).to_le_bytes());
        file.extend_from_slice(&(block_data.len() as u32).to_le_bytes());
        for offset in offsets {
            file.extend_from_slice(&offset.to_le_bytes());
        }
        file.extend_from_slice(&block_data);
        let check = adler32(&file);
        file.extend_from_slice(&check.to_le_bytes());
        file
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Encode one dictionary file; `words` are `(word, marked letters)`.
    fn build(words: &[(&str, &[usize])], block_words: usize, checksum: bool) -> Vec<u8> {
        let mut data = super::test_support::encode(words, block_words);
        if !checksum {
            let at = data.len() - 4;
            data[at..].fill(0);
        }
        data
    }

    fn marks(letters: &[usize]) -> Marks {
        let mut marks = Marks::default();
        for letter in letters {
            marks.set(*letter);
        }
        marks
    }

    #[test]
    fn finds_words_in_several_blocks() {
        let data = build(
            &[
                ("ёж", &[0]),
                ("замок", &[1]),
                ("кот", &[2]),
                ("молоко", &[2]),
                ("собака", &[3]),
            ],
            2,
            true,
        );
        let dict = StressDict::from_bytes("stress.dict", data, true).unwrap();
        assert_eq!(dict.len(), 5);
        assert_eq!(dict.find("ёж"), Some(marks(&[0])));
        assert_eq!(dict.find("замок"), Some(marks(&[1])));
        assert_eq!(dict.find("кот"), Some(marks(&[2])));
        assert_eq!(dict.find("молоко"), Some(marks(&[2])));
        assert_eq!(dict.find("собака"), Some(marks(&[3])));
        assert_eq!(dict.find("собаки"), None);
        assert_eq!(dict.find(""), None);
        assert_eq!(dict.find("замок!"), None);
        assert_eq!(dict.find("zaмok"), None);
    }

    #[test]
    fn hyphens_are_letters_of_the_key() {
        let data = build(&[("кто-то", &[4])], 4, true);
        let dict = StressDict::from_bytes("stress.dict", data, true).unwrap();
        assert_eq!(dict.find("кто-то"), Some(marks(&[4])));
        assert_eq!(dict.find("ктото"), None);
    }

    #[test]
    fn multi_letter_marks_are_read() {
        let data = build(&[("молоко", &[0, 2, 4])], 4, true);
        let dict = StressDict::from_bytes("stress.dict", data, true).unwrap();
        let found = dict.find("молоко").unwrap();
        assert!(found.test(0) && found.test(2) && found.test(4));
        assert!(!found.test(1) && !found.test(3) && !found.test(5));
    }

    #[test]
    fn bad_checksum_is_rejected_when_verified() {
        let mut data = build(&[("замок", &[1])], 4, true);
        let last = data.len() - 1;
        data[last] ^= 0xFF;
        let error = StressDict::from_bytes("stress.dict", data.clone(), true).unwrap_err();
        assert!(matches!(error, Error::BundleCorrupt(_)));
        assert!(format!("{error}").contains("stress.dict"));
        assert!(format!("{error}").contains("checksum"));
        // Without verification the file is accepted; the lookup stays in the
        // file and is allowed to find nothing.
        assert!(StressDict::from_bytes("stress.dict", data, false).is_ok());
    }

    #[test]
    fn truncation_is_rejected() {
        let data = build(&[("замок", &[1]), ("кот", &[2])], 2, true);
        let error = StressDict::from_bytes("stress.dict", data[..data.len() - 1].to_vec(), true)
            .unwrap_err();
        assert!(format!("{error}").contains("truncated or damaged"));
        let only_header = build(&[("замок", &[1])], 4, true)[..20].to_vec();
        let error = StressDict::from_bytes("stress.dict", only_header, true).unwrap_err();
        assert!(format!("{error}").contains("truncated"));
    }

    #[test]
    fn header_is_validated() {
        let mut data = build(&[("замок", &[1])], 4, true);
        let mut magic = data.clone();
        magic[0] = b'X';
        assert!(StressDict::from_bytes("stress.dict", magic, true).is_err());
        let mut version = data.clone();
        version[4] = 2;
        assert!(
            format!(
                "{}",
                StressDict::from_bytes("stress.dict", version, true).unwrap_err()
            )
            .contains("unsupported version")
        );
        // A block size of zero contradicts the block count.
        data[16..20].copy_from_slice(&0u32.to_le_bytes());
        assert!(
            format!(
                "{}",
                StressDict::from_bytes("stress.dict", data, true).unwrap_err()
            )
            .contains("header is damaged")
        );
    }

    #[test]
    fn unsorted_block_finds_nothing_beyond_the_order() {
        // The format promises sorted blocks; a damaged order must not panic
        // and must not return a word that is out of place.
        let data = build(&[("кот", &[2]), ("ёж", &[0])], 4, true);
        let dict = StressDict::from_bytes("stress.dict", data, true).unwrap();
        assert_eq!(dict.find("ёж"), None);
        assert_eq!(dict.find("кот"), Some(marks(&[2])));
        assert_eq!(dict.find("молоко"), None);
    }

    #[test]
    fn adler32_matches_zlib_examples() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"abc"), 0x024d0127);
    }
}
