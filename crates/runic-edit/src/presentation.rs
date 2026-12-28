//! Markdown presentation, parse caching, and contextual concealment for Rune.
use crate::{Mode, Theme};
use rune::{DisplayMap, LineFill, Span, TextEdit};
use runic_markdown::{Document, Element, Kind};
use std::{cell::RefCell, ops::Range};

const NONE_IDX: u32 = u32::MAX;

/// Immutable parsed Markdown snapshot plus pure document-only marker metadata.
pub(crate) struct CachedDoc {
    pub doc: Document<'static>,
    pub owner_markers: Vec<(u32, u32)>,
}

impl CachedDoc {
    fn from_source(source: &str) -> Self {
        let doc = Document::parse(source).into_owned();
        let owner_markers = index_owner_markers(doc.elements(), doc.syntax());
        Self { doc, owner_markers }
    }
}

// A loose list can wrap a task in a paragraph. Reveal it with the whole item.
fn item_owner(elements: &[Element], mut i: usize) -> usize {
    if matches!(elements[i].kind, Kind::TaskMarker { .. }) {
        while let Some(parent) = elements[i].parent {
            i = parent;
            if elements[i].kind == Kind::Item {
                break;
            }
        }
    }
    i
}

fn index_owner_markers(elements: &[Element], syntax: &[runic_markdown::Syntax]) -> Vec<(u32, u32)> {
    // Pre-index first and second syntax marker indices per owner in O(N) so
    // Link and FencedCode concealment checks are O(1) instead of O(N).
    let mut owner_markers = vec![(NONE_IDX, NONE_IDX); elements.len()];
    for (si, m) in syntax.iter().enumerate() {
        // Item syntax consists of its prefix and the optional task marker.
        let slot = &mut owner_markers[item_owner(elements, m.owner)];
        if slot.0 == NONE_IDX {
            slot.0 = si as u32;
        } else if slot.1 == NONE_IDX {
            slot.1 = si as u32;
        }
    }
    owner_markers
}

/// One immutable parsed Markdown snapshot per editor. Reuse depends on exact
/// committed UTF-8 bytes, including when the host replaces the document.
#[derive(Default)]
pub(crate) struct ParseCache(RefCell<Option<CachedDoc>>);

impl ParseCache {
    pub(crate) fn with_cached<R>(&self, source: &str, f: impl FnOnce(&CachedDoc) -> R) -> R {
        if self
            .0
            .borrow()
            .as_ref()
            .is_none_or(|c| c.doc.source() != source)
        {
            let mut entry = self.0.borrow_mut();
            // Release old vectors before allocating the next full parse.
            *entry = None;
            *entry = Some(CachedDoc::from_source(source));
        }
        // A public with_document callback can inspect presentation recursively.
        f(self.0.borrow().as_ref().unwrap())
    }

    pub(crate) fn with_doc<R>(&self, source: &str, f: impl FnOnce(&Document<'_>) -> R) -> R {
        self.with_cached(source, |c| f(&c.doc))
    }

    #[cfg(test)]
    pub(crate) fn elements_ptr(&self) -> Option<*const Element> {
        self.0.borrow().as_ref().map(|c| c.doc.elements().as_ptr())
    }
}

pub(crate) struct Presentation {
    pub layouts: Vec<rune::LineLayout>,
    pub families: Vec<(Range<usize>, rune::Family)>,
    pub spans: Vec<Span>,
    pub fills: Vec<LineFill>,
    pub replacements: Vec<(Range<usize>, &'static str)>,
    pub concealed: Vec<Range<usize>>,
}

pub(crate) fn build_cached(
    edit: &TextEdit,
    mode: Mode,
    t: Theme,
    cached: &CachedDoc,
    search_hits: &[Range<usize>],
    transient_list_dash: Option<usize>,
) -> Presentation {
    build_inner(
        edit,
        mode,
        t,
        &cached.doc,
        Some(&cached.owner_markers),
        search_hits,
        transient_list_dash,
    )
}

#[cfg(test)]
pub(crate) fn build(
    edit: &TextEdit,
    mode: Mode,
    t: Theme,
    doc: &Document<'_>,
    search_hits: &[Range<usize>],
) -> Presentation {
    build_inner(edit, mode, t, doc, None, search_hits, None)
}

fn build_inner(
    edit: &TextEdit,
    mode: Mode,
    t: Theme,
    doc: &Document<'_>,
    cached_markers: Option<&[(u32, u32)]>,
    search_hits: &[Range<usize>],
    transient_list_dash: Option<usize>,
) -> Presentation {
    let source = doc.source();
    let hybrid = mode == Mode::Hybrid;
    let mut spans = Vec::with_capacity(if hybrid {
        doc.elements().len()
    } else {
        doc.elements().len() + doc.syntax().len()
    });
    let mut layouts = Vec::new();
    let mut families = Vec::new();
    let mut fills = Vec::new();
    let mut replacements = Vec::new();
    let mut concealed = Vec::with_capacity(if hybrid { doc.syntax().len() } else { 0 });

    let (lo, hi) = edit.range();
    let elements = doc.elements();
    let syntax = doc.syntax();
    let suppressed_setext = transient_list_dash.and_then(|dash| {
        if !hybrid || !edit.focused || lo != hi || source.as_bytes().get(dash) != Some(&b'-') {
            return None;
        }
        syntax
            .iter()
            .find(|m| {
                m.range == (dash..dash + 1)
                    && elements[m.owner].kind == Kind::Heading(2)
                    && !source[elements[m.owner].range.clone()].starts_with('#')
            })
            .map(|m| m.owner)
    });
    let mut active_owners = vec![false; elements.len()];
    let mut quote_end = 0;
    for (idx, e) in elements.iter().enumerate() {
        if matches!(e.kind, Kind::Paragraph | Kind::List { .. }) || Some(idx) == suppressed_setext {
            continue;
        }
        let start = e.range.start;
        let end = start + source[e.range.clone()].trim_end_matches(['\r', '\n']).len();
        active_owners[idx] = hybrid
            && edit.focused
            && if lo == hi {
                (start..=end).contains(&lo)
            } else {
                lo < end && hi > start
            };
        let span = Span::new(start, end);
        let code = |mut span: Span| {
            if let Some(size) = t.mono_size {
                span = span.size(size);
            }
            if t.mono == rune::Family::Mono {
                span.mono()
            } else {
                span
            }
        };
        if t.mono != rune::Family::Mono
            && matches!(
                e.kind,
                Kind::IndentedCode | Kind::InlineCode | Kind::FencedCode
            )
        {
            families.push((start..end, t.mono));
        }
        spans.push(match e.kind {
            Kind::Heading(level) => span
                .size(Theme::HEADING[level as usize - 1] * (t.body.size / Theme::BODY.size))
                .weight(700.),
            Kind::Strong => span.bold(),
            // Elements are in document order. Italic inherits through
            // nested strong/link spans, including revealed delimiters.
            Kind::Emphasis if end <= quote_end => continue,
            Kind::Emphasis => span.italic(),
            Kind::Link if hybrid => span.color(t.accent).underline(t.accent),
            Kind::Link => span.color(t.accent),
            Kind::TaskMarker { .. } | Kind::ThematicBreak => span.bold().color(t.accent),
            Kind::InlineCode if hybrid => code(span).color(t.code).bg(t.wash, Theme::CODE_PAD),
            Kind::IndentedCode | Kind::InlineCode | Kind::FencedCode => {
                if hybrid {
                    fills.push(
                        LineFill::new(start, end)
                            .bg(t.wash)
                            .radius(t.radius)
                            .outset(Theme::BLOCK_OUTSET, 2. * Theme::CODE_PAD),
                    );
                }
                code(span).color(t.code)
            }
            Kind::BlockQuote => {
                quote_end = quote_end.max(end);
                if hybrid {
                    fills.push(
                        LineFill::new(start, end)
                            .left_bar(Theme::QUOTE_RAIL, t.accent)
                            .outset_x(Theme::BLOCK_OUTSET),
                    );
                }
                span.italic().color(t.secondary)
            }
            Kind::Item | Kind::List { .. } | Kind::Paragraph => continue,
        });
    }

    if !hybrid {
        spans.extend(
            syntax
                .iter()
                .map(|m| Span::new(m.range.start, m.range.end).color(t.accent)),
        );
        return Presentation {
            layouts,
            families,
            spans,
            fills,
            replacements,
            concealed,
        };
    }

    let owned_markers;
    let owner_markers: &[(u32, u32)] = match cached_markers {
        Some(m) => m,
        None => {
            owned_markers = index_owner_markers(elements, syntax);
            &owned_markers
        }
    };

    // Compute concealable ranges per marker in O(N), and if any search hit overlaps a
    // concealable marker of an owner, mark that owner active so search results stay visible.
    let conceal = |marker: &runic_markdown::Syntax| {
        concealable_range(
            source,
            elements,
            syntax,
            owner_markers[marker.owner],
            marker.owner,
            &marker.range,
        )
    };
    let task_for = |i: usize| syntax.get(owner_markers[i].1 as usize);
    if !search_hits.is_empty() {
        for marker in syntax {
            let i = item_owner(elements, marker.owner);
            if active_owners[i] {
                continue;
            }
            let mut r = conceal(marker).unwrap_or_else(|| marker.range.clone());
            if elements[marker.owner].kind == Kind::Item
                && let Some(task) = task_for(i)
            {
                r.end = task.range.end;
            }
            if search_hits
                .get(search_hits.partition_point(|hit| hit.end <= r.start))
                .is_some_and(|hit| hit.start < r.end)
            {
                active_owners[i] = true;
            }
        }
    }
    let mut line = 0;
    let mut line_start = 0;
    let mut scanned = 0;
    for marker in syntax {
        if Some(marker.owner) == suppressed_setext {
            continue;
        }
        let owner_idx = item_owner(elements, marker.owner);
        let active = active_owners[owner_idx];
        let item = elements[marker.owner].kind == Kind::Item;
        let quoted = item
            && elements[owner_idx]
                .parent
                .and_then(|list| elements[list].parent)
                .is_some_and(|parent| elements[parent].kind == Kind::BlockQuote);
        // Quote prefixes change width on reveal. Avoid a second competing
        // indent on lines that already have a container rail.
        if item && !quoted {
            let start = marker.range.start;
            for (offset, _) in source[scanned..start].match_indices('\n') {
                line += 1;
                line_start = scanned + offset + 1;
            }
            scanned = start;
            let prefix = &source[line_start..start];
            if prefix.bytes().all(|b| matches!(b, b' ' | b'\t')) {
                let ordered = marker.range.len() > 1;
                let task = task_for(owner_idx).is_some();
                let mono = matches!(t.body.family, rune::Family::Mono | rune::Family::SystemMono);
                // Rune accepts logical points, not glyph-relative offsets.
                // Estimate the prefix in em, including one separator.
                let em = if mono {
                    let marker_cells = if ordered || !task || active {
                        marker.range.len() + 1
                    } else {
                        0
                    };
                    let task_cells = if !task {
                        0
                    } else if active {
                        4
                    } else {
                        2
                    };
                    (prefix.len() + marker_cells + task_cells) as f32 * 0.6
                } else {
                    let mut width = prefix.len() as f32 * 0.3;
                    if ordered {
                        width += marker.range.len() as f32 * 0.55;
                    } else if !task || active {
                        width += 0.8;
                    }
                    if task {
                        width += if active { 1.4 } else { 1.1 };
                    }
                    width
                };
                layouts.resize(line + 1, rune::LineLayout::default());
                layouts[line].wrap_x = (em * t.body.size).min(96.);
            }
        }
        if active {
            spans.push(Span::new(marker.range.start, marker.range.end).color(t.accent));
        } else if item && marker.range.len() == 1 {
            if let Some(task) = task_for(owner_idx) {
                if source[marker.range.end..task.range.start]
                    .bytes()
                    .all(|b| matches!(b, b' ' | b'\t'))
                {
                    concealed.push(marker.range.start..task.range.start);
                }
            } else {
                replacements.push((marker.range.clone(), "•"));
                // A quoted list already inherits secondary ink. An identical
                // overlay splits the quote into extra runs in Rune's span sweep.
                if !quoted {
                    spans.push(Span::new(marker.range.start, marker.range.end).color(t.secondary));
                }
            }
        } else if let Kind::TaskMarker { checked } = elements[marker.owner].kind {
            replacements.push((marker.range.clone(), if checked { "☑" } else { "☐" }));
            spans.push(
                Span::new(marker.range.start, marker.range.end).color(if checked {
                    t.accent
                } else {
                    t.secondary
                }),
            );
        } else if let Some(r) = conceal(marker) {
            concealed.push(r);
        } else {
            spans.push(Span::new(marker.range.start, marker.range.end).color(t.syntax));
        }
    }

    // Markers arrive in owner order. Nested owners can put closing
    // delimiters before their children. Rune can skip its general sort
    // when we supply model ranges in source order.
    concealed.sort_unstable_by_key(|r| r.start);
    Presentation {
        layouts,
        families,
        spans,
        fills,
        replacements,
        concealed,
    }
}

/// Compute the byte range to conceal for an inactive syntax marker in Hybrid mode.
/// Returns `None` for constructs that should remain visible (lists, tasks, rules,
/// empty headings/links, or unclosed/empty fenced code blocks).
fn concealable_range(
    source: &str,
    elements: &[Element],
    syntax: &[runic_markdown::Syntax],
    owner_pair: (u32, u32),
    owner_idx: usize,
    marker: &Range<usize>,
) -> Option<Range<usize>> {
    let owner = &elements[owner_idx];
    let owner_raw = source[owner.range.clone()].trim_end_matches(['\r', '\n']);
    let owner_end = owner.range.start + owner_raw.len();

    match owner.kind {
        Kind::Strong | Kind::Emphasis | Kind::InlineCode => Some(marker.clone()),
        Kind::Heading(_) => {
            let text = &source[marker.clone()];
            if text.starts_with('#') {
                if marker.start == owner.range.start {
                    // Opening ATX hashes: include one separating space/tab if heading has visible text.
                    let after = marker.end;
                    let with_sep = match source.as_bytes().get(after) {
                        Some(b' ' | b'\t') => after + 1,
                        _ => after,
                    };
                    if with_sep < owner_end {
                        Some(marker.start..with_sep)
                    } else {
                        None
                    }
                } else {
                    // Closing ATX hashes: include preceding spaces/tabs.
                    let mut s = marker.start;
                    while s > owner.range.start && matches!(source.as_bytes()[s - 1], b' ' | b'\t')
                    {
                        s -= 1;
                    }
                    Some(s..marker.end)
                }
            } else {
                // Setext underline: include the preceding newline so the underline line collapses.
                let mut s = marker.start;
                while s > owner.range.start && matches!(source.as_bytes()[s - 1], b' ' | b'\t') {
                    s -= 1;
                }
                if s > owner.range.start && source.as_bytes()[s - 1] == b'\n' {
                    s -= 1;
                    if s > owner.range.start && source.as_bytes()[s - 1] == b'\r' {
                        s -= 1;
                    }
                    Some(s..marker.end)
                } else {
                    Some(marker.clone())
                }
            }
        }
        Kind::Link => {
            if owner_raw.starts_with('<') && owner_raw.ends_with('>') {
                (owner_raw.len() > 2).then(|| marker.clone())
            } else if owner_raw.starts_with('[') {
                // Only conceal when the link label is non-empty so `[](url)` never vanishes.
                let second_idx = owner_pair.1;
                if second_idx == u32::MAX {
                    return None;
                }
                let suffix = &syntax[second_idx as usize];
                (suffix.range.start > owner.range.start + 1).then(|| marker.clone())
            } else {
                None
            }
        }
        Kind::FencedCode => {
            // Only conceal fenced code markers when both opening and closing fences exist
            // and there is non-empty body content between them.
            if owner_pair.0 == u32::MAX || owner_pair.1 == u32::MAX {
                return None;
            }
            let open = &syntax[owner_pair.0 as usize];
            let close = &syntax[owner_pair.1 as usize];
            let open_nl = source[open.range.end..owner_end].find('\n')?;
            let open_line_end = open.range.end + open_nl + 1;
            let mut close_line_start = close.range.start;
            while close_line_start > open_line_end
                && matches!(source.as_bytes()[close_line_start - 1], b' ' | b'\t' | b'>')
            {
                close_line_start -= 1;
            }
            if close_line_start <= open_line_end {
                return None;
            }
            // Include the newline immediately before the closing fence line.
            let mut close_conceal_start = close_line_start;
            if close_conceal_start > open_line_end
                && source.as_bytes()[close_conceal_start - 1] == b'\n'
            {
                close_conceal_start -= 1;
                if close_conceal_start > open_line_end
                    && source.as_bytes()[close_conceal_start - 1] == b'\r'
                {
                    close_conceal_start -= 1;
                }
            }
            if close_conceal_start <= open_line_end {
                return None;
            }
            if marker.start == open.range.start {
                Some(open.range.start..open_line_end)
            } else if marker.start == close.range.start {
                Some(close_conceal_start..owner_end)
            } else {
                None
            }
        }
        Kind::BlockQuote => {
            // Conceal `>` plus at most one following space (never a newline).
            let end = if source.as_bytes().get(marker.end) == Some(&b' ') {
                marker.end + 1
            } else {
                marker.end
            };
            Some(marker.start..end)
        }
        Kind::Item
        | Kind::TaskMarker { .. }
        | Kind::ThematicBreak
        | Kind::Paragraph
        | Kind::List { .. }
        | Kind::IndentedCode => None,
    }
}

impl Presentation {
    pub fn display_map(self, source: &str) -> DisplayMap {
        if self.replacements.is_empty() {
            return DisplayMap::from_concealed(source, &self.concealed);
        }
        // Both inputs are already in source order.
        let mut ranges = Vec::with_capacity(self.concealed.len() + self.replacements.len());
        let mut hidden = self.concealed.into_iter().peekable();
        for (range, glyph) in self.replacements {
            while hidden.peek().is_some_and(|r| r.start < range.start) {
                ranges.push((hidden.next().unwrap(), 0));
            }
            ranges.push((range, glyph.len()));
        }
        ranges.extend(hidden.map(|r| (r, 0)));
        DisplayMap::from_replacements(source.len(), &ranges)
    }
}
