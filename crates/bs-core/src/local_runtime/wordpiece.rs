#![forbid(unsafe_code)]
//! Pure-Rust WordPiece tokenizer for `vocab.txt` static semantic embedding tables.
//!
//! Zero external dependencies, `#![forbid(unsafe_code)]`, bounded vocabulary and
//! per-word length caps to guard against adversarial inputs, and basic Unicode
//! punctuation, Latin-1 accent folding, and CJK character splitting matching
//! standard lowercase WordPiece pre-tokenization.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::{LocalRuntimeError, MAX_CONTEXT_TOKENS};

/// Standard WordPiece unknown-token marker.
pub const UNK_TOKEN: &str = "[UNK]";

/// Prefix marking continuation subwords in a WordPiece vocabulary.
pub const CONTINUATION_PREFIX: &str = "##";

/// Maximum Unicode scalar count allowed in a single word before emitting `[UNK]`.
pub const MAX_INPUT_CHARS_PER_WORD: usize = 100;

/// Maximum vocabulary entries accepted when loading a `vocab.txt` file.
pub const MAX_VOCAB_ENTRIES: usize = 250_000;

/// Maximum on-disk byte size accepted for a `vocab.txt` file (8 MiB).
pub const MAX_VOCAB_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Pure-Rust greedy longest-match WordPiece tokenizer backed by a `vocab.txt` table.
#[derive(Debug, Clone)]
pub struct WordPieceTokenizer {
    vocab: Vec<String>,
    token_to_id: HashMap<String, usize>,
    unk_id: usize,
}

impl WordPieceTokenizer {
    /// Parses a newline-delimited `vocab.txt` string (one token per line).
    ///
    /// Preserves line index order (ignoring trailing blank lines), keeps the first
    /// occurrence if duplicate lines appear, and requires `[UNK]` to be present.
    pub fn from_vocab_txt(text: &str) -> Result<Self, LocalRuntimeError> {
        let mut vocab = Vec::new();
        let mut token_to_id = HashMap::new();
        let mut unk_id = None;

        for raw_line in text.lines() {
            let token = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            if token.is_empty() {
                continue;
            }
            if vocab.len() >= MAX_VOCAB_ENTRIES {
                return Err(LocalRuntimeError::InvalidAsset {
                    reason: format!(
                        "WordPiece vocabulary exceeds maximum {MAX_VOCAB_ENTRIES} entries"
                    ),
                });
            }
            let id = vocab.len();
            if token == UNK_TOKEN && unk_id.is_none() {
                unk_id = Some(id);
            }
            let owned = token.to_string();
            token_to_id.entry(owned.clone()).or_insert(id);
            vocab.push(owned);
        }

        if vocab.is_empty() {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: "WordPiece vocabulary is empty".to_string(),
            });
        }
        let unk_id = unk_id.ok_or_else(|| LocalRuntimeError::InvalidAsset {
            reason: format!("WordPiece vocabulary is missing required {UNK_TOKEN} token"),
        })?;

        Ok(Self {
            vocab,
            token_to_id,
            unk_id,
        })
    }

    /// Loads a `vocab.txt` file from disk with a strict byte-size upper bound.
    pub fn from_vocab_file(path: &Path) -> Result<Self, LocalRuntimeError> {
        let meta = fs::metadata(path).map_err(|e| LocalRuntimeError::InvalidAsset {
            reason: format!("failed to stat vocab file '{}': {e}", path.display()),
        })?;
        if !meta.is_file() {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!("vocab path '{}' is not a regular file", path.display()),
            });
        }
        if meta.len() > MAX_VOCAB_FILE_BYTES {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "vocab file '{}' size {} exceeds cap {MAX_VOCAB_FILE_BYTES}",
                    path.display(),
                    meta.len()
                ),
            });
        }
        let text = fs::read_to_string(path).map_err(|e| LocalRuntimeError::InvalidAsset {
            reason: format!("failed to read vocab file '{}': {e}", path.display()),
        })?;
        Self::from_vocab_txt(&text)
    }

    /// Total number of vocabulary entries (including special tokens).
    #[must_use]
    pub const fn len(&self) -> usize {
        self.vocab.len()
    }

    /// Returns `true` if the vocabulary has no entries.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.vocab.is_empty()
    }

    /// Vocabulary index of the `[UNK]` token.
    #[must_use]
    pub const fn unk_id(&self) -> usize {
        self.unk_id
    }

    /// Returns the vocabulary index for an exact token string, if present.
    #[must_use]
    pub fn token_id(&self, token: &str) -> Option<usize> {
        self.token_to_id.get(token).copied()
    }

    /// Returns the vocabulary string for `id`, if in bounds.
    #[must_use]
    pub fn token_at(&self, id: usize) -> Option<&str> {
        self.vocab.get(id).map(String::as_str)
    }

    /// Tokenizes `text` into WordPiece vocabulary IDs, hard-capped at
    /// `max_tokens.min(MAX_CONTEXT_TOKENS)`.
    #[optimize(speed)]
    #[must_use]
    pub fn tokenize(&self, text: &str, max_tokens: usize) -> Vec<usize> {
        let cap = max_tokens.min(MAX_CONTEXT_TOKENS);
        if cap == 0 || text.is_empty() {
            return Vec::new();
        }

        let mut ids = Vec::new();
        let mut word = String::new();
        let mut candidate = String::new();
        let mut sub_ids = Vec::new();
        let mut char_starts = Vec::new();

        for ch in text.chars() {
            if is_combining_mark(ch) {
                continue;
            }
            if ch.is_whitespace() || is_control(ch) {
                if !word.is_empty() {
                    self.push_word(
                        &word,
                        cap,
                        &mut ids,
                        &mut candidate,
                        &mut sub_ids,
                        &mut char_starts,
                    );
                    word.clear();
                    if ids.len() >= cap {
                        return ids;
                    }
                }
                continue;
            }
            if is_cjk_char(ch) || is_basic_punctuation(ch) {
                if !word.is_empty() {
                    self.push_word(
                        &word,
                        cap,
                        &mut ids,
                        &mut candidate,
                        &mut sub_ids,
                        &mut char_starts,
                    );
                    word.clear();
                    if ids.len() >= cap {
                        return ids;
                    }
                }
                for lower in ch.to_lowercase() {
                    word.push(fold_latin_accent(lower));
                }
                self.push_word(
                    &word,
                    cap,
                    &mut ids,
                    &mut candidate,
                    &mut sub_ids,
                    &mut char_starts,
                );
                word.clear();
                if ids.len() >= cap {
                    return ids;
                }
                continue;
            }
            for lower in ch.to_lowercase() {
                word.push(fold_latin_accent(lower));
            }
        }

        if !word.is_empty() && ids.len() < cap {
            self.push_word(
                &word,
                cap,
                &mut ids,
                &mut candidate,
                &mut sub_ids,
                &mut char_starts,
            );
        }

        ids
    }

    /// Tokenizes `text` into borrowed vocabulary token strings for inspection/testing.
    #[must_use]
    pub fn tokenize_to_strs<'a>(&'a self, text: &str, max_tokens: usize) -> Vec<&'a str> {
        self.tokenize(text, max_tokens)
            .into_iter()
            .filter_map(|id| self.token_at(id))
            .collect()
    }

    #[optimize(speed)]
    fn push_word(
        &self,
        word: &str,
        cap: usize,
        out: &mut Vec<usize>,
        candidate: &mut String,
        sub_ids: &mut Vec<usize>,
        char_starts: &mut Vec<usize>,
    ) {
        if out.len() >= cap || word.is_empty() {
            return;
        }
        char_starts.clear();
        char_starts.extend(word.char_indices().map(|(idx, _)| idx));
        if char_starts.len() > MAX_INPUT_CHARS_PER_WORD {
            out.push(self.unk_id);
            return;
        }
        char_starts.push(word.len());

        // Fast path: full word is directly in vocab.
        if let Some(&id) = self.token_to_id.get(word) {
            out.push(id);
            return;
        }

        sub_ids.clear();
        let n_chars = char_starts.len() - 1;
        let mut start = 0usize;
        let mut is_bad = false;

        while start < n_chars {
            let mut end = n_chars;
            let mut matched = None;
            let start_byte = char_starts[start];

            while start < end {
                let end_byte = char_starts[end];
                let slice = &word[start_byte..end_byte];
                let lookup = if start == 0 {
                    slice
                } else {
                    candidate.clear();
                    candidate.push_str(CONTINUATION_PREFIX);
                    candidate.push_str(slice);
                    candidate.as_str()
                };
                if let Some(&id) = self.token_to_id.get(lookup) {
                    matched = Some(id);
                    break;
                }
                end -= 1;
            }

            if let Some(id) = matched {
                sub_ids.push(id);
                start = end;
            } else {
                is_bad = true;
                break;
            }
        }

        if is_bad {
            out.push(self.unk_id);
        } else {
            let remaining = cap - out.len();
            out.extend(sub_ids.iter().copied().take(remaining));
        }
    }
}

#[inline]
const fn is_combining_mark(ch: char) -> bool {
    matches!(ch, '\u{0300}'..='\u{036F}')
}

#[inline]
fn is_control(ch: char) -> bool {
    if matches!(ch, '\t' | '\n' | '\r') {
        return false;
    }
    ch.is_control()
}

#[inline]
const fn is_basic_punctuation(ch: char) -> bool {
    if ch.is_ascii_punctuation() {
        return true;
    }
    matches!(
        ch,
        '\u{00A1}'..='\u{00BF}'
            | '\u{2010}'..='\u{2027}'
            | '\u{2030}'..='\u{205E}'
            | '\u{3001}'..='\u{3003}'
            | '\u{3008}'..='\u{3011}'
            | '\u{3014}'..='\u{301F}'
            | '\u{FF01}'..='\u{FF0F}'
            | '\u{FF1A}'..='\u{FF20}'
            | '\u{FF3B}'..='\u{FF40}'
            | '\u{FF5B}'..='\u{FF65}'
    )
}

#[inline]
const fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{4E00}'..='\u{9FFF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{2A6DF}'
            | '\u{2A700}'..='\u{2B73F}'
            | '\u{2B740}'..='\u{2B81F}'
            | '\u{2B820}'..='\u{2CEAF}'
            | '\u{2F800}'..='\u{2FA1F}'
    )
}

#[inline]
const fn fold_latin_accent(ch: char) -> char {
    match ch {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}
