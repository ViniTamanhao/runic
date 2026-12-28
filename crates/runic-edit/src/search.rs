//! Literal, non-overlapping search in committed UTF-8 source coordinates.
use rune::TextEdit;
use std::ops::Range;
use unicase::UniCase;

/// Encapsulated per-editor search state with independent query history.
#[derive(Default)]
pub struct SearchState {
    open: bool,
    pub(crate) query: TextEdit,
    sensitive: bool,
    hits: Vec<Range<usize>>,
    index: usize,
    version: u64,
}

impl SearchState {
    /// Whether the host should render the query input.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Committed query, retained across close and reopen.
    pub fn query(&self) -> &str {
        &self.query.text
    }

    /// Whether the visible query field holds focus.
    pub fn is_query_focused(&self) -> bool {
        self.open && self.query.focused
    }

    /// Whether the query has uncommitted IME text.
    pub fn is_composing(&self) -> bool {
        self.open && self.query.is_composing()
    }

    /// Whether matching is exact.
    pub fn case_sensitive(&self) -> bool {
        self.sensitive
    }

    /// Ordered committed byte ranges. Empty when closed.
    pub fn matches(&self) -> &[Range<usize>] {
        &self.hits
    }

    /// Zero-based active result, if any.
    pub fn current_index(&self) -> Option<usize> {
        (!self.hits.is_empty()).then_some(self.index)
    }

    /// Active result in committed source bytes.
    pub fn current_match(&self) -> Option<Range<usize>> {
        self.hits.get(self.index).cloned()
    }

    pub(crate) fn matches_version(&self) -> u64 {
        self.version
    }

    pub(crate) fn open(&mut self, source: &str) {
        self.open = true;
        self.query.set_selection(0, self.query.text.len());
        self.refresh(source);
    }

    pub(crate) fn close(&mut self) -> Option<Range<usize>> {
        if !self.open {
            return None;
        }
        let focused = self.query.focused;
        let current = focused.then(|| self.current_match()).flatten();
        self.open = false;
        self.query.focused = false;
        self.hits.clear();
        self.index = 0;
        self.version = self.version.wrapping_add(1);
        current
    }

    pub(crate) fn blur(&mut self) {
        self.query.focused = false;
    }

    pub(crate) fn reset(&mut self) {
        self.open = false;
        self.query = TextEdit::default();
        self.sensitive = false;
        self.hits.clear();
        self.index = 0;
        self.version = self.version.wrapping_add(1);
    }

    pub(crate) fn set_query(&mut self, query: impl Into<String>, source: &str) {
        self.open = true;
        self.query.replace_text(query);
        self.refresh(source);
    }

    pub(crate) fn set_case_sensitive(&mut self, sensitive: bool, source: &str) {
        if self.sensitive != sensitive {
            self.sensitive = sensitive;
            if self.open {
                self.refresh(source);
            }
        }
    }

    pub(crate) fn toggle_case(&mut self, source: &str) {
        self.sensitive = !self.sensitive;
        if self.open {
            self.refresh(source);
        }
    }

    pub(crate) fn refresh(&mut self, source: &str) {
        if !self.open {
            if !self.hits.is_empty() {
                self.hits.clear();
                self.version = self.version.wrapping_add(1);
            }
            self.index = 0;
            return;
        }
        self.hits = matches(source, &self.query.text, self.sensitive);
        self.index = 0;
        self.version = self.version.wrapping_add(1);
    }

    pub(crate) fn step(&mut self, back: bool) -> bool {
        let n = self.hits.len();
        if n == 0 {
            return false;
        }
        self.index = (self.index + if back { n - 1 } else { 1 }) % n;
        true
    }
}

/// Full Unicode case folding can change length. Only accept matches whose
/// endpoints correspond to boundaries in the original string.
pub fn matches(source: &str, query: &str, sensitive: bool) -> Vec<Range<usize>> {
    if query.is_empty() {
        return vec![];
    }
    let literal = |s: &str, q: &str| s.match_indices(q).map(|(i, m)| i..i + m.len()).collect();
    if sensitive {
        return literal(source, query);
    }
    let needle = UniCase::new(query).to_folded_case();
    if source.is_ascii() {
        return literal(&source.to_ascii_lowercase(), &needle);
    }
    let mut folded = String::with_capacity(source.len());
    // A one-scalar fold of equal UTF-8 width preserves all match
    // boundaries. Allocate a byte map only once this stops being true.
    let mut offsets = Vec::new();
    for (i, c) in source.char_indices() {
        let start = folded.len();
        if c.is_ascii() {
            folded.push(c.to_ascii_lowercase());
        } else {
            let part = UniCase::new(&source[i..i + c.len_utf8()]).to_folded_case();
            if offsets.is_empty() && (part.len() != c.len_utf8() || part.chars().nth(1).is_some()) {
                offsets.reserve(source.len() + 1);
                offsets.extend(0..i);
                offsets.push(i);
            }
            folded.push_str(&part);
        }
        if !offsets.is_empty() {
            debug_assert_eq!(offsets.len(), start + 1);
            offsets.resize(folded.len(), usize::MAX);
            offsets.push(i + c.len_utf8());
        }
    }
    if offsets.is_empty() {
        return literal(&folded, &needle);
    }
    let mut start = 0;
    let mut result = vec![];
    while let Some(pos) = folded[start..].find(&needle) {
        let lo = start + pos;
        let hi = lo + needle.len();
        if offsets[lo] != usize::MAX && offsets[hi] != usize::MAX {
            result.push(offsets[lo]..offsets[hi]);
            start = hi;
        } else {
            start = lo + folded[lo..].chars().next().unwrap().len_utf8();
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folded_offsets_cover_width_changes_and_equal_width_expansions() {
        for (text, query, expected) in [
            ("É台É", "é", vec![0..2, 5..7]),
            ("éßss", "s", vec![4..5, 5..6]),
            ("ßß", "ss", vec![0..2, 2..4]),
            ("éKk", "k", vec![2..5, 5..6]),
            ("İxx", "x", vec![2..3, 3..4]),
        ] {
            assert_eq!(matches(text, query, false), expected);
        }
    }

    #[test]
    fn literal_and_folded_offsets() {
        let text = "é **Straße**\r\nSTRASSE 👩🏽‍💻";
        assert_eq!(
            matches(text, "strasse", false)
                .iter()
                .map(|r| &text[r.clone()])
                .collect::<Vec<_>>(),
            ["Straße", "STRASSE"]
        );
        assert!(matches(text, "strasse", true).is_empty());
        assert!(matches(text, "", false).is_empty());
        assert_eq!(matches("sß", "ss", false), vec![1..3]);
        assert!(matches("ß", "s", false).is_empty());
        assert_eq!(matches("abcABC", "abc", false), [0..3, 3..6]);
        let large = text.repeat(5000);
        let start = std::time::Instant::now();
        let found = matches(&large, "**STRASSE**", false);
        eprintln!("{} bytes searched in {:?}", large.len(), start.elapsed());
        assert_eq!(found.len(), 5000);
        assert_eq!(&large[found.last().unwrap().clone()], "**Straße**");
    }
}
