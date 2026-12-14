//! Pure, CommonMark-aware Markdown formatting transformations.
use crate::{Document, Element, Kind};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatCommand {
    ToggleBold,
    ToggleItalic,
    InsertLink,
    ToggleInlineCode,
    SetHeading(u8),
    ToggleTask,
}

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
/// Returns `None` when the command is a no-op (e.g. inside a code block).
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

    // Collapsed caret between an empty delimiter pair (not parsed by CommonMark).
    if lo == hi {
        let empty_pair = if dlen == 2 {
            source[..lo].ends_with("**") && source[lo..].starts_with("**")
        } else {
            source[..lo].ends_with('*')
                && source[lo..].starts_with('*')
                && !(source[..lo].ends_with("**") && source[lo..].starts_with("**"))
        };
        if empty_pair {
            return Some(TextChange {
                range: (lo - dlen)..(lo + dlen),
                replacement: String::new(),
                selection: (lo - dlen, lo - dlen),
            });
        }
    }

    // Check for an enclosing element of `kind`.
    let enclosing = doc
        .elements()
        .iter()
        .rev()
        .find(|e| e.kind == kind && e.range.start <= lo && hi <= e.range.end);

    if let Some(e) = enclosing {
        let outer = e.range.clone();
        if outer.len() >= dlen * 2 {
            let inner = (outer.start + dlen)..(outer.end - dlen);
            if lo == hi {
                let inner_text = source[inner.clone()].to_owned();
                let pos = lo.clamp(inner.start, inner.end) - dlen;
                return Some(TextChange {
                    range: outer,
                    replacement: inner_text,
                    selection: (pos, pos),
                });
            }
            if lo <= inner.start && hi >= inner.end {
                let inner_text = source[inner.clone()].to_owned();
                let outer_start = outer.start;
                let new_hi = outer_start + inner_text.len();
                return Some(TextChange {
                    range: outer,
                    replacement: inner_text,
                    selection: orient(outer_start, new_hi, backward),
                });
            }
            // Partial selection strictly inside an existing formatted span:
            // split into formatted prefix + unformatted selection + formatted suffix.
            let used_delim = &source[outer.start..outer.start + dlen];
            let left_raw = &source[inner.start..lo];
            let mid = &source[lo..hi];
            let right_raw = &source[hi..inner.end];

            let mut out = String::with_capacity(outer.len() + dlen * 2);
            let left_trimmed = left_raw.trim_end_matches([' ', '\t', '\r', '\n']);
            if !left_trimmed.is_empty() {
                out.push_str(used_delim);
                out.push_str(left_trimmed);
                out.push_str(used_delim);
            }
            out.push_str(&left_raw[left_trimmed.len()..]);

            let mid_start = outer.start + out.len();
            out.push_str(mid);
            let mid_end = outer.start + out.len();

            let right_trimmed = right_raw.trim_start_matches([' ', '\t', '\r', '\n']);
            let right_ws_len = right_raw.len() - right_trimmed.len();
            out.push_str(&right_raw[..right_ws_len]);
            if !right_trimmed.is_empty() {
                out.push_str(used_delim);
                out.push_str(right_trimmed);
                out.push_str(used_delim);
            }

            return Some(TextChange {
                range: outer,
                replacement: out,
                selection: orient(mid_start, mid_end, backward),
            });
        }
    }

    if lo == hi {
        return Some(TextChange {
            range: lo..lo,
            replacement: format!("{delim}{delim}"),
            selection: (lo + dlen, lo + dlen),
        });
    }

    // Wrap selection, respecting blank-line paragraph boundaries and CommonMark flanking whitespace.
    let selected = &source[lo..hi];
    let paragraphs = split_blank_line_paragraphs(selected);
    if paragraphs.len() == 1 {
        let (lead, core, trail) = trim_flanking_ws(selected);
        if core.is_empty() {
            return Some(TextChange {
                range: lo..hi,
                replacement: format!("{delim}{selected}{delim}"),
                selection: orient(lo + dlen, lo + dlen + selected.len(), backward),
            });
        }
        let replacement = format!("{lead}{delim}{core}{delim}{trail}");
        let inner_lo = lo + lead.len() + dlen;
        let inner_hi = inner_lo + core.len();
        Some(TextChange {
            range: lo..hi,
            replacement,
            selection: orient(inner_lo, inner_hi, backward),
        })
    } else {
        let mut out = String::with_capacity(selected.len() + paragraphs.len() * dlen * 2);
        for (chunk, sep) in paragraphs {
            let (lead, core, trail) = trim_flanking_ws(chunk);
            if core.is_empty() {
                out.push_str(chunk);
            } else {
                out.push_str(lead);
                out.push_str(delim);
                out.push_str(core);
                out.push_str(delim);
                out.push_str(trail);
            }
            out.push_str(sep);
        }
        let new_hi = lo + out.len();
        Some(TextChange {
            range: lo..hi,
            replacement: out,
            selection: orient(lo, new_hi, backward),
        })
    }
}

fn trim_flanking_ws(s: &str) -> (&str, &str, &str) {
    let trimmed_start = s.trim_start_matches([' ', '\t', '\r', '\n']);
    let lead = &s[..s.len() - trimmed_start.len()];
    let core = trimmed_start.trim_end_matches([' ', '\t', '\r', '\n']);
    let trail = &trimmed_start[core.len()..];
    (lead, core, trail)
}

/// Split `s` into `(paragraph, blank_line_separator)` pairs.
fn split_blank_line_paragraphs(s: &str) -> Vec<(&str, &str)> {
    let mut result = Vec::new();
    let bytes = s.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            let sep_start = if i > 0 && bytes[i - 1] == b'\r' {
                i - 1
            } else {
                i
            };
            // Check if the next line is blank (optional spaces/tabs followed by \r?\n).
            let mut j = i + 1;
            let mut blank_end = None;
            while j < bytes.len() {
                let mut k = j;
                while k < bytes.len() && matches!(bytes[k], b' ' | b'\t') {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'\r' {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'\n' {
                    blank_end = Some(k + 1);
                    j = k + 1;
                } else {
                    break;
                }
            }
            if let Some(sep_end) = blank_end {
                result.push((&s[start..sep_start], &s[sep_start..sep_end]));
                start = sep_end;
                i = sep_end;
                continue;
            }
        }
        i += 1;
    }
    result.push((&s[start..], ""));
    result
}

fn toggle_inline_code(
    doc: &Document<'_>,
    lo: usize,
    hi: usize,
    backward: bool,
) -> Option<TextChange> {
    let source = doc.source();

    if lo == hi && source[..lo].ends_with('`') && source[lo..].starts_with('`') {
        return Some(TextChange {
            range: (lo - 1)..(lo + 1),
            replacement: String::new(),
            selection: (lo - 1, lo - 1),
        });
    }

    let enclosing = doc
        .elements()
        .iter()
        .rev()
        .find(|e| e.kind == Kind::InlineCode && e.range.start <= lo && hi <= e.range.end);

    if let Some(e) = enclosing {
        let outer = e.range.clone();
        let raw = &source[outer.clone()];
        let n = raw.bytes().take_while(|&b| b == b'`').count();
        if n > 0 && outer.len() >= n * 2 {
            let inner = (outer.start + n)..(outer.end - n);
            let mut inner_str = &source[inner.clone()];
            let mut pad = 0usize;
            if inner_str.len() >= 2
                && inner_str.starts_with(' ')
                && inner_str.ends_with(' ')
                && inner_str.contains('`')
            {
                inner_str = &inner_str[1..inner_str.len() - 1];
                pad = 1;
            }
            let replacement = inner_str.to_owned();
            let sel = if lo == hi {
                let pos = lo.clamp(inner.start + pad, inner.end - pad) - (n + pad);
                (pos, pos)
            } else {
                orient(outer.start, outer.start + replacement.len(), backward)
            };
            return Some(TextChange {
                range: outer,
                replacement,
                selection: sel,
            });
        }
    }

    if lo == hi {
        return Some(TextChange {
            range: lo..lo,
            replacement: "``".to_owned(),
            selection: (lo + 1, lo + 1),
        });
    }

    let selected = &source[lo..hi];
    let max_run = max_backtick_run(selected);
    let ticks = "`".repeat(max_run + 1);
    let needs_pad = selected.starts_with('`')
        || selected.ends_with('`')
        || (selected.starts_with(' ')
            && selected.ends_with(' ')
            && !selected.bytes().all(|b| b == b' '));
    let pad = if needs_pad { " " } else { "" };
    let replacement = format!("{ticks}{pad}{selected}{pad}{ticks}");
    let inner_lo = lo + ticks.len() + pad.len();
    let inner_hi = inner_lo + selected.len();
    Some(TextChange {
        range: lo..hi,
        replacement,
        selection: orient(inner_lo, inner_hi, backward),
    })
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

    // If caret/selection is inside an existing inline link, select its URL for editing.
    if let Some((owner_idx, _)) = doc
        .elements()
        .iter()
        .enumerate()
        .rev()
        .find(|(_, e)| e.kind == Kind::Link && e.range.start <= lo && hi <= e.range.end)
        && let Some(suffix) = doc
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

    if lo == hi {
        return Some(TextChange {
            range: lo..lo,
            replacement: "[]()".to_owned(),
            selection: (lo + 1, lo + 1),
        });
    }

    let selected = &source[lo..hi];
    if selected.starts_with("http://")
        || selected.starts_with("https://")
        || selected.starts_with("mailto:")
    {
        return Some(TextChange {
            range: lo..hi,
            replacement: format!("[]({selected})"),
            selection: (lo + 1, lo + 1),
        });
    }
    let url_pos = lo + selected.len() + 3;
    Some(TextChange {
        range: lo..hi,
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
        let indent = line.bytes().take(3).take_while(|&b| b == b' ').count();
        let rest = &line[indent..];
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
            let prefix_start = ls + indent;
            let prefix_len = existing + sep_len;
            out.push_str(&line[..indent]);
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
        } else if !multi || !line.trim().is_empty() {
            let new_prefix = format!("{hashes} ");
            edits.push((ls + indent, 0, new_prefix.len()));
            out.push_str(&line[..indent]);
            out.push_str(&new_prefix);
            out.push_str(rest);
        } else {
            out.push_str(line);
        }

        if idx + 1 < lines.len() {
            out.push_str(&source[ce..fe]);
        }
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
        let indent = line
            .bytes()
            .take_while(|&b| matches!(b, b' ' | b'\t'))
            .count();
        let rest = &line[indent..];

        if let Some(marker_end) = list_marker_end(rest) {
            let after_marker = &rest[marker_end..];
            if let Some(check_char) = task_box_char(after_marker) {
                let toggled = if check_char == b' ' { 'x' } else { ' ' };
                let box_pos = ls + indent + marker_end + 1;
                edits.push((box_pos, 1, 1));
                out.push_str(&line[..indent + marker_end]);
                out.push('[');
                out.push(toggled);
                out.push_str(&after_marker[2..]);
            } else {
                let ins_pos = ls + indent + marker_end;
                edits.push((ins_pos, 0, 4));
                out.push_str(&line[..indent + marker_end]);
                out.push_str("[ ] ");
                out.push_str(after_marker);
            }
        } else if !multi || !line.trim().is_empty() {
            let ins_pos = ls + indent;
            edits.push((ins_pos, 0, 6));
            out.push_str(&line[..indent]);
            out.push_str("- [ ] ");
            out.push_str(rest);
        } else {
            out.push_str(line);
        }

        if idx + 1 < lines.len() {
            out.push_str(&source[ce..fe]);
        }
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

        // Unwrap bold from bold+italic
        let (s4, sel4) = run(&s3, sel3.0, sel3.1, FormatCommand::ToggleBold);
        assert_eq!(s4, "*hello* world");
        assert_eq!(&s4[sel4.0..sel4.1], "hello");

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
    fn partial_unformat_and_multiline_and_unicode() {
        let (s, sel) = run("**a café b**", 4, 9, FormatCommand::ToggleBold);
        assert_eq!(s, "**a** café **b**");
        assert_eq!(&s[sel.0..sel.1], "café");

        let (s, _) = run("one\n\ntwo", 0, 8, FormatCommand::ToggleBold);
        assert_eq!(s, "**one**\n\n**two**");

        // Escaped emphasis is not treated as active emphasis
        let (s, _) = run("\\*lit\\*", 0, 7, FormatCommand::ToggleItalic);
        assert_eq!(s, "*\\*lit\\**");
    }

    #[test]
    fn inline_code_handles_backticks_and_code_blocks_are_noop() {
        let (s, sel) = run("a `b` c", 2, 5, FormatCommand::ToggleInlineCode);
        assert_eq!(s, "a b c");
        assert_eq!(sel, (2, 3));

        let (s, sel) = run("a ` b", 0, 5, FormatCommand::ToggleInlineCode);
        assert_eq!(s, "``a ` b``");
        assert_eq!(&s[sel.0..sel.1], "a ` b");

        let (s, sel) = run("`x`", 0, 3, FormatCommand::ToggleInlineCode);
        assert_eq!(s, "x");
        assert_eq!(sel, (0, 1));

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
    }
}
