//! A deliberately narrow source-range probe, independent of layout and UI.
use std::ops::Range;

/// Inner UTF-8 bytes of the first nonempty **pair** on each line.
/// Only examines the first two delimiters. No escapes, nesting or CommonMark rules.
pub fn strong_samples(source: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut offset = 0;
    source.split_inclusive('\n').filter_map(move |line| {
        let base = offset;
        offset += line.len();
        let start = line.find("**")? + 2;
        let length = line[start..].find("**")?;
        (length > 0).then_some(base + start..base + start + length)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_survive_unicode_and_line_endings() {
        let source = "é **東京**\r\n**café** and **ignored**";
        let samples: Vec<_> = strong_samples(source).map(|r| &source[r]).collect();
        assert_eq!(samples, ["東京", "café"]);
    }

    #[test]
    fn skips_empty_and_incomplete_pairs() {
        assert_eq!(strong_samples("****\n**a\nb**").count(), 0);
    }
}
