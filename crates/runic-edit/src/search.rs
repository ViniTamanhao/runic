//! Literal, non-overlapping matches in committed UTF-8 source coordinates.
use std::ops::Range;
use unicase::UniCase;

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
    let mut offsets = Vec::with_capacity(source.len() + 1);
    for (i, c) in source.char_indices() {
        offsets.push(i);
        if c.is_ascii() {
            folded.push(c.to_ascii_lowercase());
        } else {
            folded.push_str(&UniCase::new(&source[i..i + c.len_utf8()]).to_folded_case());
            offsets.resize(folded.len(), usize::MAX);
        }
    }
    offsets.push(source.len());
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
