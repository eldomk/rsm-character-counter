// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Undo/redo history for the text box.
//!
//! Every change goes through here: typing and deleting in the text box as well as
//! clearing, loading a file and clipboard auto-fetch. Consecutive single-character
//! typing (or deleting) within a short time is merged into one undo step, like
//! common text editors.

use std::time::{Duration, Instant};

const MAX_ENTRIES: usize = 200;
const MERGE_WINDOW: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Insert,
    Delete,
}

/// The run of single-character edits that the next edit may join.
#[derive(Clone, Copy, Debug)]
struct Group {
    kind: Kind,
    /// Cursor byte offset after the last edit of the run.
    pos: usize,
    at: Instant,
}

/// `old[start..start + removed]` was replaced by `inserted`.
struct Diff<'a> {
    start: usize,
    removed: usize,
    inserted: &'a str,
}

fn diff<'a>(old: &str, new: &'a str) -> Diff<'a> {
    let prefix: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let suffix: usize = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    Diff {
        start: prefix,
        removed: old.len() - prefix - suffix,
        inserted: &new[prefix..new.len() - suffix],
    }
}

fn is_single_char(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some() && chars.next().is_none()
}

/// Cursor position after turning `from` into `to`: the end of the changed region in `to`.
fn cursor_after(from: &str, to: &str) -> usize {
    let d = diff(from, to);
    d.start + d.inserted.len()
}

#[derive(Default)]
pub struct History {
    current: String,
    undo: Vec<String>,
    redo: Vec<String>,
    group: Option<Group>,
}

impl History {
    #[cfg(test)]
    fn current(&self) -> &str {
        &self.current
    }

    fn push_undo(&mut self, text: String) {
        self.undo.push(text);
        if self.undo.len() > MAX_ENTRIES {
            self.undo.remove(0);
        }
    }

    /// Records an edit typed in the text box. Small consecutive edits are merged.
    pub fn record_edit(&mut self, new: &str, now: Instant) {
        if new == self.current {
            return;
        }
        let d = diff(&self.current, new);
        let removed = &self.current[d.start..d.start + d.removed];

        // (kind, start of the edit, end of the edit, cursor afterwards)
        let edit = if d.removed == 0 && is_single_char(d.inserted) && d.inserted != "\n" {
            Some((Kind::Insert, d.start, d.start, d.start + d.inserted.len()))
        } else if d.inserted.is_empty() && is_single_char(removed) {
            Some((Kind::Delete, d.start, d.start + d.removed, d.start))
        } else {
            None
        };

        let merged = match (edit, self.group) {
            (Some((kind, start, end, _)), Some(g))
                if kind == g.kind && now.duration_since(g.at) < MERGE_WINDOW =>
            {
                match kind {
                    Kind::Insert => start == g.pos,
                    // Backspace ends where the cursor was; forward delete starts there.
                    Kind::Delete => end == g.pos || start == g.pos,
                }
            }
            _ => false,
        };

        if !merged {
            let previous = std::mem::take(&mut self.current);
            self.push_undo(previous);
        }
        self.redo.clear();
        self.current = new.to_string();
        self.group = edit.map(|(kind, _, _, pos)| Group { kind, pos, at: now });
    }

    /// Records a change made by the app (clear, file load, clipboard fetch).
    /// It is always its own undo step.
    pub fn record_replace(&mut self, new: &str) {
        self.group = None;
        if new == self.current {
            return;
        }
        let previous = std::mem::replace(&mut self.current, new.to_string());
        self.push_undo(previous);
        self.redo.clear();
    }

    /// Returns the restored text and where to put the cursor.
    pub fn undo(&mut self) -> Option<(String, usize)> {
        let previous = self.undo.pop()?;
        self.group = None;
        let cursor = cursor_after(&self.current, &previous);
        let current = std::mem::replace(&mut self.current, previous);
        self.redo.push(current);
        Some((self.current.clone(), cursor))
    }

    /// Returns the restored text and where to put the cursor.
    pub fn redo(&mut self) -> Option<(String, usize)> {
        let next = self.redo.pop()?;
        self.group = None;
        let cursor = cursor_after(&self.current, &next);
        let current = std::mem::replace(&mut self.current, next);
        self.undo.push(current);
        Some((self.current.clone(), cursor))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_text(h: &mut History, text: &str, mut now: Instant) -> Instant {
        let mut s = h.current().to_string();
        for c in text.chars() {
            s.push(c);
            h.record_edit(&s, now);
            now += Duration::from_millis(100);
        }
        now
    }

    #[test]
    fn typing_is_merged_and_undone_at_once() {
        let mut h = History::default();
        let t = Instant::now();
        type_text(&mut h, "hello", t);
        assert_eq!(h.undo(), Some((String::new(), 0)));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo(), Some(("hello".into(), 5)));
    }

    #[test]
    fn pause_and_newline_split_groups() {
        let mut h = History::default();
        let t = Instant::now();
        let t = type_text(&mut h, "ab", t);
        let t = type_text(&mut h, "cd", t + Duration::from_secs(2));
        type_text(&mut h, "\nef", t);
        assert_eq!(h.undo().unwrap().0, "abcd\n");
        assert_eq!(h.undo().unwrap().0, "abcd");
        assert_eq!(h.undo().unwrap().0, "ab");
        assert_eq!(h.undo().unwrap().0, "");
    }

    #[test]
    fn backspaces_are_merged() {
        let mut h = History::default();
        let t = Instant::now();
        h.record_replace("こんにちは");
        h.record_edit("こんにち", t);
        h.record_edit("こんに", t + Duration::from_millis(100));
        h.record_edit("こん", t + Duration::from_millis(200));
        let (text, cursor) = h.undo().unwrap();
        assert_eq!(text, "こんにちは");
        assert_eq!(cursor, "こんにちは".len());
        assert_eq!(h.undo().unwrap().0, "");
    }

    #[test]
    fn forward_deletes_are_merged() {
        let mut h = History::default();
        let t = Instant::now();
        h.record_replace("abcdef");
        h.record_edit("abdef", t);
        h.record_edit("abef", t + Duration::from_millis(100));
        assert_eq!(h.undo(), Some(("abcdef".into(), 4)));
    }

    #[test]
    fn app_changes_are_separate_steps() {
        let mut h = History::default();
        let t = Instant::now();
        type_text(&mut h, "abc", t);
        h.record_replace("");
        h.record_replace("from clipboard");
        assert_eq!(h.undo().unwrap().0, "");
        assert_eq!(h.undo().unwrap().0, "abc");
    }

    #[test]
    fn paste_is_its_own_step_and_new_edit_clears_redo() {
        let mut h = History::default();
        let t = Instant::now();
        type_text(&mut h, "ab", t);
        h.record_edit("abPASTED", t + Duration::from_millis(250));
        assert_eq!(h.undo(), Some(("ab".into(), 2)));
        h.record_edit("abx", t + Duration::from_millis(300));
        assert_eq!(h.redo(), None);
    }
}
