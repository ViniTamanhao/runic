//! Pure, CommonMark-aware Markdown formatting transformations.
use crate::{Document, Element, Kind};
use std::ops::Range;

/// Toggle a parsed task marker without changing indentation, spacing or selection.
pub fn toggle_checkbox(
    doc: &Document<'_>,
    marker: Range<usize>,
    selection: (usize, usize),
) -> Option<TextChange> {
    let checked = doc.at(marker.start).find_map(|e| match e.kind {
        Kind::TaskMarker { checked } if e.range == marker => Some(checked),
        _ => None,
    })?;
    Some(TextChange {
        range: marker.start + 1..marker.start + 2,
        replacement: if checked { " " } else { "x" }.into(),
        selection,
    })
}

/// Markdown operations accepted by [`apply`]. Heading levels are 1 through 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatCommand {
    ToggleBold,
    ToggleItalic,
    InsertLink,
    ToggleInlineCode,
    SetHeading(u8),
    ToggleTask,
}

/// A replacement against the original snapshot, possibly selection-only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChange {
    /// Byte range in the original source to replace.
    pub range: Range<usize>,
    /// Replacement UTF-8 string.
    pub replacement: String,
    /// Resulting `(anchor, focus)` byte offsets in the updated source.
    pub selection: (usize, usize),
}

impl TextChange {
    /// Whether applying this change alters the source bytes.
    pub fn modifies_text(&self, source: &str) -> bool {
        source.get(self.range.clone()) != Some(self.replacement.as_str())
    }
}

/// Compute a single minimal source transformation for `command` at `(anchor, focus)`.
/// Returns `None` when the command is a no-op (e.g. inside a code block, whitespace-only
/// emphasis selection, or when CommonMark would not recognize the generated syntax).
pub fn apply(
    doc: &Document<'_>,
    anchor: usize,
    focus: usize,
    command: FormatCommand,
) -> Option<TextChange> {
    let source = doc.source();
    let anchor = source.floor_char_boundary(anchor.min(source.len()));
    let focus = source.floor_char_boundary(focus.min(source.len()));
    let (lo, hi) = (anchor.min(focus), anchor.max(focus));
    let backward = focus < anchor;

    if in_code_block(doc, lo, hi) {
        return None;
    }

    match command {
        FormatCommand::ToggleBold => {
            if strictly_in_inline_code(doc, lo, hi) {
                return None;
            }
            toggle_inline_delim(doc, lo, hi, backward, Kind::Strong, "**")
        }
        FormatCommand::ToggleItalic => {
            if strictly_in_inline_code(doc, lo, hi) {
                return None;
            }
            toggle_inline_delim(doc, lo, hi, backward, Kind::Emphasis, "*")
        }
        FormatCommand::ToggleInlineCode => toggle_inline_code(doc, lo, hi, backward),
        FormatCommand::InsertLink => {
            if strictly_in_inline_code(doc, lo, hi) {
                return None;
            }
            insert_or_edit_link(doc, lo, hi)
        }
        FormatCommand::SetHeading(level) => {
            if !(1..=6).contains(&level) {
                return None;
            }
            set_heading(doc, anchor, focus, level)
        }
        FormatCommand::ToggleTask => toggle_task(source, anchor, focus),
    }
}

fn content_end(source: &str, e: &Element) -> usize {
    e.range.start + source[e.range.clone()].trim_end_matches(['\r', '\n']).len()
}

fn in_code_block(doc: &Document<'_>, lo: usize, hi: usize) -> bool {
    let source = doc.source();
    doc.elements().iter().any(|e| {
        if !matches!(e.kind, Kind::FencedCode | Kind::IndentedCode) {
            return false;
        }
        let end = content_end(source, e);
        if lo == hi {
            e.range.start <= lo && lo <= end
        } else {
            lo < end && hi > e.range.start
        }
    })
}

fn strictly_in_inline_code(doc: &Document<'_>, lo: usize, hi: usize) -> bool {
    doc.elements().iter().any(|e| {
        e.kind == Kind::InlineCode
            && if lo == hi {
                e.range.start < lo && lo < e.range.end
            } else {
                e.range.start < lo && hi < e.range.end
            }
    })
}

fn orient(lo: usize, hi: usize, backward: bool) -> (usize, usize) {
    if backward { (hi, lo) } else { (lo, hi) }
}

fn delim_len(kind: Kind) -> usize {
    match kind {
        Kind::Strong => 2,
        Kind::Emphasis => 1,
        _ => 0,
    }
}

/// Returns `(open_range, inner_range, close_range)` for a `Strong` or `Emphasis` element.
fn element_delims(source: &str, e: &Element) -> Option<(Range<usize>, Range<usize>, Range<usize>)> {
    let dlen = delim_len(e.kind);
    if dlen == 0 || e.range.len() < dlen * 2 {
        return None;
    }
    let open = e.range.start..(e.range.start + dlen);
    let close = (e.range.end - dlen)..e.range.end;
    let open_bytes = source.as_bytes().get(open.clone())?;
    let close_bytes = source.as_bytes().get(close.clone())?;
    let valid_char = |b: u8| b == b'*' || b == b'_';
    if open_bytes.iter().all(|&b| valid_char(b)) && open_bytes == close_bytes {
        Some((open.clone(), open.end..close.start, close))
    } else {
        None
    }
}

/// Count unescaped contiguous `*` bytes immediately before `pos`.
fn unescaped_stars_before(source: &str, pos: usize) -> usize {
    let bytes = source.as_bytes();
    let mut i = pos;
    while i > 0 && bytes[i - 1] == b'*' {
        i -= 1;
    }
    let mut count = pos - i;
    if count > 0 && i > 0 {
        let mut slashes = 0;
        let mut k = i;
        while k > 0 && bytes[k - 1] == b'\\' {
            slashes += 1;
            k -= 1;
        }
        if slashes % 2 == 1 {
            count -= 1;
        }
    }
    count
}

/// Count contiguous `*` bytes immediately after `pos`.
fn stars_after(source: &str, pos: usize) -> usize {
    source.as_bytes()[pos..]
        .iter()
        .take_while(|&&b| b == b'*')
        .count()
}

/// Returns true if `byte` falls inside a syntax marker belonging to any descendant
/// inline element of `outer_idx` (e.g. `**` inside `***hello***`).
fn is_descendant_syntax_byte(doc: &Document<'_>, byte: usize, outer_idx: usize) -> bool {
    let elements = doc.elements();
    doc.syntax().iter().any(|s| {
        if !s.range.contains(&byte) || s.owner == outer_idx {
            return false;
        }
        let mut cur = elements[s.owner].parent;
        while let Some(p) = cur {
            if p == outer_idx {
                return true;
            }
            cur = elements[p].parent;
        }
        false
    })
}

/// Returns true if every byte in `range` is ASCII whitespace or a syntax marker of a
/// descendant inline element of `outer_idx`.
fn is_only_ws_or_descendant_syntax(
    doc: &Document<'_>,
    range: Range<usize>,
    outer_idx: usize,
) -> bool {
    let bytes = doc.source().as_bytes();
    for b in range {
        if matches!(bytes[b], b' ' | b'\t' | b'\r' | b'\n') {
            continue;
        }
        if is_descendant_syntax_byte(doc, b, outer_idx) {
            continue;
        }
        return false;
    }
    true
}

/// Returns true if `byte` is part of any `Syntax` marker belonging to an element of `kind`.
fn is_kind_syntax_byte(doc: &Document<'_>, byte: usize, kind: Kind) -> bool {
    let elements = doc.elements();
    doc.syntax()
        .iter()
        .any(|s| elements[s.owner].kind == kind && s.range.contains(&byte))
}

/// Returns true if `seg` contains at least one non-whitespace, non-`kind`-syntax byte
/// AND every such byte is covered by an element of `kind`.
fn segment_fully_has_kind(doc: &Document<'_>, seg: &Range<usize>, kind: Kind) -> bool {
    let bytes = doc.source().as_bytes();
    let elements = doc.elements();
    let mut saw_content = false;
    for b in seg.clone() {
        if matches!(bytes[b], b' ' | b'\t' | b'\r' | b'\n') {
            continue;
        }
        if is_kind_syntax_byte(doc, b, kind) {
            continue;
        }
        saw_content = true;
        let covered = elements
            .iter()
            .any(|e| e.kind == kind && e.range.start <= b && b < e.range.end);
        if !covered {
            return false;
        }
    }
    saw_content
}

/// Byte length of leading structural block prefixes on a single line (blockquotes,
/// list markers, task checkboxes, ATX heading hashes) that inline formatting must preserve.
fn block_prefix_len(line: &str) -> usize {
    let mut pos = 0;

    // Leading blockquote prefixes (`> `), allowing up to 3 spaces before each `>`.
    loop {
        let rest = &line[pos..];
        let indent = rest.bytes().take(3).take_while(|&b| b == b' ').count();
        if rest.as_bytes().get(indent) == Some(&b'>') {
            pos += indent + 1;
            if matches!(line.as_bytes().get(pos), Some(b' ' | b'\t')) {
                pos += 1;
            }
        } else {
            break;
        }
    }

    // Optional indentation before a list marker or ATX heading.
    let rest = &line[pos..];
    let ws = rest
        .bytes()
        .take_while(|&b| matches!(b, b' ' | b'\t'))
        .count();
    let after_ws = &rest[ws..];

    if let Some(marker_end) = list_marker_end(after_ws) {
        pos += ws + marker_end;
        let after_marker = &line[pos..];
        if task_box_char(after_marker).is_some() {
            pos += 3;
            if matches!(line.as_bytes().get(pos), Some(b' ' | b'\t')) {
                pos += 1;
            }
        }
        return pos;
    }

    // ATX heading prefix (`#`..`######` followed by space/tab/EOL) with up to 3 leading spaces.
    if ws <= 3 {
        let hashes = after_ws.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes)
            && matches!(after_ws.as_bytes().get(hashes), None | Some(b' ' | b'\t'))
        {
            pos += ws + hashes;
            if matches!(line.as_bytes().get(pos), Some(b' ' | b'\t')) {
                pos += 1;
            }
            return pos;
        }
    }

    pos
}

/// Returns true if line `ls..ce` is a thematic break or Setext heading underline.
fn is_non_formattable_line(doc: &Document<'_>, ls: usize, ce: usize) -> bool {
    let source = doc.source();
    let line = &source[ls..ce];
    if line.trim().is_empty() {
        return true;
    }
    doc.elements().iter().any(|e| match e.kind {
        Kind::ThematicBreak => e.range.start <= ls && ce <= content_end(source, e),
        Kind::Heading(_) => {
            // Setext underline line: a later line inside a Heading whose syntax marker covers it.
            let h_end = content_end(source, e);
            if ls > e.range.start && ce <= h_end {
                let trimmed = line.trim();
                !trimmed.is_empty()
                    && (trimmed.bytes().all(|b| b == b'=') || trimmed.bytes().all(|b| b == b'-'))
            } else {
                false
            }
        }
        Kind::FencedCode | Kind::IndentedCode => {
            let c_end = content_end(source, e);
            ls < c_end && ce > e.range.start
        }
        _ => false,
    })
}

/// Clamp the inline content end of a line before any optional ATX closing hashes (` ##`).
fn line_inline_end(doc: &Document<'_>, ce: usize, prefix_end: usize) -> usize {
    let source = doc.source();
    let elements = doc.elements();
    for s in doc.syntax() {
        if matches!(elements[s.owner].kind, Kind::Heading(_))
            && s.range.start >= prefix_end
            && s.range.end <= ce
            && source[s.range.clone()].starts_with('#')
        {
            let mut end = s.range.start;
            while end > prefix_end && matches!(source.as_bytes()[end - 1], b' ' | b'\t') {
                end -= 1;
            }
            return end;
        }
    }
    ce
}

fn enclosing_paragraph(doc: &Document<'_>, byte: usize) -> Option<usize> {
    doc.elements()
        .iter()
        .enumerate()
        .rev()
        .find(|(_, e)| e.kind == Kind::Paragraph && e.range.start <= byte && byte < e.range.end)
        .map(|(i, _)| i)
}

/// Decompose `lo..hi` into maximal eligible inline byte segments, excluding block-level
/// prefixes (headings, lists, task checkboxes, blockquotes) and respecting block/paragraph
/// boundaries. Each returned range is trimmed of flanking whitespace and non-empty.
fn inline_segments(doc: &Document<'_>, lo: usize, hi: usize) -> Vec<Range<usize>> {
    let source = doc.source();
    let lines = target_lines(source, lo, hi);
    let mut raw: Vec<(Range<usize>, bool, usize)> = Vec::new(); // (range, can_merge_next, line_ce)

    for &(ls, ce, _fe) in &lines {
        if is_non_formattable_line(doc, ls, ce) {
            if let Some(last) = raw.last_mut() {
                last.1 = false;
            }
            continue;
        }
        let prefix_len = block_prefix_len(&source[ls..ce]);
        let prefix_end = ls + prefix_len;
        let inline_end = line_inline_end(doc, ce, prefix_end);
        let seg_lo = lo.max(prefix_end);
        let seg_hi = hi.min(inline_end);
        if seg_lo >= seg_hi {
            if let Some(last) = raw.last_mut() {
                last.1 = false;
            }
            continue;
        }

        let plain_line = prefix_len == 0 && inline_end == ce;
        let merged = if plain_line
            && let Some((prev_range, prev_mergeable, prev_ce)) = raw.last_mut()
            && *prev_mergeable
            && prev_range.end == *prev_ce
            && enclosing_paragraph(doc, prev_range.start).is_some()
            && enclosing_paragraph(doc, prev_range.start) == enclosing_paragraph(doc, seg_lo)
        {
            prev_range.end = seg_hi;
            *prev_ce = ce;
            true
        } else {
            false
        };

        if !merged {
            raw.push((seg_lo..seg_hi, plain_line, ce));
        }
    }

    let mut segments = Vec::with_capacity(raw.len());
    for (r, _, _) in raw {
        let slice = &source[r.clone()];
        let (lead, core, _trail) = trim_flanking_ws(slice);
        if !core.is_empty() {
            let start = r.start + lead.len();
            segments.push(start..(start + core.len()));
        }
    }
    segments
}

/// Apply a sorted list of non-overlapping `(range, replacement)` edits into a single
/// minimal `TextChange` and map `(anchor, focus)` through the edits.
fn build_change_from_edits(
    source: &str,
    mut edits: Vec<(Range<usize>, String)>,
    sel: (usize, usize),
) -> Option<TextChange> {
    if edits.is_empty() {
        return None;
    }
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    let span_start = edits.first()?.0.start;
    let span_end = edits.iter().map(|(r, _)| r.end).max()?;

    let mut out = String::with_capacity(span_end - span_start + 16);
    let mut cursor = span_start;
    let mut shift_table = Vec::with_capacity(edits.len());
    for (r, rep) in edits {
        if r.start < cursor {
            return None;
        }
        out.push_str(&source[cursor..r.start]);
        out.push_str(&rep);
        shift_table.push((r.start, r.len(), rep.len()));
        cursor = r.end;
    }
    out.push_str(&source[cursor..span_end]);

    let new_anchor = adjust_offset(sel.0, &shift_table);
    let new_focus = adjust_offset(sel.1, &shift_table);
    Some(TextChange {
        range: span_start..span_end,
        replacement: out,
        selection: (new_anchor, new_focus),
    })
}

/// Verify that applying `change` to the local paragraph context around `change.range`
/// actually parses as `kind` for the target byte spans. Prevents generating broken
/// Markdown that would accumulate delimiters on subsequent toggles.
fn verify_commonmark_formatting(
    source: &str,
    change: &TextChange,
    kind: Kind,
    verify_ranges_in_new: &[Range<usize>],
) -> bool {
    if verify_ranges_in_new.is_empty() {
        return true;
    }
    // Extract a minimal enclosing block window (from the blank line before to the blank line after).
    let ctx_start = find_blank_line_before(source, change.range.start);
    let ctx_end = find_blank_line_after(source, change.range.end);

    let mut snippet = String::with_capacity(
        (ctx_end - ctx_start)
            .saturating_sub(change.range.len())
            .saturating_add(change.replacement.len()),
    );
    snippet.push_str(&source[ctx_start..change.range.start]);
    snippet.push_str(&change.replacement);
    snippet.push_str(&source[change.range.end..ctx_end]);

    let reparsed = Document::parse(&snippet);
    let elements = reparsed.elements();

    for r in verify_ranges_in_new {
        let local_start = r.start.saturating_sub(ctx_start);
        let local_end = r.end.saturating_sub(ctx_start).min(snippet.len());
        if local_start >= local_end {
            continue;
        }
        let has_kind = elements
            .iter()
            .any(|e| e.kind == kind && e.range.start <= local_start && local_end <= e.range.end);
        if !has_kind {
            return false;
        }
    }
    true
}

fn find_blank_line_before(source: &str, pos: usize) -> usize {
    let mut line_start = source[..pos].rfind('\n').map_or(0, |i| i + 1);
    while line_start > 0 {
        let prev_nl = line_start - 1;
        let prev_start = source[..prev_nl].rfind('\n').map_or(0, |i| i + 1);
        if source[prev_start..prev_nl].trim().is_empty() {
            return line_start;
        }
        line_start = prev_start;
    }
    0
}

fn find_blank_line_after(source: &str, pos: usize) -> usize {
    let mut line_end = source[pos..]
        .find('\n')
        .map_or(source.len(), |i| pos + i + 1);
    while line_end < source.len() {
        let next_end = source[line_end..]
            .find('\n')
            .map_or(source.len(), |i| line_end + i + 1);
        if source[line_end..next_end].trim().is_empty() {
            return line_end;
        }
        line_end = next_end;
    }
    source.len()
}

/// Expand `split_lo..split_hi` inside `outer_idx` if it sits strictly inside a descendant
/// inline element (like `*b*` inside `**a *b* c**`) whose entire inner content is covered,
/// so splitting the outer element never slices an inner delimiter pair in half.
/// Returns `(expanded_lo, expanded_hi, inner_delta_left, inner_delta_right)`.
fn expand_to_nested_inline_bounds(
    doc: &Document<'_>,
    outer_idx: usize,
    lo: usize,
    hi: usize,
) -> (usize, usize, usize, usize) {
    let source = doc.source();
    let elements = doc.elements();
    let (mut exp_lo, mut exp_hi) = (lo, hi);
    for (idx, e) in elements.iter().enumerate() {
        if idx == outer_idx {
            continue;
        }
        // Check if `e` is a descendant of `outer_idx`.
        let mut is_desc = false;
        let mut cur = e.parent;
        while let Some(p) = cur {
            if p == outer_idx {
                is_desc = true;
                break;
            }
            cur = elements[p].parent;
        }
        if !is_desc {
            continue;
        }
        if let Some((open, inner, close)) = element_delims(source, e)
            && exp_lo >= open.start
            && exp_hi <= close.end
            && exp_lo <= inner.start
            && exp_hi >= inner.end
        {
            exp_lo = exp_lo.min(open.start);
            exp_hi = exp_hi.max(close.end);
        }
    }
    (exp_lo, exp_hi, lo - exp_lo, exp_hi - hi)
}

/// Split an enclosing element `e` of `kind` to unformat `seg_lo..seg_hi` strictly inside it.
fn split_enclosing_element(
    doc: &Document<'_>,
    outer_idx: usize,
    seg_lo: usize,
    seg_hi: usize,
    backward: bool,
) -> Option<TextChange> {
    let source = doc.source();
    let e = &doc.elements()[outer_idx];
    let (open, inner, close) = element_delims(source, e)?;
    let used_delim = &source[open.clone()];

    let clamped_lo = seg_lo.clamp(inner.start, inner.end);
    let clamped_hi = seg_hi.clamp(inner.start, inner.end);
    let (exp_lo, exp_hi, delta_l, delta_r) =
        expand_to_nested_inline_bounds(doc, outer_idx, clamped_lo, clamped_hi);

    let left_raw = &source[inner.start..exp_lo];
    let mid = &source[exp_lo..exp_hi];
    let right_raw = &source[exp_hi..inner.end];

    let mut out = String::with_capacity(e.range.len() + open.len() * 2);
    let left_trimmed = left_raw.trim_end_matches([' ', '\t', '\r', '\n']);
    if !left_trimmed.is_empty() {
        out.push_str(used_delim);
        out.push_str(left_trimmed);
        out.push_str(used_delim);
    }
    out.push_str(&left_raw[left_trimmed.len()..]);

    let mid_start = e.range.start + out.len() + delta_l;
    out.push_str(mid);
    let mid_end = e.range.start + out.len() - delta_r;

    let right_trimmed = right_raw.trim_start_matches([' ', '\t', '\r', '\n']);
    let right_ws_len = right_raw.len() - right_trimmed.len();
    out.push_str(&right_raw[..right_ws_len]);
    if !right_trimmed.is_empty() {
        out.push_str(used_delim);
        out.push_str(right_trimmed);
        out.push_str(used_delim);
    }

    Some(TextChange {
        range: open.start..close.end,
        replacement: out,
        selection: orient(mid_start, mid_end, backward),
    })
}

fn toggle_inline_delim(
    doc: &Document<'_>,
    lo: usize,
    hi: usize,
    backward: bool,
    kind: Kind,
    delim: &str,
) -> Option<TextChange> {
    let source = doc.source();
    let dlen = delim.len();

    // Collapsed caret: toggle empty delimiter pair, unwrap enclosing element, or insert pair.
    if lo == hi {
        let left_stars = unescaped_stars_before(source, lo);
        let right_stars = stars_after(source, lo);
        let empty_pair = if dlen == 2 {
            left_stars >= 2 && right_stars >= 2
        } else {
            left_stars >= 1 && right_stars >= 1 && left_stars % 2 == 1 && right_stars % 2 == 1
        };
        if empty_pair {
            return Some(TextChange {
                range: (lo - dlen)..(lo + dlen),
                replacement: String::new(),
                selection: (lo - dlen, lo - dlen),
            });
        }

        if let Some((_, e)) = doc
            .elements()
            .iter()
            .enumerate()
            .rev()
            .find(|(_, e)| e.kind == kind && e.range.start <= lo && lo <= e.range.end)
            && let Some((open, inner, close)) = element_delims(source, e)
        {
            let inner_text = source[inner.clone()].to_owned();
            let pos = lo.clamp(inner.start, inner.end) - open.len();
            return Some(TextChange {
                range: open.start..close.end,
                replacement: inner_text,
                selection: (pos, pos),
            });
        }

        return Some(TextChange {
            range: lo..lo,
            replacement: format!("{delim}{delim}"),
            selection: (lo + dlen, lo + dlen),
        });
    }

    // Non-empty selection: decompose into eligible inline segments (preserving block prefixes
    // and respecting block/paragraph boundaries).
    let segments = inline_segments(doc, lo, hi);
    if segments.is_empty() {
        return None;
    }

    // Single segment inside a single enclosing element of `kind`.
    if segments.len() == 1 {
        let seg = &segments[0];
        if let Some((outer_idx, e)) =
            doc.elements().iter().enumerate().rev().find(|(_, e)| {
                e.kind == kind && e.range.start <= seg.start && seg.end <= e.range.end
            })
            && let Some((open, inner, close)) = element_delims(source, e)
        {
            let left_empty = seg.start <= inner.start
                || is_only_ws_or_descendant_syntax(doc, inner.start..seg.start, outer_idx);
            let right_empty = seg.end >= inner.end
                || is_only_ws_or_descendant_syntax(doc, seg.end..inner.end, outer_idx);

            if left_empty && right_empty {
                // Full unwrap: remove only this element's own delimiters, preserving any nested ones.
                let inner_text = source[inner.clone()].to_owned();
                let new_lo = seg.start.clamp(inner.start, inner.end) - open.len();
                let new_hi = seg.end.clamp(inner.start, inner.end) - open.len();
                return Some(TextChange {
                    range: open.start..close.end,
                    replacement: inner_text,
                    selection: orient(new_lo, new_hi, backward),
                });
            }

            // Partial selection strictly inside `e`: split `e` cleanly.
            return split_enclosing_element(doc, outer_idx, seg.start, seg.end, backward);
        }
    }

    // Check if ALL eligible segments are already formatted with `kind`.
    let all_formatted = segments
        .iter()
        .all(|seg| segment_fully_has_kind(doc, seg, kind));

    if all_formatted {
        // Remove `kind` from all overlapping elements of `kind`.
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        let mut handled_end = 0usize;

        for (idx, e) in doc.elements().iter().enumerate() {
            if e.kind != kind || e.range.start < handled_end {
                continue;
            }
            let Some((open, inner, close)) = element_delims(source, e) else {
                continue;
            };
            let overlapping: Vec<&Range<usize>> = segments
                .iter()
                .filter(|seg| seg.start < e.range.end && seg.end > e.range.start)
                .collect();
            if overlapping.is_empty() {
                continue;
            }
            handled_end = e.range.end;
            let cov_lo = overlapping.first().unwrap().start;
            let cov_hi = overlapping.last().unwrap().end;
            let left_empty = cov_lo <= inner.start
                || is_only_ws_or_descendant_syntax(doc, inner.start..cov_lo, idx);
            let right_empty =
                cov_hi >= inner.end || is_only_ws_or_descendant_syntax(doc, cov_hi..inner.end, idx);
            if left_empty && right_empty {
                edits.push((open, String::new()));
                edits.push((close, String::new()));
            } else if let Some(split) = split_enclosing_element(doc, idx, cov_lo, cov_hi, backward)
            {
                edits.push((split.range, split.replacement));
            }
        }

        let sel_lo = segments.first()?.start;
        let sel_hi = segments.last()?.end;
        return build_change_from_edits(source, edits, orient(sel_lo, sel_hi, backward));
    }

    // Otherwise: apply `kind` to eligible unformatted segments without duplicating existing formatting.
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut newly_formatted_orig: Vec<Range<usize>> = Vec::new();
    let single_seg = segments.len() == 1;

    for seg in &segments {
        if segment_fully_has_kind(doc, seg, kind) {
            continue;
        }
        // Collect top-level elements of `kind` overlapping `seg`.
        let mut overlapping = Vec::new();
        let mut last_end = 0usize;
        for e in doc.elements() {
            if e.kind != kind || e.range.start < last_end {
                continue;
            }
            if e.range.start < seg.end
                && e.range.end > seg.start
                && let Some(delims) = element_delims(source, e)
            {
                last_end = e.range.end;
                overlapping.push((e.range.clone(), delims));
            }
        }

        let mut merged_lo = seg.start;
        let mut merged_hi = seg.end;
        let mut need_open = true;
        let mut need_close = true;

        for (erange, (open, _inner, close)) in overlapping {
            if erange.start < seg.start && erange.end > seg.start && erange.end <= seg.end {
                // Element starts before `seg` and ends inside `seg`: keep its opening delim,
                // strip its closing delim so it merges with `seg`.
                merged_lo = merged_lo.min(erange.start);
                need_open = false;
                edits.push((close, String::new()));
            } else if erange.start >= seg.start && erange.start < seg.end && erange.end > seg.end {
                // Element starts inside `seg` and ends after `seg`: strip its opening delim,
                // keep its closing delim so it merges with `seg`.
                merged_hi = merged_hi.max(erange.end);
                need_close = false;
                edits.push((open, String::new()));
            } else if erange.start >= seg.start && erange.end <= seg.end {
                // Element is strictly inside `seg`: strip both delimiters so we don't duplicate.
                edits.push((open, String::new()));
                edits.push((close, String::new()));
            }
        }

        if need_open {
            edits.push((seg.start..seg.start, delim.to_owned()));
        }
        if need_close {
            edits.push((seg.end..seg.end, delim.to_owned()));
        }
        newly_formatted_orig.push(merged_lo..merged_hi);
    }

    if edits.is_empty() {
        return None;
    }

    // Build the minimal TextChange and compute logical selection + verification ranges.
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    let span_start = edits.first()?.0.start;
    let span_end = edits.iter().map(|(r, _)| r.end).max()?;

    let mut out = String::with_capacity(span_end - span_start + segments.len() * dlen * 2);
    let mut cursor = span_start;
    let mut shift_table = Vec::with_capacity(edits.len());
    for (r, rep) in &edits {
        if r.start < cursor {
            return None;
        }
        out.push_str(&source[cursor..r.start]);
        out.push_str(rep);
        shift_table.push((r.start, r.len(), rep.len()));
        cursor = r.end;
    }
    out.push_str(&source[cursor..span_end]);

    // Selection mapping:
    // - Single segment: keep inner content selected (after opening delim, before closing delim).
    // - Multiple segments: keep the full span from first segment start to last segment end selected.
    let (new_lo, new_hi) = if single_seg {
        let seg = &segments[0];
        let start = adjust_offset_after_insert(seg.start, &shift_table);
        let end = adjust_offset_before_insert(seg.end, &shift_table);
        (start, end)
    } else {
        let first = segments.first()?.start;
        let last = segments.last()?.end;
        let start = adjust_offset_before_insert(first, &shift_table);
        let end = adjust_offset_after_insert(last, &shift_table);
        (start, end)
    };

    let change = TextChange {
        range: span_start..span_end,
        replacement: out,
        selection: orient(new_lo, new_hi, backward),
    };

    // Map newly formatted ranges to new coordinates and verify CommonMark recognizes them.
    let verify_ranges: Vec<Range<usize>> = newly_formatted_orig
        .iter()
        .map(|r| {
            let s = adjust_offset_after_insert(r.start, &shift_table);
            let e = adjust_offset_before_insert(r.end, &shift_table);
            s..e
        })
        .collect();

    if !verify_commonmark_formatting(source, &change, kind, &verify_ranges) {
        return None;
    }

    Some(change)
}

/// Offset adjustment where zero-length insertions at `pos` shift `pos` forward (after insertion).
fn adjust_offset_after_insert(pos: usize, edits: &[(usize, usize, usize)]) -> usize {
    let mut delta: isize = 0;
    for &(edit_start, old_len, new_len) in edits {
        let edit_end = edit_start + old_len;
        if pos >= edit_end {
            delta += new_len as isize - old_len as isize;
        } else if pos > edit_start {
            return (edit_start as isize + delta + new_len as isize).max(0) as usize;
        }
    }
    (pos as isize + delta).max(0) as usize
}

/// Offset adjustment where zero-length insertions at `pos` stay AFTER `pos` (before insertion).
fn adjust_offset_before_insert(pos: usize, edits: &[(usize, usize, usize)]) -> usize {
    let mut delta: isize = 0;
    for &(edit_start, old_len, new_len) in edits {
        let edit_end = edit_start + old_len;
        if pos > edit_end || (old_len > 0 && pos == edit_end) {
            delta += new_len as isize - old_len as isize;
        } else if pos > edit_start {
            return (edit_start as isize + delta + new_len as isize).max(0) as usize;
        }
    }
    (pos as isize + delta).max(0) as usize
}

fn trim_flanking_ws(s: &str) -> (&str, &str, &str) {
    let trimmed_start = s.trim_start_matches([' ', '\t', '\r', '\n']);
    let lead = &s[..s.len() - trimmed_start.len()];
    let core = trimmed_start.trim_end_matches([' ', '\t', '\r', '\n']);
    let trail = &trimmed_start[core.len()..];
    (lead, core, trail)
}

fn unwrap_inline_code_str(raw: &str) -> Option<(&str, usize, usize)> {
    let n = raw.bytes().take_while(|&b| b == b'`').count();
    if n == 0 || raw.len() < n * 2 || !raw[raw.len() - n..].bytes().all(|b| b == b'`') {
        return None;
    }
    let mut inner = &raw[n..raw.len() - n];
    let mut pad = 0usize;
    // CommonMark §6.1: strip one leading and one trailing space if both exist and content isn't all spaces.
    if inner.len() >= 2
        && inner.starts_with(' ')
        && inner.ends_with(' ')
        && !inner.bytes().all(|b| b == b' ')
    {
        inner = &inner[1..inner.len() - 1];
        pad = 1;
    }
    Some((inner, n, pad))
}

fn wrap_inline_code_str(selected: &str) -> (String, usize) {
    let max_run = max_backtick_run(selected);
    let ticks = "`".repeat(max_run + 1);
    let needs_pad = selected.starts_with('`')
        || selected.ends_with('`')
        || (selected.starts_with(' ')
            && selected.ends_with(' ')
            && !selected.bytes().all(|b| b == b' '));
    let pad = if needs_pad { " " } else { "" };
    let prefix_len = ticks.len() + pad.len();
    (format!("{ticks}{pad}{selected}{pad}{ticks}"), prefix_len)
}

fn toggle_inline_code(
    doc: &Document<'_>,
    lo: usize,
    hi: usize,
    backward: bool,
) -> Option<TextChange> {
    let source = doc.source();

    if lo == hi {
        if source[..lo].ends_with('`') && source[lo..].starts_with('`') {
            return Some(TextChange {
                range: (lo - 1)..(lo + 1),
                replacement: String::new(),
                selection: (lo - 1, lo - 1),
            });
        }
        if let Some(e) = doc
            .elements()
            .iter()
            .rev()
            .find(|e| e.kind == Kind::InlineCode && e.range.start <= lo && lo <= e.range.end)
            && let Some((inner_str, n, pad)) = unwrap_inline_code_str(&source[e.range.clone()])
        {
            let inner_start = e.range.start + n + pad;
            let inner_end = e.range.end - n - pad;
            let pos = lo.clamp(inner_start, inner_end) - (n + pad);
            return Some(TextChange {
                range: e.range.clone(),
                replacement: inner_str.to_owned(),
                selection: (pos, pos),
            });
        }
        return Some(TextChange {
            range: lo..lo,
            replacement: "``".to_owned(),
            selection: (lo + 1, lo + 1),
        });
    }

    // Single enclosing InlineCode element covering selection.
    if let Some(e) = doc
        .elements()
        .iter()
        .rev()
        .find(|e| e.kind == Kind::InlineCode && e.range.start <= lo && hi <= e.range.end)
        && let Some((inner_str, _n, _pad)) = unwrap_inline_code_str(&source[e.range.clone()])
    {
        let replacement = inner_str.to_owned();
        return Some(TextChange {
            range: e.range.clone(),
            replacement: replacement.clone(),
            selection: orient(e.range.start, e.range.start + replacement.len(), backward),
        });
    }

    let mut segments = inline_segments(doc, lo, hi);
    // Allow single-line whitespace-only inline code (valid CommonMark: `` `   ` ``).
    if segments.is_empty()
        && !source[lo..hi].contains('\n')
        && !source[lo..hi].contains('\r')
        && !source[lo..hi].is_empty()
    {
        let line_start = source[..lo].rfind('\n').map_or(0, |i| i + 1);
        let line_end = source[hi..].find('\n').map_or(source.len(), |i| hi + i);
        let prefix_end = line_start + block_prefix_len(&source[line_start..line_end]);
        if lo >= prefix_end {
            segments.push(lo..hi);
        }
    }
    if segments.is_empty() {
        return None;
    }

    let all_code = segments
        .iter()
        .all(|seg| segment_fully_has_kind(doc, seg, Kind::InlineCode));

    if all_code {
        let mut edits = Vec::new();
        for e in doc.elements() {
            if e.kind != Kind::InlineCode {
                continue;
            }
            if segments
                .iter()
                .any(|seg| seg.start < e.range.end && seg.end > e.range.start)
                && let Some((inner_str, _, _)) = unwrap_inline_code_str(&source[e.range.clone()])
            {
                edits.push((e.range.clone(), inner_str.to_owned()));
            }
        }
        let sel_lo = segments.first()?.start;
        let sel_hi = segments.last()?.end;
        return build_change_from_edits(source, edits, orient(sel_lo, sel_hi, backward));
    }

    // Wrap each non-code segment.
    if segments.len() == 1 {
        let seg = &segments[0];
        let selected = &source[seg.clone()];
        let (replacement, prefix_len) = wrap_inline_code_str(selected);
        let inner_lo = seg.start + prefix_len;
        let inner_hi = inner_lo + selected.len();
        let change = TextChange {
            range: seg.clone(),
            replacement,
            selection: orient(inner_lo, inner_hi, backward),
        };
        if !verify_commonmark_formatting(
            source,
            &change,
            Kind::InlineCode,
            std::slice::from_ref(&(inner_lo..inner_hi)),
        ) {
            return None;
        }
        return Some(change);
    }

    let mut edits = Vec::new();
    let mut orig_wrapped = Vec::new();
    for seg in &segments {
        if segment_fully_has_kind(doc, seg, Kind::InlineCode) {
            continue;
        }
        let (rep, _) = wrap_inline_code_str(&source[seg.clone()]);
        edits.push((seg.clone(), rep));
        orig_wrapped.push(seg.clone());
    }
    let sel_lo = segments.first()?.start;
    let sel_hi = segments.last()?.end;
    let change = build_change_from_edits(source, edits, orient(sel_lo, sel_hi, backward))?;
    // Verify the whole change still parses cleanly.
    if orig_wrapped.is_empty() {
        return None;
    }
    Some(change)
}

fn max_backtick_run(s: &str) -> usize {
    let (mut best, mut cur) = (0, 0);
    for b in s.bytes() {
        if b == b'`' {
            cur += 1;
            best = best.max(cur);
        } else {
            cur = 0;
        }
    }
    best
}

fn insert_or_edit_link(doc: &Document<'_>, lo: usize, hi: usize) -> Option<TextChange> {
    let source = doc.source();

    // If caret/selection is inside an existing link, select its destination URL for editing.
    if let Some((owner_idx, link_el)) = doc
        .elements()
        .iter()
        .enumerate()
        .rev()
        .find(|(_, e)| e.kind == Kind::Link && e.range.start <= lo && hi <= e.range.end)
    {
        if let Some(suffix) = doc
            .syntax()
            .iter()
            .find(|s| s.owner == owner_idx && source[s.range.clone()].starts_with("]("))
            && source[suffix.range.clone()].ends_with(')')
        {
            let url_start = suffix.range.start + 2;
            let url_end = suffix.range.end - 1;
            return Some(TextChange {
                range: url_start..url_start,
                replacement: String::new(),
                selection: (url_start, url_end),
            });
        }
        // Autolink `<url>`: select the inner URL.
        let raw = &source[link_el.range.clone()];
        if raw.starts_with('<') && raw.ends_with('>') && raw.len() >= 2 {
            let url_start = link_el.range.start + 1;
            let url_end = link_el.range.end - 1;
            return Some(TextChange {
                range: url_start..url_start,
                replacement: String::new(),
                selection: (url_start, url_end),
            });
        }
    }

    if lo == hi {
        return Some(TextChange {
            range: lo..lo,
            replacement: "[]()".to_owned(),
            selection: (lo + 1, lo + 1),
        });
    }

    let segments = inline_segments(doc, lo, hi);
    if segments.len() != 1 {
        // Links cannot span multiple blocks/paragraphs or empty whitespace.
        return None;
    }
    let seg = &segments[0];
    let selected = &source[seg.clone()];
    if selected.starts_with("http://")
        || selected.starts_with("https://")
        || selected.starts_with("mailto:")
    {
        return Some(TextChange {
            range: seg.clone(),
            replacement: format!("[]({selected})"),
            selection: (seg.start + 1, seg.start + 1),
        });
    }
    let url_pos = seg.start + selected.len() + 3;
    Some(TextChange {
        range: seg.clone(),
        replacement: format!("[{selected}]()"),
        selection: (url_pos, url_pos),
    })
}

/// Line boundaries `(start, content_end, full_end_including_newline)` touched by `lo..hi`.
fn target_lines(source: &str, lo: usize, hi: usize) -> Vec<(usize, usize, usize)> {
    let block_start = source[..lo].rfind('\n').map_or(0, |i| i + 1);
    let effective_hi = if hi > lo && source.as_bytes().get(hi - 1) == Some(&b'\n') {
        hi - 1
    } else {
        hi
    };
    let mut lines = Vec::new();
    let mut pos = block_start;
    loop {
        let nl = source[pos..].find('\n').map(|i| pos + i);
        let full_end = nl.map_or(source.len(), |i| i + 1);
        let raw_end = nl.unwrap_or(source.len());
        let content_end = if raw_end > pos && source.as_bytes()[raw_end - 1] == b'\r' {
            raw_end - 1
        } else {
            raw_end
        };
        lines.push((pos, content_end, full_end));
        if full_end >= source.len() || raw_end >= effective_hi {
            break;
        }
        pos = full_end;
    }
    lines
}

fn adjust_offset(pos: usize, edits: &[(usize, usize, usize)]) -> usize {
    let mut delta: isize = 0;
    for &(edit_start, old_len, new_len) in edits {
        let edit_end = edit_start + old_len;
        if pos >= edit_end {
            delta += new_len as isize - old_len as isize;
        } else if pos > edit_start {
            return (edit_start as isize + delta + new_len as isize).max(0) as usize;
        }
    }
    (pos as isize + delta).max(0) as usize
}

/// Byte length of leading blockquote prefixes (`> `) on a line.
fn blockquote_prefix_len(line: &str) -> usize {
    let mut pos = 0;
    loop {
        let rest = &line[pos..];
        let indent = rest.bytes().take(3).take_while(|&b| b == b' ').count();
        if rest.as_bytes().get(indent) == Some(&b'>') {
            pos += indent + 1;
            if matches!(line.as_bytes().get(pos), Some(b' ' | b'\t')) {
                pos += 1;
            }
        } else {
            break;
        }
    }
    pos
}

fn set_heading(doc: &Document<'_>, anchor: usize, focus: usize, level: u8) -> Option<TextChange> {
    let source = doc.source();
    let (lo, hi) = (anchor.min(focus), anchor.max(focus));
    let lines = target_lines(source, lo, hi);
    let block_start = lines.first()?.0;
    let block_end = lines.last()?.1;

    let hashes = "#".repeat(level as usize);
    let mut out = String::with_capacity(block_end - block_start + lines.len() * 8);
    let mut edits: Vec<(usize, usize, usize)> = Vec::new();
    let multi = lines.len() > 1;

    for (idx, &(ls, ce, fe)) in lines.iter().enumerate() {
        let line = &source[ls..ce];
        let bq = blockquote_prefix_len(line);
        let after_bq = &line[bq..];
        let indent = after_bq.bytes().take(3).take_while(|&b| b == b' ').count();
        let rest = &after_bq[indent..];
        let existing = rest.bytes().take_while(|&b| b == b'#').count();
        let is_atx = (1..=6).contains(&existing)
            && matches!(rest.as_bytes().get(existing), None | Some(b' ' | b'\t'));

        if is_atx {
            let after_hashes = &rest[existing..];
            let sep_len = if matches!(after_hashes.as_bytes().first(), Some(b' ' | b'\t')) {
                1
            } else {
                0
            };
            let prefix_start = ls + bq + indent;
            let prefix_len = existing + sep_len;
            out.push_str(&line[..bq + indent]);
            if existing == level as usize {
                // Toggle heading off.
                edits.push((prefix_start, prefix_len, 0));
                out.push_str(&rest[prefix_len..]);
            } else {
                let new_prefix = format!("{hashes} ");
                edits.push((prefix_start, prefix_len, new_prefix.len()));
                out.push_str(&new_prefix);
                out.push_str(&rest[prefix_len..]);
            }
        } else if !multi || !rest.trim().is_empty() {
            let new_prefix = format!("{hashes} ");
            edits.push((ls + bq + indent, 0, new_prefix.len()));
            out.push_str(&line[..bq + indent]);
            out.push_str(&new_prefix);
            out.push_str(rest);
        } else {
            out.push_str(line);
        }

        if idx + 1 < lines.len() {
            out.push_str(&source[ce..fe]);
        }
    }

    if edits.is_empty() {
        return None;
    }

    let new_anchor = adjust_offset(anchor, &edits);
    let new_focus = adjust_offset(focus, &edits);
    Some(TextChange {
        range: block_start..block_end,
        replacement: out,
        selection: (new_anchor, new_focus),
    })
}

fn toggle_task(source: &str, anchor: usize, focus: usize) -> Option<TextChange> {
    let (lo, hi) = (anchor.min(focus), anchor.max(focus));
    let lines = target_lines(source, lo, hi);
    let block_start = lines.first()?.0;
    let block_end = lines.last()?.1;

    let mut out = String::with_capacity(block_end - block_start + lines.len() * 8);
    let mut edits: Vec<(usize, usize, usize)> = Vec::new();
    let multi = lines.len() > 1;

    for (idx, &(ls, ce, fe)) in lines.iter().enumerate() {
        let line = &source[ls..ce];
        let bq = blockquote_prefix_len(line);
        let after_bq = &line[bq..];
        let indent = after_bq
            .bytes()
            .take_while(|&b| matches!(b, b' ' | b'\t'))
            .count();
        let rest = &after_bq[indent..];

        if let Some(marker_end) = list_marker_end(rest) {
            let after_marker = &rest[marker_end..];
            if let Some(check_char) = task_box_char(after_marker) {
                let toggled = if check_char == b' ' { 'x' } else { ' ' };
                let box_pos = ls + bq + indent + marker_end + 1;
                edits.push((box_pos, 1, 1));
                out.push_str(&line[..bq + indent + marker_end]);
                out.push('[');
                out.push(toggled);
                out.push_str(&after_marker[2..]);
            } else {
                let ins_pos = ls + bq + indent + marker_end;
                edits.push((ins_pos, 0, 4));
                out.push_str(&line[..bq + indent + marker_end]);
                out.push_str("[ ] ");
                out.push_str(after_marker);
            }
        } else if !multi || !rest.trim().is_empty() {
            let ins_pos = ls + bq + indent;
            edits.push((ins_pos, 0, 6));
            out.push_str(&line[..bq + indent]);
            out.push_str("- [ ] ");
            out.push_str(rest);
        } else {
            out.push_str(line);
        }

        if idx + 1 < lines.len() {
            out.push_str(&source[ce..fe]);
        }
    }

    if edits.is_empty() {
        return None;
    }

    let new_anchor = adjust_offset(anchor, &edits);
    let new_focus = adjust_offset(focus, &edits);
    Some(TextChange {
        range: block_start..block_end,
        replacement: out,
        selection: (new_anchor, new_focus),
    })
}

/// Returns byte length of a list marker + required following space (e.g. `"- "` -> `Some(2)`, `"12. "` -> `Some(4)`).
fn list_marker_end(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    if matches!(bytes.first(), Some(b'-' | b'*' | b'+'))
        && matches!(bytes.get(1), Some(b' ' | b'\t'))
    {
        return Some(2);
    }
    let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0
        && digits <= 9
        && matches!(bytes.get(digits), Some(b'.' | b')'))
        && matches!(bytes.get(digits + 1), Some(b' ' | b'\t'))
    {
        return Some(digits + 2);
    }
    None
}

/// If `s` starts with `[ ]`, `[x]`, or `[X]` (followed by space/tab/EOL), return the inner byte.
fn task_box_char(s: &str) -> Option<u8> {
    let b = s.as_bytes();
    if b.len() >= 3
        && b[0] == b'['
        && matches!(b[1], b' ' | b'x' | b'X')
        && b[2] == b']'
        && matches!(b.get(3), None | Some(b' ' | b'\t'))
    {
        Some(b[1])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        source: &str,
        anchor: usize,
        focus: usize,
        cmd: FormatCommand,
    ) -> (String, (usize, usize)) {
        let doc = Document::parse(source);
        let Some(change) = apply(&doc, anchor, focus, cmd) else {
            return (source.to_owned(), (anchor, focus));
        };
        let mut out = source.to_owned();
        out.replace_range(change.range, &change.replacement);
        (out, change.selection)
    }

    fn has_kind(source: &str, kind: Kind) -> bool {
        Document::parse(source)
            .elements()
            .iter()
            .any(|e| e.kind == kind)
    }

    #[test]
    fn bold_and_italic_wrap_unwrap_and_nest() {
        // Wrap selection
        let (s, sel) = run("hello world", 0, 5, FormatCommand::ToggleBold);
        assert_eq!(s, "**hello** world");
        assert_eq!(sel, (2, 7));

        // Unwrap selection
        let (s2, sel2) = run(&s, sel.0, sel.1, FormatCommand::ToggleBold);
        assert_eq!(s2, "hello world");
        assert_eq!(sel2, (0, 5));

        // Nest italic inside bold
        let (s3, sel3) = run(&s, sel.0, sel.1, FormatCommand::ToggleItalic);
        assert_eq!(s3, "***hello*** world");
        assert_eq!(sel3, (3, 8));
        assert!(has_kind(&s3, Kind::Strong));
        assert!(has_kind(&s3, Kind::Emphasis));

        // Unwrap bold from bold+italic
        let (s4, sel4) = run(&s3, sel3.0, sel3.1, FormatCommand::ToggleBold);
        assert_eq!(s4, "*hello* world");
        assert_eq!(&s4[sel4.0..sel4.1], "hello");

        // Unwrap italic from bold+italic
        let (s4b, sel4b) = run(&s3, sel3.0, sel3.1, FormatCommand::ToggleItalic);
        assert_eq!(s4b, "**hello** world");
        assert_eq!(&s4b[sel4b.0..sel4b.1], "hello");

        // Collapsed caret insert and toggle off
        let (s5, sel5) = run("a b", 2, 2, FormatCommand::ToggleBold);
        assert_eq!(s5, "a ****b");
        assert_eq!(sel5, (4, 4));
        let (s6, sel6) = run(&s5, sel5.0, sel5.1, FormatCommand::ToggleBold);
        assert_eq!(s6, "a b");
        assert_eq!(sel6, (2, 2));

        // Flanking whitespace preserved outside delimiters
        let (s7, sel7) = run("a hello b", 1, 8, FormatCommand::ToggleBold);
        assert_eq!(s7, "a **hello** b");
        assert_eq!(&s7[sel7.0..sel7.1], "hello");
    }

    #[test]
    fn repeated_toggles_never_accumulate_delimiters() {
        for cmd in [
            FormatCommand::ToggleItalic,
            FormatCommand::ToggleBold,
            FormatCommand::ToggleInlineCode,
        ] {
            let mut s = "hello".to_owned();
            let mut sel = (0, 5);
            for step in 0..12 {
                (s, sel) = run(&s, sel.0, sel.1, cmd);
                let (lo, hi) = (sel.0.min(sel.1), sel.0.max(sel.1));
                assert_eq!(&s[lo..hi], "hello", "step {step} ({cmd:?}): {s:?}");
                if step % 2 == 1 {
                    assert_eq!(s, "hello", "step {step} ({cmd:?}) did not restore");
                }
            }
        }

        // Backward selection preserved across 12 toggles
        let mut s = "hello".to_owned();
        let mut sel = (5, 0);
        for step in 0..12 {
            (s, sel) = run(&s, sel.0, sel.1, FormatCommand::ToggleItalic);
            assert!(
                sel.1 < sel.0,
                "backward direction lost at step {step}: {sel:?}"
            );
            assert_eq!(&s[sel.1..sel.0], "hello");
            if step % 2 == 1 {
                assert_eq!(s, "hello");
            }
        }
    }

    #[test]
    fn nested_bold_and_italic_toggles_cleanly() {
        // Bold -> +Italic -> -Italic -> Bold (no ****hello****)
        let (s1, sel1) = run("**hello**", 2, 7, FormatCommand::ToggleItalic);
        assert_eq!(s1, "***hello***");
        let (s2, sel2) = run(&s1, sel1.0, sel1.1, FormatCommand::ToggleItalic);
        assert_eq!(s2, "**hello**");
        assert_eq!(&s2[sel2.0..sel2.1], "hello");

        // Alternate delimiters: **_hello_**
        let (s, sel) = run("**_hello_**", 3, 8, FormatCommand::ToggleBold);
        assert_eq!(s, "_hello_");
        assert_eq!(&s[sel.0..sel.1], "hello");

        let (s, sel) = run("**_hello_**", 3, 8, FormatCommand::ToggleItalic);
        assert_eq!(s, "**hello**");
        assert_eq!(&s[sel.0..sel.1], "hello");

        // Partial unbold around inner italic: **a *b* c** -> **a** *b* **c**
        let (s, sel) = run("**a *b* c**", 5, 6, FormatCommand::ToggleBold);
        assert_eq!(s, "**a** *b* **c**");
        assert_eq!(&s[sel.0..sel.1], "b");
        assert!(has_kind(&s, Kind::Emphasis));

        // Collapsed caret nested empty pair toggle: | -> **** -> ****** -> **** -> |
        let (s, sel) = run("", 0, 0, FormatCommand::ToggleBold);
        assert_eq!((s.as_str(), sel), ("****", (2, 2)));
        let (s, sel) = run(&s, sel.0, sel.1, FormatCommand::ToggleItalic);
        assert_eq!((s.as_str(), sel), ("******", (3, 3)));
        let (s, sel) = run(&s, sel.0, sel.1, FormatCommand::ToggleItalic);
        assert_eq!((s.as_str(), sel), ("****", (2, 2)));
        let (s, sel) = run(&s, sel.0, sel.1, FormatCommand::ToggleBold);
        assert_eq!((s.as_str(), sel), ("", (0, 0)));
    }

    #[test]
    fn tasks_lists_blockquotes_and_headings_preserve_prefixes() {
        // Task item with whole line selected
        let task = "- [ ] Buy groceries";
        let (t1, tsel1) = run(task, 0, task.len(), FormatCommand::ToggleItalic);
        assert_eq!(t1, "- [ ] *Buy groceries*");
        assert!(has_kind(&t1, Kind::TaskMarker { checked: false }));
        assert!(has_kind(&t1, Kind::Emphasis));
        let (t2, _) = run(&t1, tsel1.0, tsel1.1, FormatCommand::ToggleItalic);
        assert_eq!(t2, task);

        // Checked task item with description selected
        let checked = "- [x] Buy groceries";
        let (c1, csel1) = run(checked, 6, checked.len(), FormatCommand::ToggleBold);
        assert_eq!(c1, "- [x] **Buy groceries**");
        assert!(has_kind(&c1, Kind::TaskMarker { checked: true }));
        let (c2, _) = run(&c1, csel1.0, csel1.1, FormatCommand::ToggleBold);
        assert_eq!(c2, checked);

        // Multiple task items selected together
        let multi_tasks = "- [ ] one\n- [x] two";
        let (m1, msel1) = run(
            multi_tasks,
            0,
            multi_tasks.len(),
            FormatCommand::ToggleItalic,
        );
        assert_eq!(m1, "- [ ] *one*\n- [x] *two*");
        let (m2, _) = run(&m1, msel1.0, msel1.1, FormatCommand::ToggleItalic);
        assert_eq!(m2, multi_tasks);

        // Bullet list items
        let list = "- alpha\n- beta";
        let (l1, lsel1) = run(list, 0, list.len(), FormatCommand::ToggleBold);
        assert_eq!(l1, "- **alpha**\n- **beta**");
        let (l2, _) = run(&l1, lsel1.0, lsel1.1, FormatCommand::ToggleBold);
        assert_eq!(l2, list);

        // Blockquote
        let quote = "> wise words";
        let (q1, qsel1) = run(quote, 0, quote.len(), FormatCommand::ToggleItalic);
        assert_eq!(q1, "> *wise words*");
        assert!(has_kind(&q1, Kind::BlockQuote));
        let (q2, _) = run(&q1, qsel1.0, qsel1.1, FormatCommand::ToggleItalic);
        assert_eq!(q2, quote);

        // Heading
        let heading = "## Section Title";
        let (h1, hsel1) = run(heading, 0, heading.len(), FormatCommand::ToggleItalic);
        assert_eq!(h1, "## *Section Title*");
        assert!(has_kind(&h1, Kind::Heading(2)));
        let (h2, _) = run(&h1, hsel1.0, hsel1.1, FormatCommand::ToggleItalic);
        assert_eq!(h2, heading);
    }

    #[test]
    fn mixed_and_multiparagraph_and_overlapping_selections() {
        // Multi-paragraph round trip (10 toggles)
        let mut s = "one\n\ntwo".to_owned();
        let mut sel = (0, 8);
        for step in 0..10 {
            (s, sel) = run(&s, sel.0, sel.1, FormatCommand::ToggleItalic);
            if step % 2 == 0 {
                assert_eq!(s, "*one*\n\n*two*");
            } else {
                assert_eq!(s, "one\n\ntwo");
            }
        }

        // Mixed formatted + unformatted in one paragraph -> apply without duplicating
        let (m1, msel1) = run("hello *world*", 0, 13, FormatCommand::ToggleItalic);
        assert_eq!(m1, "*hello world*");
        let (m2, _) = run(&m1, msel1.0, msel1.1, FormatCommand::ToggleItalic);
        assert_eq!(m2, "hello world");

        // All formatted across two spans -> remove both
        let (a1, _) = run("*a* *b*", 0, 7, FormatCommand::ToggleItalic);
        assert_eq!(a1, "a b");

        // Multi-paragraph mixed: para 1 already italic, para 2 plain -> format only para 2
        let (pm1, pmsel1) = run("*one*\n\ntwo", 0, 10, FormatCommand::ToggleItalic);
        assert_eq!(pm1, "*one*\n\n*two*");
        let (pm2, _) = run(&pm1, pmsel1.0, pmsel1.1, FormatCommand::ToggleItalic);
        assert_eq!(pm2, "one\n\ntwo");

        // Selection overlapping opening delimiter of *world*
        let (o1, _) = run("hello *world*", 0, 10, FormatCommand::ToggleItalic);
        assert_eq!(o1, "*hello world*");
        assert!(has_kind(&o1, Kind::Emphasis));

        // Selection including delimiters of *hello*
        let (d1, dsel1) = run("*hello*", 0, 7, FormatCommand::ToggleItalic);
        assert_eq!(d1, "hello");
        assert_eq!(dsel1, (0, 5));

        // Alternate delimiters _hello_ and __hello__
        let (u1, usel1) = run("_hello_", 1, 6, FormatCommand::ToggleItalic);
        assert_eq!(u1, "hello");
        assert_eq!(usel1, (0, 5));
        let (u2, usel2) = run("__hello__", 2, 7, FormatCommand::ToggleBold);
        assert_eq!(u2, "hello");
        assert_eq!(usel2, (0, 5));
    }

    #[test]
    fn whitespace_escaped_malformed_and_unicode() {
        // Whitespace-only selection is a no-op for bold/italic
        let doc = Document::parse("   ");
        assert!(apply(&doc, 0, 3, FormatCommand::ToggleItalic).is_none());
        assert!(apply(&doc, 0, 3, FormatCommand::ToggleBold).is_none());

        // CommonMark invalid flanking context is a safe no-op (no delimiter accumulation)
        let doc = Document::parse("a(!)b");
        assert!(apply(&doc, 1, 4, FormatCommand::ToggleItalic).is_none());

        // Partial unformat with Unicode
        let (s, sel) = run("**a café b**", 4, 9, FormatCommand::ToggleBold);
        assert_eq!(s, "**a** café **b**");
        assert_eq!(&s[sel.0..sel.1], "café");

        // Emoji grapheme cluster
        let emoji = "hi 👩🏽‍💻 end";
        let start = emoji.find("👩").unwrap();
        let end = emoji.find(" end").unwrap();
        let (e1, esel1) = run(emoji, start, end, FormatCommand::ToggleItalic);
        assert_eq!(e1, "hi *👩🏽‍💻* end");
        let (e2, _) = run(&e1, esel1.0, esel1.1, FormatCommand::ToggleItalic);
        assert_eq!(e2, emoji);

        // Escaped emphasis is not treated as active emphasis, wraps and unwraps cleanly
        let (s1, sel1) = run("\\*lit\\*", 0, 7, FormatCommand::ToggleItalic);
        assert_eq!(s1, "*\\*lit\\**");
        let (s2, _) = run(&s1, sel1.0, sel1.1, FormatCommand::ToggleItalic);
        assert_eq!(s2, "\\*lit\\*");

        // Incomplete/malformed Markdown does not panic or corrupt
        let (m, _) = run("**unclosed", 2, 10, FormatCommand::ToggleItalic);
        assert_eq!(m, "***unclosed*");
    }

    #[test]
    fn inline_code_handles_backticks_padding_tasks_and_code_blocks() {
        let (s, sel) = run("a `b` c", 2, 5, FormatCommand::ToggleInlineCode);
        assert_eq!(s, "a b c");
        assert_eq!(sel, (2, 3));

        let (s, sel) = run("a ` b", 0, 5, FormatCommand::ToggleInlineCode);
        assert_eq!(s, "``a ` b``");
        assert_eq!(&s[sel.0..sel.1], "a ` b");

        // Leading+trailing spaces preserved outside backticks; inner backtick triggers CommonMark §6.1 padding
        let (s1, sel1) = run(" a ", 0, 3, FormatCommand::ToggleInlineCode);
        assert_eq!(s1, " `a` ");
        let (s2, _) = run(&s1, sel1.0, sel1.1, FormatCommand::ToggleInlineCode);
        assert_eq!(s2, " a ");

        let (p1, psel1) = run("`a`", 0, 3, FormatCommand::ToggleInlineCode);
        assert_eq!(p1, "a");
        let (p2, _) = run(&p1, psel1.0, psel1.1, FormatCommand::ToggleInlineCode);
        assert_eq!(p2, "`a`");

        let (b1, bsel1) = run("`a", 0, 2, FormatCommand::ToggleInlineCode);
        assert_eq!(b1, "`` `a ``");
        let (b2, _) = run(&b1, bsel1.0, bsel1.1, FormatCommand::ToggleInlineCode);
        assert_eq!(b2, "`a");

        // Task prefix preserved on inline code
        let task = "- [ ] run tests";
        let (t1, tsel1) = run(task, 0, task.len(), FormatCommand::ToggleInlineCode);
        assert_eq!(t1, "- [ ] `run tests`");
        let (t2, _) = run(&t1, tsel1.0, tsel1.1, FormatCommand::ToggleInlineCode);
        assert_eq!(t2, task);

        // Multi-paragraph inline code toggles cleanly
        let (p1, psel1) = run("one\n\ntwo", 0, 8, FormatCommand::ToggleInlineCode);
        assert_eq!(p1, "`one`\n\n`two`");
        let (p2, _) = run(&p1, psel1.0, psel1.1, FormatCommand::ToggleInlineCode);
        assert_eq!(p2, "one\n\ntwo");

        // Code blocks are no-op
        let fenced = "```rs\nlet x = 1;\n```";
        let (s, _) = run(fenced, 6, 15, FormatCommand::ToggleBold);
        assert_eq!(s, fenced);
        let (s, _) = run(fenced, 6, 15, FormatCommand::SetHeading(1));
        assert_eq!(s, fenced);
    }

    #[test]
    fn link_insert_url_detection_and_edit() {
        let (s, sel) = run("hello", 0, 5, FormatCommand::InsertLink);
        assert_eq!(s, "[hello]()");
        assert_eq!(sel, (8, 8));

        let (s, sel) = run("https://example.org", 0, 19, FormatCommand::InsertLink);
        assert_eq!(s, "[](https://example.org)");
        assert_eq!(sel, (1, 1));

        let (s, sel) = run("see [docs](https://a.b)!", 6, 6, FormatCommand::InsertLink);
        assert_eq!(s, "see [docs](https://a.b)!");
        assert_eq!(&s[sel.0..sel.1], "https://a.b");

        // Autolink selects inner URL
        let (s, sel) = run("see <https://a.b>!", 6, 6, FormatCommand::InsertLink);
        assert_eq!(s, "see <https://a.b>!");
        assert_eq!(&s[sel.0..sel.1], "https://a.b");

        // Task prefix preserved on InsertLink
        let task = "- [ ] docs";
        let (s, _) = run(task, 0, task.len(), FormatCommand::InsertLink);
        assert_eq!(s, "- [ ] [docs]()");
    }

    #[test]
    fn heading_levels_toggle_and_replace() {
        let (s, sel) = run("Title", 3, 3, FormatCommand::SetHeading(2));
        assert_eq!(s, "## Title");
        assert_eq!(sel, (6, 6));

        let (s, sel) = run(&s, sel.0, sel.1, FormatCommand::SetHeading(3));
        assert_eq!(s, "### Title");
        assert_eq!(sel, (7, 7));

        let (s, sel) = run(&s, sel.0, sel.1, FormatCommand::SetHeading(3));
        assert_eq!(s, "Title");
        assert_eq!(sel, (3, 3));

        // Blockquote prefix preserved
        let (s, _) = run("> Title", 2, 7, FormatCommand::SetHeading(2));
        assert_eq!(s, "> ## Title");
    }

    #[test]
    fn task_toggle_cycles_and_preserves_multiline() {
        let (s, sel) = run("Buy milk", 4, 4, FormatCommand::ToggleTask);
        assert_eq!(s, "- [ ] Buy milk");
        assert_eq!(sel, (10, 10));

        let (s, sel) = run(&s, sel.0, sel.1, FormatCommand::ToggleTask);
        assert_eq!(s, "- [x] Buy milk");
        assert_eq!(sel, (10, 10));

        let (s, sel) = run(&s, sel.0, sel.1, FormatCommand::ToggleTask);
        assert_eq!(s, "- [ ] Buy milk");
        assert_eq!(sel, (10, 10));

        let (s, _) = run("- one\n- [X] two", 0, 15, FormatCommand::ToggleTask);
        assert_eq!(s, "- [ ] one\n- [ ] two");

        // Blockquote task toggle
        let (s, _) = run("> - [ ] milk", 8, 8, FormatCommand::ToggleTask);
        assert_eq!(s, "> - [x] milk");
    }
}
