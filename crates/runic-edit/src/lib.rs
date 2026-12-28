#![doc = include_str!("../README.md")]
mod presentation;
pub mod search;
mod theme;

use presentation::ParseCache;
use rune::{Color, DisplayMap, El, Key, KeyEvent, TextEdit, TextHighlight, Tx, col, text_input};
pub use runic_markdown::{Document, Element, FormatCommand as Command, Kind, Syntax};
pub use search::SearchState;
use std::{cell::Cell, ops::Range};
pub use theme::Theme;

/// True when `dash_pos` points to a lone `-` at the start of a line (after
/// optional spaces/tabs or blockquote `>` prefixes) and `focus` sits at the
/// end of that line after only optional spaces/tabs.
fn is_transient_dash_valid(source: &str, dash_pos: usize, focus: usize) -> bool {
    let bytes = source.as_bytes();
    if bytes.get(dash_pos) != Some(&b'-') || focus <= dash_pos || focus > bytes.len() {
        return false;
    }
    if !matches!(bytes.get(focus), None | Some(b'\n' | b'\r')) {
        return false;
    }
    if !bytes[dash_pos + 1..focus]
        .iter()
        .all(|b| matches!(b, b' ' | b'\t'))
    {
        return false;
    }
    let line_start = bytes[..dash_pos]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    bytes[line_start..dash_pos]
        .iter()
        .all(|b| matches!(b, b' ' | b'\t' | b'>'))
}

/// Presentation mode for the Markdown surface.
///
/// User-facing names are **Markdown** (`Mode::Source`) and **Live Preview** (`Mode::Hybrid`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// Raw Markdown editing with permanently accented syntax markers.
    Source,
    /// Live Preview editing with contextual concealment of inactive syntax markers.
    #[default]
    Hybrid,
}

/// Undo history semantics when replacing the whole document.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HistoryMode {
    /// Discard undo/redo history and reset caret to byte 0 (e.g. New, Open, Recovery).
    Reset,
    /// Record the replacement as a single undoable step.
    Record,
}

/// Primary selection in committed UTF-8 source byte coordinates.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Selection {
    /// Fixed end of the selection.
    pub anchor: usize,
    /// Moving end of the selection (caret).
    pub focus: usize,
}

impl Selection {
    /// Ordered `(start, end)` byte range (`start <= end`).
    pub const fn range(self) -> (usize, usize) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }

    pub const fn is_collapsed(self) -> bool {
        self.anchor == self.focus
    }

    pub const fn is_backward(self) -> bool {
        self.focus < self.anchor
    }
}

/// Layout and identity configuration for an [`Editor`] instance.
#[derive(Clone, Debug)]
pub struct EditorConfig {
    /// Stable Rune key for the editable field.
    pub editor_key: String,
    /// Distinct Rune key for the search input.
    pub query_key: String,
    /// Key of the host scroll container, or None to disable explicit following.
    pub scroll_viewport: Option<String>,
    /// Accessible name for the document field.
    pub label: String,
    /// Hint shown when the document is empty.
    pub placeholder: String,
    /// Maximum field width in points, including padding. None fills available width.
    pub max_width: Option<f32>,
    /// Inset on all four sides in points.
    pub padding: f32,
}

impl EditorConfig {
    /// Derive field, query and scroll keys from one stable, unique name.
    /// Attach the returned scroll key to the surrounding Rune scroll container.
    pub fn named(name: &str) -> Self {
        Self {
            editor_key: format!("{name}-editor"),
            query_key: format!("{name}-query"),
            scroll_viewport: Some(format!("{name}-page")),
            ..Self::default()
        }
    }
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            editor_key: "editor".into(),
            query_key: "query".into(),
            scroll_viewport: Some("page".into()),
            label: "Markdown document".into(),
            placeholder: "Start writing…".into(),
            max_width: Some(Theme::WIDTH),
            padding: Theme::GUTTER,
        }
    }
}

/// Self-contained Markdown editor engine.
///
/// Owns committed text, selection, undo/redo history, Markdown parse cache,
/// presentation mode, contextual concealment, formatting commands, and search state.
pub struct Editor {
    edit: TextEdit,
    mode: Mode,
    config: EditorConfig,
    memo_key: String,
    theme_override: Option<Theme>,
    cache: ParseCache,
    search: SearchState,
    revision: u64,
    transient_list_dash: Cell<Option<usize>>,
    suppress_next_transient: Cell<bool>,
    last_len: usize,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new("")
    }
}

impl Editor {
    /// Create a new editor initialized with UTF-8 Markdown `source` in Hybrid mode.
    pub fn new(source: impl Into<String>) -> Self {
        Self::with_config(source, EditorConfig::default())
    }

    /// Create a new editor with explicit configuration.
    pub fn with_config(source: impl Into<String>, config: EditorConfig) -> Self {
        let mut edit = TextEdit::new(source);
        edit.set_caret(0);
        let last_len = edit.text.len();
        let memo_key = format!("__runic_editor_memo_{}", config.editor_key);
        Self {
            edit,
            mode: Mode::Hybrid,
            config,
            memo_key,
            theme_override: None,
            cache: ParseCache::default(),
            search: SearchState::default(),
            revision: 0,
            transient_list_dash: Cell::new(None),
            suppress_next_transient: Cell::new(false),
            last_len,
        }
    }

    /// Authoritative committed UTF-8 Markdown source.
    pub fn source(&self) -> &str {
        &self.edit.text
    }

    /// Whether committed source contains zero bytes.
    pub fn is_empty(&self) -> bool {
        self.edit.text.is_empty()
    }

    /// Per-editor counter starting at zero, wrapping after u64::MAX.
    /// Compare before and after a host command to observe committed byte changes.
    /// Undoing back to a saved source advances this too. Compare bytes for dirty state.
    /// Selection, preedit, mode, theme and search never advance it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Reset clears search and history even for equal bytes. Record preserves
    /// selection on equal bytes and otherwise moves the caret to the end.
    pub fn replace_document(&mut self, source: impl Into<String>, history: HistoryMode) {
        let source = source.into();
        let changed = self.source() != source;
        self.transient_list_dash.set(None);
        match history {
            HistoryMode::Reset => {
                self.edit.replace_text(source);
                self.edit.set_caret(0);
                self.search.reset();
            }
            HistoryMode::Record if changed => self.edit.replace_text_recorded(source),
            HistoryMode::Record => return,
        }
        self.last_len = self.edit.text.len();
        if changed {
            self.committed();
        }
    }

    /// Current primary selection in committed UTF-8 source bytes.
    pub fn selection(&self) -> Selection {
        Selection {
            anchor: self.edit.anchor,
            focus: self.edit.focus,
        }
    }

    /// Currently selected committed source slice.
    pub fn selected_text(&self) -> &str {
        self.edit.selected()
    }

    /// Collapse selection and move caret to `offset` (clamped to a UTF-8 char boundary).
    pub fn set_caret(&mut self, offset: usize) {
        let pos = self
            .edit
            .text
            .floor_char_boundary(offset.min(self.edit.text.len()));
        self.edit.set_caret(pos);
        if let Some(dash) = self.transient_list_dash.get()
            && !is_transient_dash_valid(&self.edit.text, dash, pos)
        {
            self.transient_list_dash.set(None);
        }
    }

    /// Set primary selection `(anchor, focus)` in committed UTF-8 source bytes.
    pub fn set_selection(&mut self, anchor: usize, focus: usize) {
        let a = self
            .edit
            .text
            .floor_char_boundary(anchor.min(self.edit.text.len()));
        let f = self
            .edit
            .text
            .floor_char_boundary(focus.min(self.edit.text.len()));
        self.edit.set_selection(a, f);
        if let Some(dash) = self.transient_list_dash.get()
            && (a != f || !is_transient_dash_valid(&self.edit.text, dash, f))
        {
            self.transient_list_dash.set(None);
        }
    }

    /// Insert `text` at the current selection as an undoable edit.
    pub fn insert(&mut self, text: &str) {
        if text.is_empty() && self.selection().is_collapsed() {
            return;
        }
        let was_collapsed = self.selection().is_collapsed();
        let changed = self.selected_text() != text;
        self.edit.insert(text);
        self.last_len = self.edit.text.len();
        if was_collapsed && self.edit.anchor == self.edit.focus {
            if text == "-"
                && self.edit.focus >= 1
                && is_transient_dash_valid(&self.edit.text, self.edit.focus - 1, self.edit.focus)
            {
                self.transient_list_dash.set(Some(self.edit.focus - 1));
            } else if let Some(dash) = self.transient_list_dash.get()
                && is_transient_dash_valid(&self.edit.text, dash, self.edit.focus)
            {
                // Preserve transient state while typing spaces after `-`.
            } else {
                self.transient_list_dash.set(None);
            }
        } else {
            self.transient_list_dash.set(None);
        }
        if changed {
            self.committed();
        }
    }

    fn committed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.search.refresh(&self.edit.text);
    }

    fn note_interactive_change(&mut self) {
        let prev_len = self.last_len;
        let cur_len = self.edit.text.len();
        self.last_len = cur_len;
        let suppressed = self.suppress_next_transient.replace(false);
        if suppressed || self.edit.anchor != self.edit.focus {
            self.transient_list_dash.set(None);
            return;
        }
        let focus = self.edit.focus;
        if cur_len == prev_len + 1
            && focus >= 1
            && is_transient_dash_valid(&self.edit.text, focus - 1, focus)
        {
            self.transient_list_dash.set(Some(focus - 1));
        } else if let Some(dash) = self.transient_list_dash.get()
            && is_transient_dash_valid(&self.edit.text, dash, focus)
        {
            // Keep transient suppression while typing spaces after the lone `-`
            // or backspacing trailing spaces back to the lone `-`.
        } else {
            self.transient_list_dash.set(None);
        }
    }

    fn active_transient_list_dash(&self) -> Option<usize> {
        let dash = self.transient_list_dash.get()?;
        if !self.edit.focused
            || self.edit.anchor != self.edit.focus
            || !is_transient_dash_valid(&self.edit.text, dash, self.edit.focus)
        {
            self.transient_list_dash.set(None);
            return None;
        }
        (self.mode == Mode::Hybrid).then_some(dash)
    }

    /// Whether the document field has Rune focus.
    pub fn is_focused(&self) -> bool {
        self.edit.focused
    }

    /// Whether an IME preedit is active in the document.
    pub fn is_composing(&self) -> bool {
        self.edit.is_composing()
    }

    /// Undo the latest logical edit. Returns `true` if the source changed.
    pub fn undo(&mut self) -> bool {
        let before = self.edit.text.clone();
        self.transient_list_dash.set(None);
        self.edit.undo();
        self.last_len = self.edit.text.len();
        if self.edit.text != before {
            self.committed();
            true
        } else {
            false
        }
    }

    /// Redo the latest undone edit. Returns `true` if the source changed.
    pub fn redo(&mut self) -> bool {
        let before = self.edit.text.clone();
        self.transient_list_dash.set(None);
        self.edit.redo();
        self.last_len = self.edit.text.len();
        if self.edit.text != before {
            self.committed();
            true
        } else {
            false
        }
    }

    /// Whether Rune has a recorded undo step.
    pub fn can_undo(&self) -> bool {
        self.edit.history_len().0 > 0
    }

    /// Whether Rune has a recorded redo step.
    pub fn can_redo(&self) -> bool {
        self.edit.history_len().1 > 0
    }

    /// Current presentation mode, initially Live Preview.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Switch presentation mode without modifying document contents or history.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Switch presentation mode and keep the caret visible inside the configured scroll viewport.
    pub fn set_mode_and_follow(&mut self, mode: Mode, tx: &mut Tx) {
        if self.mode != mode {
            self.mode = mode;
            self.follow_caret(tx);
        }
    }

    /// Switch mode and return the new mode.
    pub fn toggle_mode(&mut self) -> Mode {
        self.mode = if self.mode == Mode::Source {
            Mode::Hybrid
        } else {
            Mode::Source
        };
        self.mode
    }

    /// Switch mode and request post-layout caret following.
    pub fn toggle_mode_and_follow(&mut self, tx: &mut Tx) -> Mode {
        let next = self.toggle_mode();
        self.follow_caret(tx);
        next
    }

    /// Read field identity and layout settings.
    pub fn config(&self) -> &EditorConfig {
        &self.config
    }

    /// Replace field settings. Keep keys stable while mounted.
    pub fn set_config(&mut self, config: EditorConfig) {
        self.config = config;
    }

    /// Override the palette for this editor and its Find input. None restores host colors.
    pub fn set_theme(&mut self, theme: Option<Theme>) {
        self.theme_override = theme;
    }

    /// Resolve the override or the light/dark system palette.
    pub fn theme(&self, system_dark: bool) -> Theme {
        self.theme_override
            .unwrap_or_else(|| Theme::new(system_dark))
    }

    /// Request focus on this editor field.
    pub fn focus(&self, tx: &mut Tx) {
        tx.focus(self.config.editor_key.clone(), false);
    }

    /// Clear focus flags on both the document field and its Find query input.
    ///
    /// Multi-document hosts that unmount an inactive editor while reusing element keys
    /// call this before switching tabs so stale model focus flags cannot steal focus on remount.
    pub fn blur(&mut self) {
        self.edit.focused = false;
        self.transient_list_dash.set(None);
        self.search.blur();
    }

    /// Execute a Markdown formatting command as a single logical undo step.
    ///
    /// Returns `true` if committed document bytes changed.
    pub fn execute(&mut self, command: Command) -> bool {
        if self.edit.is_composing() {
            return false;
        }
        let change = self.cache.with_doc(&self.edit.text, |doc| {
            runic_markdown::format::apply(doc, self.edit.anchor, self.edit.focus, command)
        });
        self.apply_change(change)
    }

    fn toggle_checkbox(&mut self, range: Range<usize>) -> bool {
        if self.mode != Mode::Hybrid || self.is_composing() {
            return false;
        }
        let change = self.cache.with_doc(&self.edit.text, |doc| {
            runic_markdown::format::toggle_checkbox(doc, range, (self.edit.anchor, self.edit.focus))
        });
        self.apply_change(change)
    }

    fn apply_change(&mut self, change: Option<runic_markdown::format::TextChange>) -> bool {
        let Some(change) = change else {
            return false;
        };
        if !change.modifies_text(&self.edit.text) {
            self.set_selection(change.selection.0, change.selection.1);
            return false;
        }
        let range = change.range;
        let replacement = change.replacement;
        let (anchor, focus) = change.selection;
        self.transient_list_dash.set(None);
        self.edit.undo_group(|e| {
            e.set_selection(range.start, range.end);
            e.insert(&replacement);
            e.set_selection(anchor, focus);
        });
        self.last_len = self.edit.text.len();
        self.committed();
        true
    }

    /// Map a keyboard event to an editor formatting command.
    pub fn shortcut_command(event: &KeyEvent) -> Option<Command> {
        if event.mods.alt {
            return None;
        }
        let shift = event.mods.shift;
        match event.key {
            Key::Command('b') if !shift => Some(Command::ToggleBold),
            Key::Command('i') if !shift => Some(Command::ToggleItalic),
            Key::Command('k') if !shift => Some(Command::InsertLink),
            Key::Command('`') if !shift => Some(Command::ToggleInlineCode),
            Key::Command(d @ '1'..='6') if !shift => Some(Command::SetHeading(d as u8 - b'0')),
            Key::Command('x') if shift => Some(Command::ToggleTask),
            _ => None,
        }
    }

    /// Read-only access to the editor's search state.
    pub fn search(&self) -> &SearchState {
        &self.search
    }

    /// Open search (selecting any existing query) and focus the query input.
    pub fn open_search(&mut self, tx: &mut Tx) {
        self.search.open(&self.edit.text);
        tx.focus_when_shown(self.config.query_key.clone(), false);
    }

    /// Close search, moving the editor caret to the active match if the query was focused.
    pub fn close_search(&mut self, tx: &mut Tx) {
        if let Some(hit) = self.search.close() {
            self.set_caret(hit.start);
            self.follow_caret(tx);
        }
        self.focus(tx);
    }

    /// Open search without moving focus, replace the query and select the first result.
    pub fn set_search_query(&mut self, query: impl Into<String>) {
        self.search.set_query(query, &self.edit.text);
    }

    /// Choose exact matching or Unicode case folding.
    pub fn set_search_case_sensitive(&mut self, sensitive: bool) {
        self.search.set_case_sensitive(sensitive, &self.edit.text);
    }

    /// Change case sensitivity and reveal the result if Find is focused.
    pub fn toggle_search_case(&mut self, tx: &mut Tx) {
        self.search.toggle_case(&self.edit.text);
        if self.search.is_query_focused() {
            self.reveal_search_match(tx);
        }
    }

    /// Advance with wraparound, or open Find when closed.
    pub fn next_match(&mut self, tx: &mut Tx) {
        self.step_search(false, tx);
    }

    /// Step backwards with wraparound, or open Find when closed.
    pub fn prev_match(&mut self, tx: &mut Tx) {
        self.step_search(true, tx);
    }

    fn step_search(&mut self, back: bool, tx: &mut Tx) {
        if self.search.is_open() {
            if self.search.step(back) {
                self.reveal_search_match(tx);
            }
        } else {
            self.open_search(tx);
        }
    }

    /// Handle search-related keyboard shortcuts (`F3`, `Ctrl+G`, `Enter`/`Shift+Enter` and
    /// `Alt+C` when the search query is focused, `Escape` when search is open).
    pub fn handle_search_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.is_composing() || self.search.is_composing() {
            return false;
        }
        let shift = event.mods.shift;
        match &event.key {
            Key::Command('g') | Key::Function(3) => {
                self.step_search(shift, tx);
                true
            }
            Key::Text(s)
                if event.mods.alt
                    && !event.mods.cmd
                    && !event.mods.ctrl
                    && s.eq_ignore_ascii_case("c")
                    && self.search.is_query_focused() =>
            {
                self.toggle_search_case(tx);
                true
            }
            Key::Enter if self.search.is_query_focused() => {
                self.step_search(shift, tx);
                true
            }
            Key::Escape if self.search.is_open() => {
                self.close_search(tx);
                true
            }
            _ => false,
        }
    }

    /// Inspect the cached parsed Markdown document for the current committed source.
    pub fn with_document<R>(&self, f: impl FnOnce(&Document<'_>) -> R) -> R {
        self.cache.with_doc(&self.edit.text, f)
    }

    /// Currently concealed source byte ranges under the active mode, selection, focus and search state.
    pub fn concealed_ranges(&self) -> Vec<Range<usize>> {
        let theme = self.theme(false);
        let transient = self.active_transient_list_dash();
        self.cache.with_cached(&self.edit.text, |cached| {
            presentation::build_cached(
                &self.edit,
                self.mode,
                theme,
                cached,
                self.search.matches(),
                transient,
            )
            .concealed
        })
    }

    /// Source-to-visual [`DisplayMap`] for the current presentation state.
    pub fn display_map(&self) -> DisplayMap {
        let transient = self.active_transient_list_dash();
        self.cache.with_cached(&self.edit.text, |cached| {
            presentation::build_cached(
                &self.edit,
                self.mode,
                self.theme(false),
                cached,
                self.search.matches(),
                transient,
            )
            .display_map(&self.edit.text)
        })
    }

    /// Map a committed source UTF-8 byte offset to its visual display byte offset.
    pub fn source_to_visual(&self, source_byte: usize) -> usize {
        self.display_map().model_to_display(source_byte)
    }

    /// Map a visual display UTF-8 byte offset to its canonical source byte offset.
    pub fn visual_to_source(&self, visual_byte: usize) -> usize {
        self.display_map().display_to_model(visual_byte)
    }

    /// Scroll the configured viewport to keep the current search match visible.
    pub fn reveal_search_match(&self, tx: &mut Tx) {
        let Some(viewport) = self.config.scroll_viewport.clone() else {
            return;
        };
        let key = self.match_highlight_key();
        tx.read_highlights_after_layout_erased(viewport.clone(), [key], move |_, b, tx| {
            if let (Some(rect), Some(hit)) = (b.viewport_rect, &b.highlights[0])
                && (hit.top() < 0. || hit.bottom() > rect[3])
            {
                tx.scroll_to_instant(
                    viewport,
                    0.,
                    (b.scroll_offset[1] + hit.top() - rect[3] * 0.35).max(0.),
                );
            }
        });
    }

    /// Scroll the configured viewport to keep the editor caret visible after a layout change.
    pub fn follow_caret(&self, tx: &mut Tx) {
        self.follow_caret_with_theme(tx, self.theme(false));
    }

    /// Follow after switching to a new host-supplied writing scale.
    pub fn follow_caret_with_theme(&self, tx: &mut Tx, theme: Theme) {
        let margin = self.theme_override.unwrap_or(theme).body.line_px();
        let Some(viewport) = self.config.scroll_viewport.clone() else {
            return;
        };
        let key = self.caret_highlight_key();
        tx.read_highlights_after_layout_erased(viewport.clone(), [key], move |_, b, tx| {
            if let (Some(rect), Some(hit)) = (b.viewport_rect, &b.highlights[0])
                && (hit.top() < margin || hit.bottom() > rect[3] - margin)
            {
                let target = if hit.top() < margin {
                    b.scroll_offset[1] + hit.top() - margin
                } else {
                    b.scroll_offset[1] + hit.bottom() - rect[3] + margin
                };
                tx.scroll_to_instant(viewport, 0., target.max(0.));
            }
        });
    }

    fn match_highlight_key(&self) -> String {
        format!("__runic_match_{}", self.config.editor_key)
    }

    fn caret_highlight_key(&self) -> String {
        format!("__runic_caret_{}", self.config.editor_key)
    }

    /// Start building the Rune element for this editor.
    pub fn view<'a, S: 'static>(
        &'a self,
        access: fn(&mut S) -> &mut Editor,
        theme: Theme,
    ) -> EditorView<'a, S> {
        EditorView {
            editor: self,
            access,
            theme,
            on_change: None,
        }
    }

    /// Build the Rune text input for this editor's search query.
    pub fn search_input<S: 'static>(&self, access: fn(&mut S) -> &mut Editor, theme: Theme) -> El {
        let theme = self.theme_override.unwrap_or(theme);
        text_input(&self.search.query, theme.label)
            .key(self.config.query_key.clone())
            .label("Find in document")
            .placeholder("Find in document", theme.secondary)
            .single_line()
            .grow(1.)
            .min_w(0.)
            .px(theme.space(2.5))
            .py(theme.space(1.5))
            .fill(theme.wash)
            .focus_ring(Theme::FOCUS_WIDTH, -Theme::FOCUS_WIDTH, theme.accent)
            .focus_ring_always()
            .radius(theme.radius)
            .color(theme.ink)
            .caret(theme.caret, theme.selection)
            .on_edit(move |s: &mut S| &mut access(s).search.query)
            .on_input_change(move |s: &mut S, tx| {
                let ed = access(s);
                ed.search.refresh(&ed.edit.text);
                if ed.search.is_query_focused() {
                    ed.reveal_search_match(tx);
                }
            })
    }

    #[cfg(test)]
    pub(crate) fn set_focused_for_test(&mut self, focused: bool) {
        self.edit.focused = focused;
    }

    #[cfg(test)]
    pub(crate) fn cache_elements_ptr(&self) -> Option<*const Element> {
        self.cache.elements_ptr()
    }
}

/// Builder for rendering an [`Editor`] inside a Rune view.
pub struct EditorView<'a, S: 'static> {
    editor: &'a Editor,
    access: fn(&mut S) -> &mut Editor,
    theme: Theme,
    on_change: Option<fn(&mut S, &mut Tx)>,
}

impl<'a, S: 'static> EditorView<'a, S> {
    /// Observe edits routed through this view, once after revision and search update.
    /// Direct method calls have no host or transaction. Use [`Editor::revision`]
    /// for those, including toolbar commands and document replacement.
    pub fn on_change(mut self, f: fn(&mut S, &mut Tx)) -> Self {
        self.on_change = Some(f);
        self
    }

    /// Build the configured Rune [`El`] for the editor surface.
    pub fn build(self) -> El {
        use std::hash::{Hash, Hasher};

        let access = self.access;
        let on_change = self.on_change;
        let t = self.editor.theme_override.unwrap_or(self.theme);
        let edit = &self.editor.edit;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        edit.model_id().hash(&mut h);
        edit.content_revision().hash(&mut h);
        edit.text.len().hash(&mut h);
        edit.anchor.hash(&mut h);
        edit.focus.hash(&mut h);
        edit.focused.hash(&mut h);
        edit.affinity.hash(&mut h);
        edit.preedit().hash(&mut h);
        if edit.is_composing() {
            edit.preedit_clauses().hash(&mut h);
        }
        edit.has_extra_carets().hash(&mut h);
        if edit.has_extra_carets() {
            for c in edit.secondary_carets() {
                c.hash(&mut h);
            }
        }
        let transient = self.editor.active_transient_list_dash();
        (self.editor.mode == Mode::Hybrid).hash(&mut h);
        transient.hash(&mut h);
        t.hash_bits(&mut h);
        self.editor.search.is_open().hash(&mut h);
        self.editor.search.matches_version().hash(&mut h);
        self.editor.search.current_index().hash(&mut h);
        self.editor.config.editor_key.hash(&mut h);
        self.editor.config.label.hash(&mut h);
        self.editor.config.placeholder.hash(&mut h);
        self.editor.config.max_width.map(f32::to_bits).hash(&mut h);
        self.editor.config.padding.to_bits().hash(&mut h);
        (access as usize).hash(&mut h);
        on_change.map(|f| f as usize).hash(&mut h);
        let version = h.finish();

        // Wrap the rich text field as a child of a lightweight container so
        // Rune's memo placeholder clones only the empty wrapper root and shares
        // the decorated field via Rc without copying text, spans, or ranges.
        rune::memo(self.editor.memo_key.as_str(), version, || {
            let search_hits = self.editor.search.matches();
            let mut pres = self
                .editor
                .cache
                .with_cached(&self.editor.edit.text, |cached| {
                    presentation::build_cached(
                        &self.editor.edit,
                        self.editor.mode,
                        t,
                        cached,
                        search_hits,
                        transient,
                    )
                });

            let max_w = self
                .editor
                .config
                .max_width
                .map(|w| if w == Theme::WIDTH { t.width } else { w });

            let mut field = text_input(&self.editor.edit, t.body)
                .key(self.editor.config.editor_key.clone())
                .label(self.editor.config.label.clone())
                .w_full()
                .grow(1.)
                .padding(if self.editor.config.padding == Theme::GUTTER {
                    t.gutter
                } else {
                    self.editor.config.padding
                })
                .placeholder(self.editor.config.placeholder.clone(), t.secondary)
                .on_edit(move |s: &mut S| &mut access(s).edit)
                .on_input_paste(move |state: &mut S, content, _| {
                    access(state).suppress_next_transient.set(true);
                    // Rune's default paste sanitizes CRLF to LF. Raw insertion keeps
                    // clipboard bytes intact while still recording a Rune undo step
                    // and triggering on_input_change.
                    if !content.text().contains('\r') {
                        return false;
                    }
                    access(state).edit.insert(content.text());
                    true
                })
                .on_input_key(move |state: &mut S, event, tx| {
                    let ed = access(state);
                    if ed.is_composing() {
                        return false;
                    }
                    if matches!(event.key, Key::Command('z') | Key::Command('y')) {
                        ed.suppress_next_transient.set(true);
                        return false;
                    }
                    let Some(cmd) = Editor::shortcut_command(event) else {
                        return false;
                    };
                    if tx.key_repeat() {
                        return true;
                    }
                    let changed = ed.execute(cmd);
                    if changed && let Some(cb) = on_change {
                        cb(state, tx);
                    }
                    true
                })
                .on_input_change(move |state: &mut S, tx| {
                    let ed = access(state);
                    ed.note_interactive_change();
                    ed.committed();
                    if ed.search.is_query_focused() {
                        ed.reveal_search_match(tx);
                    }
                    if let Some(cb) = on_change {
                        cb(state, tx);
                    }
                })
                .return_inserts_newline(true)
                .color(t.ink)
                .caret(t.caret, t.selection);

            // Both setters rebuild the display map. Install the smaller set first.
            if !pres.replacements.is_empty() {
                let tasks: Vec<_> = pres
                    .replacements
                    .iter()
                    .filter(|(_, s)| *s != "•")
                    .map(|(r, _)| r.clone())
                    .collect();
                field = field.replace_ranges(pres.replacements);
                if !tasks.is_empty() {
                    field = field.on_input_press(move |state: &mut S, press, tx| {
                        let Some(byte) = press.glyph_offset() else {
                            return false;
                        };
                        if press.clicks() != 1 || press.mods() != Default::default() {
                            return false;
                        }
                        let Some(r) = tasks
                            .get(tasks.partition_point(|r| r.end <= byte))
                            .filter(|r| r.contains(&byte))
                        else {
                            return false;
                        };
                        if !access(state).toggle_checkbox(r.clone()) {
                            return false;
                        }
                        if let Some(cb) = on_change {
                            cb(state, tx);
                        }
                        true
                    });
                }
            }
            if !pres.concealed.is_empty() {
                // Rune merges touching ranges. Coalesce before passing them
                // through its iterator and allocating the field overrides.
                pres.concealed.dedup_by(|next, prev| {
                    if next.start > prev.end {
                        return false;
                    }
                    prev.end = prev.end.max(next.end);
                    true
                });
                field = field.conceal(pres.concealed);
            }
            if !pres.layouts.is_empty() {
                field = field.line_layouts(pres.layouts);
            }
            if !pres.fills.is_empty() {
                field = field.line_fills(pres.fills);
            }
            if !pres.families.is_empty() {
                field = field.span_families(pres.families);
            }
            // Every rich-input setter remaps the decorations already present.
            // Add the largest collection last so Rune only flattens it once.
            if !pres.spans.is_empty() {
                field = field.spans(pres.spans);
            }
            if let Some(max_w) = max_w {
                field = field.max_w(max_w);
            }

            let mut highlights = Vec::new();
            if self.editor.search.is_open() {
                let current = self.editor.search.current_index();
                let match_key = self.editor.match_highlight_key();
                for (i, r) in self.editor.search.matches().iter().enumerate() {
                    if Some(i) == current {
                        highlights.push(
                            TextHighlight::new(r.clone(), t.current_match()).key(match_key.clone()),
                        );
                    } else {
                        highlights.push(TextHighlight::new(r.clone(), t.other_match()));
                    }
                }
            }
            if self.editor.edit.focused {
                highlights.push(
                    TextHighlight::caret(self.editor.edit.focus, Color::TRANSPARENT)
                        .key(self.editor.caret_highlight_key()),
                );
            }
            if !highlights.is_empty() {
                field = field.text_highlights(highlights);
            }
            let mut wrap = col().w_full().grow(1.);
            if let Some(max_w) = max_w {
                wrap = wrap.max_w(max_w);
            }
            wrap.child(field)
        })
    }
}

#[cfg(test)]
mod workload;

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Mods, Runtime};

    #[test]
    fn independent_editors_do_not_share_state() {
        let mut a = Editor::new("hello **world**");
        let mut b = Editor::new("# Title\n\n- [ ] task");

        a.set_selection(0, 5);
        assert!(a.execute(Command::ToggleBold));
        assert_eq!(a.source(), "**hello** **world**");
        assert_eq!(b.source(), "# Title\n\n- [ ] task");
        assert_eq!(a.revision(), 1);
        assert_eq!(b.revision(), 0);

        a.set_search_query("hello");
        assert_eq!(a.search().matches().len(), 1);
        assert!(b.search().matches().is_empty());

        b.set_caret(b.source().find("task").unwrap());
        assert!(b.execute(Command::ToggleTask));
        assert_eq!(b.source(), "# Title\n\n- [x] task");

        assert!(a.undo());
        assert_eq!(a.source(), "hello **world**");
        assert_eq!(b.source(), "# Title\n\n- [x] task");
    }

    #[test]
    fn replace_document_respects_history_mode() {
        let mut ed = Editor::new("first");
        ed.replace_document("second", HistoryMode::Reset);
        assert_eq!(ed.source(), "second");
        assert!(!ed.can_undo());

        ed.replace_document("third", HistoryMode::Record);
        assert_eq!(ed.source(), "third");
        assert!(ed.can_undo());
        assert!(ed.undo());
        assert_eq!(ed.source(), "second");
        assert!(ed.redo());
        assert_eq!(ed.source(), "third");
    }

    #[test]
    fn search_reveals_only_overlapping_owners() {
        let source = "**é** and **日** and **x**";
        let mut ed = Editor::new(source);
        ed.set_search_query("日");
        assert_eq!(ed.concealed_ranges().len(), 6);
        ed.set_search_query("日**");
        let hidden = ed.concealed_ranges();
        assert_eq!(hidden.len(), 4);
        let middle = source.find("**日**").unwrap();
        assert!(
            hidden
                .iter()
                .all(|r| r.end <= middle || r.start >= middle + "**日**".len())
        );
        ed.set_search_query("**");
        assert!(ed.concealed_ranges().is_empty());
        assert_eq!((ed.source(), ed.revision()), (source, 0));
    }

    #[test]
    #[ignore = "optimized dense search presentation"]
    fn profile_dense_markers() {
        let mut ed = Editor::new("**é** and **日** ".repeat(3000));
        ed.set_search_query("日");
        ed.with_document(|_| ());
        let start = std::time::Instant::now();
        assert_eq!(ed.concealed_ranges().len(), 12000);
        eprintln!("dense markers {:?}", start.elapsed());
    }

    #[test]
    fn nested_concealment_is_ordered_and_preserves_utf8() {
        let source = "**a *東京* b** and [é](url)";
        let ed = Editor::new(source);
        let ranges = ed.concealed_ranges();
        assert!(ranges.windows(2).all(|w| w[0].end <= w[1].start));
        assert_eq!(
            ranges
                .iter()
                .map(|r| &source[r.clone()])
                .collect::<Vec<_>>(),
            ["**", "*", "*", "**", "[", "](url)"]
        );
        assert_eq!(ed.source(), source);
    }

    #[test]
    fn quoted_list_inherits_ink_and_maps_interleaved_markers() {
        let source = "> - **אב**\r\n> - *é*\r\n";
        let ed = Editor::new(source);
        let pres = ed.cache.with_cached(source, |c| {
            presentation::build_cached(&ed.edit, ed.mode, ed.theme(false), c, &[], None)
        });
        assert_eq!(pres.spans.len(), 2);
        assert_eq!(pres.replacements.len(), 2);
        let map = ed.display_map();
        let byte = source.find('é').unwrap();
        let displayed = "• אב\r\n• ".len();
        assert_eq!(map.model_to_display(byte), displayed);
        assert_eq!(map.model_to_display(source.len()), "• אב\r\n• é\r\n".len());
        assert_eq!(ed.revision(), 0);
    }

    #[test]
    fn list_wrap_offsets_are_local_and_do_not_change_source() {
        let source = "plain\r\n\r\n- top\r\n  + [X] café\r\n\r\n12. next\r\n";
        let ed = Editor::new(source);
        let build = |mode| {
            ed.cache.with_cached(source, |c| {
                presentation::build_cached(&ed.edit, mode, ed.theme(false), c, &[], None)
            })
        };
        let lines = build(Mode::Hybrid).layouts;
        assert_eq!(lines.len(), 6);
        assert!(lines[0].is_default() && lines[4].is_default());
        assert!(lines[2].wrap_x > 0.);
        assert!(lines[3].wrap_x > lines[2].wrap_x);
        assert!(lines[5].wrap_x > lines[2].wrap_x);
        assert!(build(Mode::Source).layouts.is_empty());
        let mut theme = ed.theme(false);
        theme.body.family = rune::Family::Mono;
        let mono = ed.cache.with_cached(source, |c| {
            presentation::build_cached(&ed.edit, Mode::Hybrid, theme, c, &[], None)
        });
        assert_eq!(mono.layouts[3].wrap_x, mono.layouts[5].wrap_x);
        assert_eq!(mono.layouts[3].wrap_x, 2. * mono.layouts[2].wrap_x);
        assert_eq!(ed.revision(), 0);
        assert_eq!(ed.source(), source);
    }

    #[test]
    fn task_display_and_edit_preserve_source_coordinates() {
        let source = "- café\n  + [X] **日**\n  * [ ] b\n";
        let mut ed = Editor::new(source);
        let pres = ed.cache.with_cached(source, |c| {
            presentation::build_cached(&ed.edit, ed.mode, ed.theme(false), c, &[], None)
        });
        assert_eq!(
            pres.replacements
                .iter()
                .map(|(_, s)| *s)
                .collect::<Vec<_>>(),
            ["•", "☑", "☐"]
        );
        let start = source.find("[X]").unwrap();
        let end = source.find('日').unwrap();
        let map = ed.display_map();
        assert_eq!(map.model_to_display(end), "• café\n  ☑ ".len());
        assert_eq!(ed.source(), source);
        assert!(ed.toggle_checkbox(start..start + 3));
        assert_eq!(ed.source(), source.replace("[X]", "[ ]"));
        assert!(ed.undo());
        assert_eq!(ed.source(), source);
    }

    #[test]
    fn contextual_concealment_hides_inactive_and_reveals_active() {
        let mut ed = Editor::new(
            "# Heading\n\nSee **café** and *日* and `code` and [link](url).\n\n> quote\n\n```rs\nlet x = 1;\n```\n",
        );
        assert_eq!(ed.mode(), Mode::Hybrid);
        // Unfocused: all concealable markers are concealed.
        let concealed = ed.concealed_ranges();
        let texts: Vec<_> = concealed.iter().map(|r| &ed.source()[r.clone()]).collect();
        assert!(texts.contains(&"# "), "{texts:?}");
        assert!(texts.contains(&"**"), "{texts:?}");
        assert!(texts.contains(&"*"), "{texts:?}");
        assert!(texts.contains(&"`"), "{texts:?}");
        assert!(texts.contains(&"["), "{texts:?}");
        assert!(texts.contains(&"](url)"), "{texts:?}");
        assert!(texts.contains(&"> "), "{texts:?}");
        assert!(texts.contains(&"```rs\n"), "{texts:?}");
        assert!(texts.contains(&"\n```"), "{texts:?}");

        // Source mode conceals nothing.
        ed.set_mode(Mode::Source);
        assert!(ed.concealed_ranges().is_empty());

        // Hybrid focused inside **café** reveals only **café**.
        ed.set_mode(Mode::Hybrid);
        ed.set_focused_for_test(true);
        let cafe = ed.source().find("café").unwrap();
        ed.set_caret(cafe);
        let active_concealed: Vec<_> = ed
            .concealed_ranges()
            .iter()
            .map(|r| &ed.source()[r.clone()])
            .collect();
        assert!(!active_concealed.contains(&"**"), "{active_concealed:?}");
        assert!(active_concealed.contains(&"# "), "{active_concealed:?}");
        assert!(active_concealed.contains(&"*"), "{active_concealed:?}");

        // Source-to-visual mapping reflects concealed bytes.
        let vis_cafe = ed.source_to_visual(cafe);
        assert!(vis_cafe < cafe);
        assert_eq!(ed.visual_to_source(vis_cafe), cafe);
    }

    #[test]
    fn search_reveals_overlapping_concealed_syntax() {
        let mut ed = Editor::new("See **café**.");
        assert_eq!(ed.concealed_ranges().len(), 2);
        ed.set_search_query("**");
        assert_eq!(ed.search().matches().len(), 2);
        // Both ** markers are overlapped by search matches, so they reveal.
        assert!(ed.concealed_ranges().is_empty());
    }

    #[test]
    fn parse_cache_reuses_exact_text_and_invalidates_on_edit() {
        let mut ed = Editor::new("**a**");
        ed.set_focused_for_test(true);
        let _ = ed.concealed_ranges();
        let first = ed.cache_elements_ptr().unwrap();
        ed.set_selection(1, 4);
        let _ = ed.concealed_ranges();
        assert_eq!(first, ed.cache_elements_ptr().unwrap());
        ed.insert("b");
        let _ = ed.concealed_ranges();
        assert_eq!(ed.source(), "*b*");
    }

    #[test]
    fn formatting_shortcuts_fire_only_when_focused_and_notify_host() {
        struct Host {
            editor: Editor,
            changes: usize,
        }
        let mut rt = Runtime::new(
            Host {
                editor: Editor::new("hello"),
                changes: 0,
            },
            |h, cx| {
                let t = Theme::new(cx.system_dark());
                h.editor
                    .view(|s: &mut Host| &mut s.editor, t)
                    .on_change(|s, _| s.changes += 1)
                    .build()
            },
            (500., 300.),
            Env::new(false, 1.),
        );
        rt.frame(0.);

        let primary = if cfg!(target_os = "macos") {
            Mods::CMD
        } else {
            Mods::CMD | Mods::CTRL
        };
        // Unfocused Ctrl+B / Cmd+B does nothing.
        rt.key(KeyEvent {
            key: Key::Command('b'),
            mods: primary,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "hello");
        assert_eq!(rt.state.changes, 0);

        // Focus editor, select "hello", press Ctrl+B / Cmd+B.
        rt.update(|s, tx| {
            s.editor.focus(tx);
            s.editor.set_selection(0, 5);
        });
        rt.frame(1. / 60.);
        rt.key(KeyEvent {
            key: Key::Command('b'),
            mods: primary,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "**hello**");
        assert_eq!(rt.state.changes, 1);

        // Undo reverts in a single logical step.
        rt.key(KeyEvent {
            key: Key::Command('z'),
            mods: primary,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "hello");
        assert_eq!(rt.state.changes, 2);
    }

    #[test]
    fn transient_list_dash_suppresses_premature_setext_heading_without_changing_commonmark() {
        let has_h2_span = |ed: &Editor| {
            let t = Theme::new(false);
            let transient = ed.active_transient_list_dash();
            ed.cache.with_cached(ed.source(), |cached| {
                presentation::build_cached(
                    &ed.edit,
                    ed.mode,
                    t,
                    cached,
                    ed.search.matches(),
                    transient,
                )
                .spans
                .iter()
                .any(|s| s.size == Some(Theme::HEADING[1]))
            })
        };
        let parsed_has_h2 = |ed: &Editor| {
            ed.with_document(|d| d.elements().iter().any(|e| e.kind == Kind::Heading(2)))
        };

        // 1. Existing documents with single-dash, multiline, or multi-dash Setext headings
        //    ALWAYS render as H2, even when focused with caret at the end of the underline.
        for existing in [
            "Existing heading\n-",
            "Line one\nLine two\n-",
            "Existing heading\n---",
        ] {
            let mut ed = Editor::new(existing);
            ed.set_focused_for_test(true);
            ed.set_caret(existing.len());
            assert!(parsed_has_h2(&ed), "{existing:?}");
            assert!(
                has_h2_span(&ed),
                "existing Setext heading must render as H2: {existing:?}"
            );
        }

        // 2. Interactive typing sequence in Rune Runtime:
        //    "Testing phrase\n-" and "Testing phrase\n- " suppress H2 in Live Preview,
        //    while CommonMark parsing stays Heading(2), and completing "item" yields a list.
        struct Host {
            editor: Editor,
        }
        let mut rt = Runtime::new(
            Host {
                editor: Editor::new("Testing phrase\n"),
            },
            |h, cx| {
                let t = Theme::new(cx.system_dark());
                h.editor.view(|s: &mut Host| &mut s.editor, t).build()
            },
            (500., 300.),
            Env::new(false, 1.),
        );
        rt.frame(0.);
        rt.update(|s, tx| {
            s.editor.focus(tx);
            s.editor.set_caret("Testing phrase\n".len());
        });
        rt.frame(1. / 60.);

        // Type '-' -> CommonMark sees H2, Live Preview suppresses premature H2 styling.
        rt.key(KeyEvent {
            key: Key::Text("-".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "Testing phrase\n-");
        assert!(parsed_has_h2(&rt.state.editor));
        assert!(!has_h2_span(&rt.state.editor));
        assert!(rt.state.editor.concealed_ranges().is_empty());

        // Type ' ' -> still Setext H2 in CommonMark §4.3, still suppressed while completing list.
        rt.key(KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "Testing phrase\n- ");
        assert!(parsed_has_h2(&rt.state.editor));
        assert!(!has_h2_span(&rt.state.editor));

        // Raw Markdown mode shows full CommonMark H2 immediately without mutating bytes.
        rt.state.editor.set_mode(Mode::Source);
        assert!(has_h2_span(&rt.state.editor));
        rt.state.editor.set_mode(Mode::Hybrid);
        assert!(!has_h2_span(&rt.state.editor));

        // Completing "- item" turns cleanly into a normal list without source rewrites.
        for ch in ["i", "t", "e", "m"] {
            rt.key(KeyEvent {
                key: Key::Text(ch.into()),
                mods: Mods::NONE,
            });
            rt.frame(1. / 60.);
        }
        assert_eq!(rt.state.editor.source(), "Testing phrase\n- item");
        assert!(!parsed_has_h2(&rt.state.editor));
        assert!(
            rt.state
                .editor
                .with_document(|d| d.elements().iter().any(|e| e.kind == Kind::Item))
        );

        // 3. Typing a second '-' ("--") immediately renders as an intentional Setext H2.
        rt.state
            .editor
            .replace_document("Testing phrase\n", HistoryMode::Reset);
        rt.state.editor.set_caret("Testing phrase\n".len());
        rt.frame(1. / 60.);
        rt.key(KeyEvent {
            key: Key::Text("-".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert!(!has_h2_span(&rt.state.editor));
        rt.key(KeyEvent {
            key: Key::Text("-".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "Testing phrase\n--");
        assert!(has_h2_span(&rt.state.editor));

        // 4. Pressing Enter after single '-' makes it an intentional single-dash Setext H2.
        rt.state
            .editor
            .replace_document("Testing phrase\n", HistoryMode::Reset);
        rt.state.editor.set_caret("Testing phrase\n".len());
        rt.frame(1. / 60.);
        rt.key(KeyEvent {
            key: Key::Text("-".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert!(!has_h2_span(&rt.state.editor));
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "Testing phrase\n-\n");
        assert!(has_h2_span(&rt.state.editor));

        // 5. Moving caret away or losing focus restores Setext H2 and keeps it on return.
        rt.state
            .editor
            .replace_document("Testing phrase\n", HistoryMode::Reset);
        rt.state.editor.set_caret("Testing phrase\n".len());
        rt.frame(1. / 60.);
        rt.key(KeyEvent {
            key: Key::Text("-".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert!(!has_h2_span(&rt.state.editor));
        rt.key(KeyEvent {
            key: Key::Left,
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert!(has_h2_span(&rt.state.editor));
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert!(has_h2_span(&rt.state.editor));

        // 6. Focus loss clears transient suppression.
        rt.state
            .editor
            .replace_document("Testing phrase\n", HistoryMode::Reset);
        rt.state.editor.set_caret("Testing phrase\n".len());
        rt.frame(1. / 60.);
        rt.key(KeyEvent {
            key: Key::Text("-".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert!(!has_h2_span(&rt.state.editor));
        rt.update(|s, tx| {
            s.editor.blur();
            tx.blur();
        });
        rt.frame(1. / 60.);
        assert!(has_h2_span(&rt.state.editor));

        // 7. Undo reverts cleanly to paragraph; redo preserves CommonMark H2.
        rt.update(|s, tx| {
            s.editor.focus(tx);
            s.editor
                .replace_document("Testing phrase\n", HistoryMode::Reset);
            s.editor.set_caret("Testing phrase\n".len());
        });
        rt.frame(1. / 60.);
        rt.key(KeyEvent {
            key: Key::Text("-".into()),
            mods: Mods::NONE,
        });
        rt.frame(1. / 60.);
        assert!(!has_h2_span(&rt.state.editor));
        let primary = if cfg!(target_os = "macos") {
            Mods::CMD
        } else {
            Mods::CMD | Mods::CTRL
        };
        rt.key(KeyEvent {
            key: Key::Command('z'),
            mods: primary,
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "Testing phrase\n");
        assert!(!parsed_has_h2(&rt.state.editor));
        rt.key(KeyEvent {
            key: Key::Command('z'),
            mods: Mods {
                shift: true,
                ..primary
            },
        });
        rt.frame(1. / 60.);
        assert_eq!(rt.state.editor.source(), "Testing phrase\n-");
        assert!(parsed_has_h2(&rt.state.editor));
        assert!(has_h2_span(&rt.state.editor));
    }

    #[test]
    #[ignore = "optimized workload study"]
    fn profile_workloads() {
        use std::time::Instant;
        for size in [10240, 102400, 1048576] {
            let source = super::workload::workload(size);
            let ed = Editor::new(source);
            let start = Instant::now();
            let doc = Document::parse(ed.source());
            let parse = start.elapsed();
            let start = Instant::now();
            let pres = presentation::build(&ed.edit, Mode::Hybrid, Theme::new(false), &doc, &[]);
            let build = start.elapsed();
            std::hint::black_box(ed.concealed_ranges());
            let start = Instant::now();
            for _ in 0..5 {
                std::hint::black_box(ed.cache.with_doc(ed.source(), |d| {
                    presentation::build(&ed.edit, Mode::Hybrid, Theme::new(false), d, &[])
                }));
            }
            eprintln!(
                "{} bytes {} spans {} concealed parse {parse:?} build {build:?} repeat {:?}",
                ed.source().len(),
                pres.spans.len(),
                pres.concealed.len(),
                start.elapsed() / 5
            );
        }
    }
}
