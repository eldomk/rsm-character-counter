// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Text statistics. Semantics follow the legacy (Electron/JavaScript) version.

use encoding_rs::{EncoderResult, SHIFT_JIS};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub with_spaces: usize,
    pub without_newlines: usize,
    pub without_spaces_and_newlines: usize,
    pub lines: usize,
    pub english_words: usize,
    pub bytes_utf8: usize,
    pub bytes_utf16: usize,
    pub bytes_shift_jis: usize,
    pub bytes_euc_jp: usize,
    pub bytes_jis: usize,
    pub manuscript_pages: usize,
}

/// Characters matched by JavaScript's `\s`.
fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// Equivalent of `text.match(/[A-Za-z]+(?:[-'][A-Za-z]+)*/g).length`.
fn count_english_words(text: &str) -> usize {
    let b = text.as_bytes();
    let mut i = 0;
    let mut count = 0;
    while i < b.len() {
        if !b[i].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        count += 1;
        while i < b.len() && b[i].is_ascii_alphabetic() {
            i += 1;
        }
        // (?:[-'][A-Za-z]+)*
        while i + 1 < b.len() && (b[i] == b'-' || b[i] == b'\'') && b[i + 1].is_ascii_alphabetic() {
            i += 1;
            while i < b.len() && b[i].is_ascii_alphabetic() {
                i += 1;
            }
        }
    }
    count
}

/// Byte classes of Shift_JIS output, used to derive EUC-JP and JIS sizes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum JaClass {
    Ascii,
    HalfwidthKana,
    DoubleByte,
}

/// Encodes to Shift_JIS (CP932) and classifies every output character.
/// Unmappable characters become `?` once per UTF-16 code unit, like encoding-japanese.
fn shift_jis_classes(text: &str) -> Vec<JaClass> {
    let mut encoder = SHIFT_JIS.new_encoder();
    let mut out = vec![0u8; 64];
    let mut classes = Vec::with_capacity(text.len());
    let mut sjis = Vec::with_capacity(text.len());
    let mut rest = text;
    loop {
        let (result, read, written) =
            encoder.encode_from_utf8_without_replacement(rest, &mut out, true);
        sjis.extend_from_slice(&out[..written]);
        rest = &rest[read..];
        match result {
            EncoderResult::InputEmpty => break,
            EncoderResult::OutputFull => {}
            EncoderResult::Unmappable(c) => {
                sjis.extend(std::iter::repeat_n(b'?', c.len_utf16()));
            }
        }
    }
    let mut i = 0;
    while i < sjis.len() {
        let b = sjis[i];
        if b < 0x80 {
            classes.push(JaClass::Ascii);
            i += 1;
        } else if (0xA1..=0xDF).contains(&b) {
            classes.push(JaClass::HalfwidthKana);
            i += 1;
        } else {
            classes.push(JaClass::DoubleByte);
            i += 2;
        }
    }
    classes
}

fn byte_counts_ja(text: &str) -> (usize, usize, usize) {
    let classes = shift_jis_classes(text);
    let mut sjis = 0;
    let mut euc = 0;
    let mut jis = 0;
    let mut mode = JaClass::Ascii;
    for &c in &classes {
        if c != mode {
            jis += 3; // ESC ( B / ESC ( I / ESC $ B
            mode = c;
        }
        match c {
            JaClass::Ascii => {
                sjis += 1;
                euc += 1;
                jis += 1;
            }
            JaClass::HalfwidthKana => {
                sjis += 1;
                euc += 2; // SS2 + byte
                jis += 1;
            }
            JaClass::DoubleByte => {
                sjis += 2;
                euc += 2;
                jis += 2;
            }
        }
    }
    if mode != JaClass::Ascii {
        jis += 3;
    }
    (sjis, euc, jis)
}

pub fn count(text: &str) -> Counts {
    let with_spaces = text.chars().count();
    let without_newlines = text.chars().filter(|&c| c != '\n' && c != '\r').count();
    let without_spaces_and_newlines = text.chars().filter(|&c| !is_js_whitespace(c)).count();
    let lines = if text.is_empty() {
        0
    } else {
        text.split('\n').count()
    };
    let (bytes_shift_jis, bytes_euc_jp, bytes_jis) = byte_counts_ja(text);
    Counts {
        with_spaces,
        without_newlines,
        without_spaces_and_newlines,
        lines,
        english_words: count_english_words(text),
        bytes_utf8: text.len(),
        bytes_utf16: text.encode_utf16().count() * 2,
        bytes_shift_jis,
        bytes_euc_jp,
        bytes_jis,
        manuscript_pages: without_newlines.div_ceil(400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty() {
        assert_eq!(count(""), Counts::default());
    }

    #[test]
    fn basic_counts() {
        let c = count("Hello, world!\r\nこんにちは　世界\n");
        assert_eq!(c.with_spaces, 24);
        assert_eq!(c.without_newlines, 21);
        assert_eq!(c.without_spaces_and_newlines, 19);
        assert_eq!(c.lines, 3);
        assert_eq!(c.english_words, 2);
    }

    #[test]
    fn english_words() {
        assert_eq!(count_english_words("don't stop-me now - 'quoted' x-"), 5);
        assert_eq!(count_english_words("日本語abc123def"), 2);
    }

    #[test]
    fn bytes() {
        let c = count("aあｱ");
        assert_eq!(c.bytes_utf8, 1 + 3 + 3);
        assert_eq!(c.bytes_utf16, 6);
        assert_eq!(c.bytes_shift_jis, 1 + 2 + 1);
        assert_eq!(c.bytes_euc_jp, 1 + 2 + 2);
        // a, ESC$B, あ, ESC(I, ｱ, ESC(B
        assert_eq!(c.bytes_jis, 1 + 3 + 2 + 3 + 1 + 3);
    }

    #[test]
    fn unmappable_and_surrogates() {
        let c = count("😀");
        assert_eq!(c.with_spaces, 1);
        assert_eq!(c.bytes_utf16, 4);
        assert_eq!(c.bytes_shift_jis, 2);
    }

    #[test]
    fn manuscript_pages() {
        assert_eq!(count(&"あ".repeat(400)).manuscript_pages, 1);
        assert_eq!(count(&"あ".repeat(401)).manuscript_pages, 2);
    }
}
