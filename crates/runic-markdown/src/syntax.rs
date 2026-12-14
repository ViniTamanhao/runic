//! Derive marker ranges only inside parser-confirmed constructs.
use super::{Element, Kind};
use std::ops::Range;

/// A marker range belonging to a recognized element.
#[derive(Debug, PartialEq, Eq)]
pub struct Syntax {
    /// Index in Document::elements().
    pub owner: usize,
    pub range: Range<usize>,
}

pub(super) fn markers(source: &str, owner: usize, elements: &[Element], out: &mut Vec<Syntax>) {
    let element = &elements[owner];
    let start = element.range.start;
    let raw = source[element.range.clone()].trim_end_matches(['\r', '\n']);
    let end = start + raw.len();
    let mut emit = |range: Range<usize>| {
        if !range.is_empty() {
            out.push(Syntax { owner, range });
        }
    };
    let prefix = |ch: char| raw.len() - raw.trim_start_matches(ch).len();
    match element.kind {
        Kind::Strong | Kind::Emphasis | Kind::InlineCode => {
            let n = match element.kind {
                Kind::Strong => 2,
                Kind::InlineCode => prefix('`'),
                _ => 1,
            };
            emit(start..start + n);
            emit(end - n..end);
        }
        Kind::Item => {
            let digits = raw.bytes().take_while(u8::is_ascii_digit).count();
            if matches!(
                raw.as_bytes().get(digits),
                Some(b'-' | b'+' | b'*' | b'.' | b')')
            ) {
                emit(start..start + digits + 1);
            }
        }
        Kind::TaskMarker { .. } | Kind::ThematicBreak => emit(start..end),
        Kind::Heading(_) => {
            let line = raw.trim_end_matches([' ', '\t']);
            if raw.starts_with('#') {
                let n = prefix('#');
                emit(start..start + n);
                let title = line.trim_end_matches('#');
                if title.ends_with([' ', '\t']) {
                    emit(start + title.len()..start + line.len());
                }
            } else {
                // Setext underline, possibly following a container prefix.
                let title = line.trim_end_matches(['=', '-']);
                emit(start + title.len()..start + line.len());
            }
        }
        Kind::FencedCode => {
            let Some(ch @ ('`' | '~')) = raw.chars().next() else {
                return;
            };
            let n = prefix(ch);
            emit(start..start + n);
            let last = raw.trim_end_matches([' ', '\t']);
            let body = last.trim_end_matches(ch);
            if body.contains(['\n', '\r'])
                && last.len() - body.len() >= n
                && body
                    .rsplit(['\n', '\r'])
                    .next()
                    .unwrap()
                    .trim_matches([' ', '\t', '>'])
                    .is_empty()
            {
                emit(start + body.len()..start + last.len());
            }
        }
        Kind::BlockQuote => {
            let depth = std::iter::successors(element.parent, |i| elements[*i].parent)
                .filter(|i| elements[*i].kind == Kind::BlockQuote)
                .count();
            let mut offset = start;
            for line in raw.split_inclusive('\n') {
                let mut content = line.trim_start_matches([' ', '\t']);
                if offset != start {
                    for _ in 0..depth {
                        content = content
                            .strip_prefix('>')
                            .unwrap_or_default()
                            .trim_start_matches([' ', '\t']);
                    }
                }
                let pos = offset + line.len() - content.len();
                if content.starts_with('>') {
                    emit(pos..pos + 1);
                }
                offset += line.len();
            }
        }
        Kind::Link if raw.starts_with('<') && raw.ends_with('>') => {
            emit(start..start + 1);
            emit(end - 1..end);
        }
        Kind::Link if raw.starts_with('[') => emit(start..start + 1),
        _ => {}
    }
}
