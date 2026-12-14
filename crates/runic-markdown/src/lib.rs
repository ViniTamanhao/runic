#![doc = include_str!("../README.md")]
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};
use std::{borrow::Cow, ops::Range};
pub mod format;
mod syntax;
pub use format::{FormatCommand, TextChange};
pub use syntax::Syntax;

/// Recognized Markdown constructs. Heading levels start at one.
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

/// One parser-confirmed construct in a document snapshot.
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
    source: Cow<'a, str>,
    elements: Vec<Element>,
    syntax: Vec<Syntax>,
}

impl<'a> Document<'a> {
    /// Parse borrowed UTF-8 without normalization, with task lists enabled.
    pub fn parse(source: &'a str) -> Self {
        let mut elements = Vec::new();
        let mut parents = Vec::new();
        let mut parent = None;
        let mut syntax = Vec::new();
        let mut last_end = 0;
        let parser = Parser::new_ext(source, Options::ENABLE_TASKLISTS);
        for (event, range) in parser.into_offset_iter() {
            let previous_end = std::mem::replace(&mut last_end, range.end);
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
                Event::End(tag) => {
                    // The final child event ends at the label boundary, even
                    // for nested formatting or a literal ] inside inline code.
                    if tag == pulldown_cmark::TagEnd::Link && source[range.clone()].starts_with('[')
                    {
                        let from = if previous_end == range.end {
                            range.start + 1
                        } else {
                            previous_end
                        };
                        if source.as_bytes().get(from) == Some(&b']') && from < range.end {
                            syntax.push(Syntax {
                                owner: parent.unwrap(),
                                range: from..range.end,
                            });
                        }
                    }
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
            let owner = elements.len() - 1;
            syntax::markers(source, owner, &elements, &mut syntax);
            if container {
                parent = Some(elements.len() - 1);
            }
        }
        Self {
            source: Cow::Borrowed(source),
            elements,
            syntax,
        }
    }

    /// Original marker bytes, including link suffixes. Not a complete token stream.
    pub fn syntax(&self) -> &[Syntax] {
        &self.syntax
    }

    /// Exact input, including markup and line endings.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Keep immutable parse metadata beyond a view, with its exact cache key.
    pub fn into_owned(self) -> Document<'static> {
        Document {
            source: Cow::Owned(self.source.into_owned()),
            elements: self.elements,
            syntax: self.syntax,
        }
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
