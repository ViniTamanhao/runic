//! CommonMark structure over borrowed, unmodified UTF-8 source.
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heading(u8),
    Paragraph,
    Strong,
    Emphasis,
    List { start: Option<u64> },
    Item,
    TaskMarker { checked: bool },
    Link,
    InlineCode,
    FencedCode,
    IndentedCode,
    BlockQuote,
    ThematicBreak,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Element {
    pub kind: Kind,
    /// Half-open source bytes including syntax. Blocks may include line endings.
    pub range: Range<usize>,
    /// Index of the nearest represented ancestor in this document.
    pub parent: Option<usize>,
}

/// A read-only snapshot. Parse the new source after an edit.
pub struct Document<'a> {
    source: &'a str,
    elements: Vec<Element>,
}

impl<'a> Document<'a> {
    pub fn parse(source: &'a str) -> Self {
        let mut elements = Vec::new();
        let mut parents = Vec::new();
        let mut parent = None;
        let parser = Parser::new_ext(source, Options::ENABLE_TASKLISTS);
        for (event, range) in parser.into_offset_iter() {
            let container = matches!(event, Event::Start(_));
            let kind = match event {
                Event::Start(tag) => {
                    // Even unrepresented tags have a matching End.
                    parents.push(parent);
                    match tag {
                        Tag::Heading { level, .. } => Kind::Heading(level as u8),
                        Tag::Paragraph => Kind::Paragraph,
                        Tag::Strong => Kind::Strong,
                        Tag::Emphasis => Kind::Emphasis,
                        Tag::List(start) => Kind::List { start },
                        Tag::Item => Kind::Item,
                        Tag::Link { .. } => Kind::Link,
                        Tag::CodeBlock(CodeBlockKind::Fenced(_)) => Kind::FencedCode,
                        Tag::CodeBlock(CodeBlockKind::Indented) => Kind::IndentedCode,
                        Tag::BlockQuote(_) => Kind::BlockQuote,
                        _ => continue,
                    }
                }
                Event::End(_) => {
                    parent = parents.pop().expect("balanced parser events");
                    continue;
                }
                Event::TaskListMarker(checked) => Kind::TaskMarker { checked },
                Event::Code(_) => Kind::InlineCode,
                Event::Rule => Kind::ThematicBreak,
                _ => continue,
            };
            elements.push(Element {
                kind,
                range,
                parent,
            });
            if container {
                parent = Some(elements.len() - 1);
            }
        }
        Self { source, elements }
    }

    pub fn source(&self) -> &'a str {
        self.source
    }

    /// Parser order, with containers before their contents.
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    /// Outer to inner at a character boundary. Invalid offsets and EOF match nothing.
    pub fn at(&self, byte: usize) -> impl Iterator<Item = &Element> {
        let valid = self.source.is_char_boundary(byte);
        self.elements
            .iter()
            .filter(move |element| valid && element.range.contains(&byte))
    }
}

#[cfg(test)]
mod fixtures;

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
