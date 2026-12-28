use super::view::view;
use super::*;
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use runic_edit::{Mode, Theme, search};

fn app_with_source(source: &str) -> App {
    let mut app = App::default();
    if !source.is_empty() {
        let doc = app.active_doc_mut().unwrap();
        doc.editor.replace_document(source, HistoryMode::Reset);
        doc.pristine_initial = false;
    }
    app
}

fn runtime(source: &str) -> Runtime<App> {
    let mut rt = Runtime::new(
        app_with_source(source),
        view,
        (500.0, 320.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn ed(rt: &Runtime<App>) -> &Editor {
    &rt.state.active_doc().expect("active doc").editor
}

fn active_doc(rt: &Runtime<App>) -> &Document {
    &rt.state.active_doc().expect("active doc").doc
}

fn press_key_mods(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(1.0 / 60.0);
}

fn click_key(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("missing element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

fn press(rt: &mut Runtime<App>, key: Key, shift: bool) {
    rt.key(KeyEvent {
        key,
        mods: Mods {
            shift,
            ..Mods::default()
        },
    });
    rt.frame(1.0 / 60.0);
}

fn click(rt: &mut Runtime<App>) {
    let (x, y) = rt.find("page").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!(ed(rt).is_focused());
}

fn shortcut(rt: &mut Runtime<App>, letter: char, shift: bool) {
    rt.key(KeyEvent {
        key: Key::Command(letter),
        mods: Mods {
            ctrl: !cfg!(target_os = "macos"),
            cmd: true,
            shift,
            ..Mods::NONE
        },
    });
    rt.frame(1.0 / 60.0);
}

fn canonical_temp_dir() -> PathBuf {
    std::fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir())
}

#[test]
fn hybrid_conceals_inactive_and_preserves_authoritative_source() {
    let source = "See **café**.";
    let mut rt = runtime(source);
    let visible = |rt: &Runtime<App>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("editor"))
            .unwrap()
            .text
            .unwrap()
    };
    // Inactive in Hybrid: bold delimiters are genuinely concealed from layout.
    assert_eq!(visible(&rt), "See café.");
    assert_eq!(ed(&rt).source(), source);

    // Focusing at caret 0 keeps **café** inactive and concealed.
    click(&mut rt);
    rt.update(|s, _| s.active_editor_mut().set_caret(0));
    rt.frame(1. / 60.);
    assert_eq!(visible(&rt), "See café.");
    assert_eq!(ed(&rt).source(), source);

    // Moving caret inside **café** reveals its syntax.
    rt.update(|s, _| {
        s.active_editor_mut()
            .set_caret(source.find("café").unwrap())
    });
    rt.frame(1. / 60.);
    assert_eq!(visible(&rt), source);
    assert_eq!(ed(&rt).source(), source);
}

#[test]
fn navigation_and_selection_use_utf8_boundaries() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("é".into()), false);
    press(&mut rt, Key::Enter, false);
    press(&mut rt, Key::Text("東京".into()), false);
    assert_eq!(ed(&rt).source(), "é\n東京");
    press(&mut rt, Key::Left, false);
    assert_eq!(ed(&rt).selection().focus, "é\n東".len());
    press(&mut rt, Key::Left, true);
    assert_eq!(ed(&rt).selected_text(), "東");
    press(&mut rt, Key::Text("北".into()), false);
    assert_eq!(ed(&rt).source(), "é\n北京");
    press(&mut rt, Key::Up, false);
    assert!(ed(&rt).selection().focus <= "é".len());
}

#[test]
fn wheel_scrolls_the_document() {
    let mut rt = runtime(&"line\n".repeat(40));
    assert_eq!(rt.scroll_offset_f64("page").unwrap().1, 0.0);
    rt.wheel(150.0, 120.0, -100.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.scroll_offset_f64("page").unwrap().1 > 0.0);
}

#[test]
fn shortcuts_round_trip_raw_multiline_source() {
    let source = "  **café**  \r\n\t東京\n[[raw]] \n- [X] 保持\n+ café";
    let mut rt = runtime(source);
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    click(&mut rt);
    shortcut(&mut rt, 'a', false);
    assert_eq!(ed(&rt).selected_text(), source);
    shortcut(&mut rt, 'c', false);
    assert_eq!(clipboard.text().as_deref().unwrap(), source);
    assert_eq!(ed(&rt).source(), source);
    shortcut(&mut rt, 'x', false);
    assert_eq!(ed(&rt).source(), "");
    assert_eq!(clipboard.text().as_deref().unwrap(), source);
    shortcut(&mut rt, 'v', false);
    // Rune delivers the queued paste on the next frame.
    rt.frame(1.0 / 60.0);
    assert_eq!(ed(&rt).source(), source);
    assert_eq!(ed(&rt).selection().range(), (source.len(), source.len()));
    shortcut(&mut rt, 'z', false);
    assert!(ed(&rt).is_empty());
    shortcut(&mut rt, 'z', true);
    assert_eq!(ed(&rt).source(), source);
    rt.update(|s, _| {
        s.active_editor_mut()
            .set_caret(source.find('\n').unwrap() + 1)
    });
    press(&mut rt, Key::Backspace, false);
    assert_eq!(ed(&rt).source(), source.replacen("\r\n", "", 1));
}

#[test]
fn multiline_replacement_history_restores_selection_and_caret() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("A **é**\n東京".into()), false);
    // In Hybrid mode, **é** is concealed while the caret is on line 2, so stepping
    // backward with Shift+Left enters and reveals **é** in 6 presses (京, 東, \n, é, *, *).
    for _ in 0..6 {
        press(&mut rt, Key::Left, true);
    }
    assert_eq!(ed(&rt).selected_text(), "**é**\n東京");
    let before = ed(&rt).selection();
    press(&mut rt, Key::Text("*new*".into()), false);
    assert_eq!(ed(&rt).source(), "A *new*");
    assert_eq!(ed(&rt).selection().range(), (7, 7));
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "A **é**\n東京");
    assert_eq!(ed(&rt).selection(), before);
    shortcut(&mut rt, 'z', true);
    assert_eq!(ed(&rt).source(), "A *new*");
    assert_eq!(ed(&rt).selection().range(), (7, 7));
}

#[test]
fn navigation_and_deletion_respect_clusters() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("é👩🏽‍💻🇧🇷".into()), false);
    press(&mut rt, Key::Left, true);
    assert_eq!(ed(&rt).selected_text(), "🇧🇷");
    press(&mut rt, Key::Delete, false);
    press(&mut rt, Key::Backspace, false);
    assert_eq!(ed(&rt).source(), "é");
    press(&mut rt, Key::Left, false);
    assert_eq!(ed(&rt).selection().focus, 0);
    press(&mut rt, Key::Delete, false);
    assert_eq!(ed(&rt).source(), "");
    press(&mut rt, Key::Text("é".into()), false);
    press(&mut rt, Key::Backspace, false);
    assert_eq!(ed(&rt).source(), "e");
}

#[test]
fn ime_preedit_is_transient_and_commit_is_undoable() {
    use rune::Ime;
    let mut rt = runtime("**x**");
    click(&mut rt);
    rt.update(|s, _| s.active_editor_mut().set_selection(2, 3));
    rt.frame(1.0 / 60.0);
    rt.ime(Ime::Preedit("に".into(), Some((3, 3)), vec![]));
    rt.frame(1.0 / 60.0);
    assert_eq!(ed(&rt).source(), "**x**");
    assert!(ed(&rt).is_composing());
    rt.ime(Ime::Commit("日".into()));
    rt.frame(1.0 / 60.0);
    assert!(!ed(&rt).is_composing());
    assert_eq!(ed(&rt).source(), "**日**");
    assert_eq!(ed(&rt).selection().range(), (5, 5));
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "**x**");
}

#[test]
fn caret_follows_typing_and_vertical_movement() {
    let mut rt = runtime("");
    click(&mut rt);
    for i in 0..24 {
        if i < 12 {
            press(&mut rt, Key::Text("line\n".into()), false);
        } else {
            press(&mut rt, Key::Up, false);
        }
        let tree = rt.elements();
        let find = |key: &str| tree.iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
        let caret = find("editor").caret.unwrap();
        let page = find("page").rect;
        assert!(
            caret[1] >= page[1] - 0.01 && caret[1] + caret[3] <= page[1] + page[3] + 0.01,
            "step {i}: {caret:?} outside {page:?}"
        );
    }
    assert_eq!(ed(&rt).selection().focus, 0);
}

#[test]
fn typing_in_a_long_document_keeps_the_suffix() {
    let source = "# Heading\n\nA **bold** word and `code`.\n\n".repeat(250);
    let mut rt = runtime(&source);
    click(&mut rt);
    let middle = source.len() / 2;
    rt.update(|s, _| s.active_editor_mut().set_caret(middle));
    rt.frame(1.0 / 60.0);
    let start = std::time::Instant::now();
    for c in "*東京*".chars() {
        press(&mut rt, Key::Text(c.to_string()), false);
    }
    eprintln!(
        "four edits and frames in {} bytes: {:?}",
        source.len(),
        start.elapsed()
    );
    assert_eq!(ed(&rt).selection().focus, middle + "*東京*".len());
    let start = std::time::Instant::now();
    for _ in 0..4 {
        press(&mut rt, Key::Left, false);
    }
    eprintln!("four left arrows and frames: {:?}", start.elapsed());
    assert_eq!(ed(&rt).selection().focus, middle);
    let mut expected = source;
    expected.insert_str(middle, "*東京*");
    assert_eq!(ed(&rt).source(), expected);
}

#[test]
fn paste_replaces_only_the_selected_bytes() {
    for pasted in ["**new**\n東京", "**new**\r\n東京", "a\rb"] {
        let mut rt = runtime("é\r\nold\t ");
        click(&mut rt);
        let start = "é\r\n".len();
        rt.update(|s, _| s.active_editor_mut().set_selection(start, start + 3));
        rt.paste(pasted);
        rt.frame(1.0 / 60.0);
        assert_eq!(ed(&rt).source(), format!("é\r\n{pasted}\t "));
        assert_eq!(ed(&rt).selection().focus, start + pasted.len());
        shortcut(&mut rt, 'z', false);
        assert_eq!(ed(&rt).source(), "é\r\nold\t ");
        assert_eq!(ed(&rt).selected_text(), "old");
    }
}

fn choose(rt: &mut Runtime<App>, mode: Mode) {
    let (x, y) = rt
        .find(if mode == Mode::Source {
            "source"
        } else {
            "hybrid"
        })
        .unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1. / 60.);
    rt.frame(1. / 60.);
    assert_eq!(ed(rt).mode(), mode);
    assert!(ed(rt).is_focused());
}

#[test]
fn switching_modes_preserves_selection_and_history() {
    let source = "# Title\n**café** and `東京`";
    let mut rt = runtime(source);
    click(&mut rt);
    rt.update(|s, _| s.active_editor_mut().set_selection(source.len(), 2));
    rt.frame(1. / 60.);
    choose(&mut rt, Mode::Source);
    let sel = ed(&rt).selection();
    assert_eq!((sel.anchor, sel.focus), (source.len(), 2));
    press(&mut rt, Key::Text("é".into()), false);
    assert_eq!(ed(&rt).source(), "# é");
    choose(&mut rt, Mode::Hybrid);
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), source);
    assert_eq!(ed(&rt).selected_text(), &source[2..]);
    choose(&mut rt, Mode::Source);
    shortcut(&mut rt, 'z', true);
    assert_eq!(ed(&rt).source(), "# é");
}

fn point(rt: &mut Runtime<App>, byte: usize) -> (f32, f32) {
    rt.update(|s, _| s.active_editor_mut().set_caret(byte));
    rt.frame(1. / 60.);
    let rect = rt
        .elements()
        .iter()
        .find(|e| e.key.as_deref() == Some("editor"))
        .unwrap()
        .caret
        .unwrap();
    (rect[0] + 0.5, rect[1] + rect[3] / 2.)
}

#[test]
fn pointer_round_trips_across_heading_nested_markup_and_wrap() {
    let source = "# Big **café**\nA sentence long enough to wrap around the edge and reach **a *東京* end**.";
    let mut rt = runtime(source);
    click(&mut rt);
    // In Source mode, every marker is static and pointer drags round-trip directly.
    choose(&mut rt, Mode::Source);
    let start = source.find("café").unwrap();
    let end = source.find('京').unwrap();
    let (x, y) = point(&mut rt, start);
    let (u, v) = point(&mut rt, end);
    assert!(v - y > Theme::GUTTER);
    rt.pointer_down(x, y);
    rt.frame(1. / 60.);
    assert_eq!(ed(&rt).selection().focus, start);
    rt.pointer_move(u, v);
    rt.frame(1. / 60.);
    rt.pointer_up(u, v);
    rt.frame(1. / 60.);
    assert_eq!(ed(&rt).selected_text(), &source[start..end]);
    assert_eq!(point(&mut rt, end), (u, v));
}

#[test]
fn arrows_walk_every_marker_in_source_and_reveal_in_hybrid() {
    let mut rt = runtime("a**é👩🏽‍💻**!");
    click(&mut rt);

    // Source mode: every marker byte and grapheme is visited sequentially.
    choose(&mut rt, Mode::Source);
    rt.update(|s, _| s.active_editor_mut().set_caret(0));
    rt.frame(1. / 60.);
    for byte in [1, 2, 3, 6, 21, 22, 23, 24] {
        press(&mut rt, Key::Right, false);
        assert_eq!(ed(&rt).selection().focus, byte);
    }
    for byte in [23, 22, 21, 6, 3, 2, 1, 0] {
        press(&mut rt, Key::Left, true);
        assert_eq!(ed(&rt).selection().focus, byte);
    }
    assert_eq!(ed(&rt).selected_text(), ed(&rt).source());

    // Hybrid mode: inactive opening delimiters collapse visually on entry to byte 3
    // (revealing the bold span), after which every marker byte is reachable via arrows.
    choose(&mut rt, Mode::Hybrid);
    rt.update(|s, _| s.active_editor_mut().set_caret(0));
    rt.frame(1. / 60.);
    press(&mut rt, Key::Right, false);
    assert_eq!(ed(&rt).selection().focus, 3);
    // Now revealed: stepping Left visits every opening delimiter byte (2, 1, 0).
    for byte in [2, 1, 0] {
        press(&mut rt, Key::Left, false);
        assert_eq!(ed(&rt).selection().focus, byte);
    }
}

#[test]
fn switching_modes_keeps_a_distant_caret_in_view() {
    let source = "# Heading\nBody\n".repeat(45);
    let mut rt = runtime(&source);
    click(&mut rt);
    point(&mut rt, source.len());
    press(&mut rt, Key::Left, false);
    for mode in [Mode::Source, Mode::Hybrid] {
        choose(&mut rt, mode);
        assert_eq!(ed(&rt).selection().focus, source.len() - 1);
        let tree = rt.elements();
        let find = |key: &str| tree.iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
        let page = find("page").rect;
        let caret = find("editor").caret.unwrap();
        assert!(
            caret[1] >= page[1] - 0.5 && caret[1] + caret[3] <= page[1] + page[3] + 0.5,
            "{mode:?}: {caret:?} outside {page:?}"
        );
    }
}

#[test]
fn find_tracks_delimiters_and_preserves_history() {
    let source = format!("**One**\n{}**one**", "line\n".repeat(80));
    let mut rt = runtime(&source);
    rt.frame(0.);
    assert!(ed(&rt).is_focused());
    rt.update(|s, _| s.active_editor_mut().set_caret(source.len()));
    rt.frame(0.);
    press(&mut rt, Key::Text("!".into()), false);
    shortcut(&mut rt, 'f', false);
    assert!(ed(&rt).search().is_query_focused());
    press(&mut rt, Key::Text("**one**".into()), false);
    assert_eq!(ed(&rt).search().matches().len(), 2);
    press(&mut rt, Key::Enter, false);
    rt.frame(0.);
    assert_eq!(ed(&rt).search().current_index(), Some(1));
    assert!(rt.scroll_offset_f64("page").unwrap().1 > 100.);
    shortcut(&mut rt, 'g', false);
    assert_eq!(ed(&rt).search().current_index(), Some(0));
    press(&mut rt, Key::Function(3), true);
    assert_eq!(ed(&rt).search().current_index(), Some(1));
    // Alt+C toggles case sensitivity (Ctrl+I is now ToggleItalic).
    rt.key(KeyEvent {
        key: Key::Text("c".into()),
        mods: Mods::ALT,
    });
    rt.frame(1. / 60.);
    assert_eq!(ed(&rt).search().matches().len(), 1);
    shortcut(&mut rt, 'e', false);
    assert_eq!(ed(&rt).mode(), Mode::Source);
    press(&mut rt, Key::Escape, false);
    assert!(!ed(&rt).search().is_open());
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).source(), format!("{source}!"));
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), source);
}

#[test]
fn formatting_commands_update_dirty_and_recovery_while_presentation_does_not() {
    let dir = isolated("format-dirty");
    let state = dir.join("drafts");
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    rt.state.recovery.init(state.clone()).unwrap();
    rt.frame(0.);

    // Presentation-only mode and theme switches must not dirty or schedule recovery.
    shortcut(&mut rt, 'e', false);
    shortcut(&mut rt, 'k', true);
    shortcut(&mut rt, 'l', true);
    assert!(!rt.state.active_dirty());
    assert!(rt.state.recovery.next_due().is_none());

    // Type text, save baseline, then apply formatting commands via shortcuts.
    let file = dir.join("note.md");
    press(&mut rt, Key::Text("hello".into()), false);
    let active_id = rt.state.active.unwrap();
    rt.state.save_doc_to(active_id, file.clone());
    assert!(!rt.state.active_dirty());
    assert!(rt.state.recovery.next_due().is_none());

    let saved_revision = ed(&rt).revision();
    shortcut(&mut rt, 'a', false);
    rt.paste("hello");
    rt.frame(0.);
    assert_eq!(ed(&rt).revision(), saved_revision);
    assert!(!rt.state.active_dirty());
    assert!(rt.state.recovery.next_due().is_none());

    // Select "hello" and press Ctrl+B -> dirty + recovery scheduled.
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, 'b', false);
    assert_eq!(ed(&rt).source(), "**hello**");
    assert!(rt.state.active_dirty());
    assert!(rt.state.recovery.next_due().is_some());

    // Ctrl+I nests italic inside bold.
    shortcut(&mut rt, 'i', false);
    assert_eq!(ed(&rt).source(), "***hello***");

    // Ctrl+1 promotes line to H1.
    shortcut(&mut rt, '1', false);
    assert_eq!(ed(&rt).source(), "# ***hello***");

    // Undo three logical steps returns to clean saved baseline and clears recovery.
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "***hello***");
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "**hello**");
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "hello");
    assert!(!rt.state.active_dirty());

    // Verify no-op formatting (whitespace-only selection) does not dirty or schedule recovery.
    rt.state
        .active_editor_mut()
        .replace_document("   ", HistoryMode::Reset);
    let active_id = rt.state.active.unwrap();
    rt.state.save_doc_to(active_id, file.clone());
    assert!(!rt.state.active_dirty());
    assert!(rt.state.recovery.next_due().is_none());
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, 'i', false);
    assert_eq!(ed(&rt).source(), "   ");
    assert!(!rt.state.active_dirty());
    assert!(rt.state.recovery.next_due().is_none());

    // Verify user-facing mode labels are "Live Preview" and "Markdown".
    let tree = rt.elements();
    let hybrid_btn = tree
        .iter()
        .find(|e| e.key.as_deref() == Some("hybrid"))
        .unwrap();
    let source_btn = tree
        .iter()
        .find(|e| e.key.as_deref() == Some("source"))
        .unwrap();
    assert_eq!(hybrid_btn.label.as_deref(), Some("Live Preview"));
    assert_eq!(source_btn.label.as_deref(), Some("Markdown"));

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn file_shortcuts_and_confirmation() {
    let mut rt = runtime("");
    rt.frame(0.);
    press(&mut rt, Key::Text("draft".into()), false);
    assert!(rt.state.active_dirty());
    // Ctrl+W on a dirty tab prompts CloseTab; Esc cancels and keeps edits.
    shortcut(&mut rt, 'w', false);
    assert!(matches!(rt.state.pending, Some(Action::CloseTab(_))));
    press(&mut rt, Key::Escape, false);
    assert_eq!(ed(&rt).source(), "draft");
    // Ctrl+Q with a dirty tab prompts Quit; Esc cancels.
    shortcut(&mut rt, 'q', false);
    assert!(matches!(rt.state.pending, Some(Action::Quit)));
    press(&mut rt, Key::Escape, false);
    shortcut(&mut rt, 's', true);
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(0.);
    assert!(rt.state.active_dirty());
    // Ctrl+O opens a file in a new tab without discarding the dirty tab.
    shortcut(&mut rt, 'o', false);
    rt.resolve_file_dialog(Some("../../scripts/carriage.md".into()))
        .unwrap();
    rt.frame(0.);
    assert_eq!(rt.state.docs.len(), 2);
    assert_eq!(
        ed(&rt).source(),
        include_str!("../../../scripts/carriage.md")
    );
    assert!(!rt.state.active_dirty());
    assert!(rt.state.any_dirty());
    // Ctrl+N opens a new untitled tab with fresh history.
    shortcut(&mut rt, 'n', false);
    assert_eq!(rt.state.docs.len(), 3);
    assert!(ed(&rt).is_empty());
    assert!(ed(&rt).is_focused());
    shortcut(&mut rt, 'z', false);
    assert!(ed(&rt).is_empty());
}

#[test]
fn save_and_external_conflict_keep_the_live_buffer() {
    use std::fs;
    let dir = canonical_temp_dir().join(format!("runic-flow-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("draft.md");
    let mut rt = runtime("");
    rt.frame(0.);
    rt.paste("**test**\r\né");
    rt.frame(0.);
    shortcut(&mut rt, 's', false);
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(0.);
    assert!(!rt.state.active_dirty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "**test**\r\né");
    press(&mut rt, Key::Text("!".into()), false);
    assert!(rt.state.active_dirty());
    shortcut(&mut rt, 'z', false);
    assert!(!rt.state.active_dirty());
    shortcut(&mut rt, 'z', true);
    fs::write(&path, "external").unwrap();
    shortcut(&mut rt, 's', false);
    assert_eq!(fs::read_to_string(&path).unwrap(), "external");
    assert_eq!(ed(&rt).source(), "**test**\r\né!");
    assert!(rt.state.active_dirty() && rt.state.error.is_some());
    shortcut(&mut rt, 's', true);
    let copy = dir.join("copy.md");
    rt.resolve_file_dialog(Some(copy.clone())).unwrap();
    rt.frame(0.);
    assert_eq!(fs::read_to_string(copy).unwrap(), ed(&rt).source());
    assert!(!rt.state.active_dirty() && rt.state.error.is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn search_refreshes_after_raw_paste() {
    let mut rt = runtime("**x**");
    rt.frame(0.);
    shortcut(&mut rt, 'f', false);
    press(&mut rt, Key::Text("**".into()), false);
    click(&mut rt);
    shortcut(&mut rt, 'a', false);
    rt.paste("other\r\n");
    rt.frame(0.);
    assert!(ed(&rt).search().matches().is_empty());
    shortcut(&mut rt, 'k', true);
    assert_eq!(rt.state.dark, Some(true));
    shortcut(&mut rt, 'l', true);
    assert_eq!(rt.state.dark, Some(false));
}

#[path = "../../runic-edit/src/workload.rs"]
mod workload;

#[test]
#[ignore = "optimized workload study"]
fn profile_workloads() {
    use std::time::Instant;
    for size in [10240, 102400, 1048576] {
        let source = workload::workload(size);
        let start = Instant::now();
        let mut rt = runtime(&source);
        rt.frame(0.);
        eprintln!("bytes {} mount {:?}", source.len(), start.elapsed());
        let mid = source.floor_char_boundary(source.len() / 2);
        rt.update(|s, _| s.active_editor_mut().set_caret(mid));
        rt.frame(0.);
        let start = Instant::now();
        press(&mut rt, Key::Text("!".into()), false);
        let edit = start.elapsed();
        let start = Instant::now();
        for _ in 0..3 {
            press(&mut rt, Key::Left, false);
        }
        let nav = start.elapsed() / 3;
        assert_eq!(ed(&rt).source().len(), source.len() + 1);
        let start = Instant::now();
        let hits = search::matches(&source, "HIT", false);
        eprintln!(
            "edit {edit:?} nav {nav:?} search {:?} hits {}",
            start.elapsed(),
            hits.len()
        );
        assert_eq!(hits.len(), source.matches("hit").count());
    }
}

fn isolated(label: &str) -> PathBuf {
    let dir = canonical_temp_dir().join(format!("runic-{label}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn recovery_is_private_isolated_and_rejects_damage() {
    use std::{fs, os::unix::fs::MetadataExt};
    let dir = isolated("isolation");
    let state = dir.join("state");
    let open = || {
        let mut r = recovery::Recovery::default();
        r.init(state.clone()).unwrap();
        r
    };
    let mut a = open();
    a.write(DocId(1), &Document::default(), "a").unwrap();
    a.write(DocId(1), &Document::default(), "latest").unwrap();
    let mut b = open();
    assert!(!b.has_offers());
    b.write(DocId(1), &Document::default(), "b").unwrap();
    let paths = || {
        fs::read_dir(&state)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect::<Vec<_>>()
    };
    assert_eq!(paths().len(), 2);
    assert_eq!(state.metadata().unwrap().mode() & 0o777, 0o700);
    for path in paths() {
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
    }
    drop(a);
    let mut c = open();
    assert!(!open().has_offers());
    let (doc, text) = c.accept_first(DocId(1)).unwrap();
    assert!(doc.path.is_none());
    assert_eq!(text, "latest");
    c.clear(DocId(1)).unwrap();
    drop(b);
    let mut d = open();
    assert_eq!(d.current_offer().unwrap().text, "b");
    d.reject_first().unwrap();
    assert!(paths().is_empty());
    d.write(DocId(1), &Document::default(), "corrupt me")
        .unwrap();
    drop(d);
    let path = paths().pop().unwrap();
    let mut bytes = fs::read(&path).unwrap();
    bytes[10] ^= 1;
    for data in [&bytes[..], &bytes[..3]] {
        fs::write(&path, data).unwrap();
        let mut r = recovery::Recovery::default();
        assert!(r.init(state.clone()).is_err());
        assert!(!r.has_offers() && path.exists());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn timed_checkpoint_restores_original_stamp_and_protects_external_edits() {
    use std::fs;
    let dir = isolated("restart");
    let file = dir.join("base.md");
    fs::write(&file, "base").unwrap();
    let state = dir.join("drafts");
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    rt.state.recovery.init(state.clone()).unwrap();
    rt.update(|s, tx| {
        s.open_file(file.clone(), Some(tx));
    });
    rt.frame(0.);
    rt.paste("日\r\n");
    rt.frame(0.);
    assert!(rt.state.recovery.next_due().is_some());
    let empty = || fs::read_dir(&state).unwrap().next().is_none();
    rt.frame(0.3);
    assert!(empty());
    rt.frame(0.5);
    assert!(!empty());
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "base");
    assert!(empty());
    shortcut(&mut rt, 'z', true);
    rt.frame(1.);
    assert!(!empty());
    drop(rt);
    fs::write(&file, "someone else").unwrap();
    let mut rt = runtime("");
    rt.state.recovery.init(state.clone()).unwrap();
    rt.frame(0.);
    shortcut(&mut rt, 'r', false);
    assert_eq!(active_doc(&rt).saved, "base");
    assert_eq!(ed(&rt).source(), "日\r\nbase");
    assert!(rt.state.active_dirty() && rt.state.error.is_some());
    shortcut(&mut rt, 's', false);
    assert_eq!(fs::read_to_string(&file).unwrap(), "someone else");
    assert!(!empty());
    let active_id = rt.state.active.unwrap();
    rt.state.save_doc_to(active_id, dir.join("safe.md"));
    assert!(!rt.state.active_dirty() && empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dialog_failure_cancel_and_stale_save_protection() {
    let mut rt = runtime("");
    rt.frame(0.);
    shortcut(&mut rt, 'f', false);
    shortcut(&mut rt, 'o', false);
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(0.);
    assert!(ed(&rt).is_focused());
    shortcut(&mut rt, 's', true);
    shortcut(&mut rt, 'n', false);
    assert!(ed(&rt).search().is_open());
    rt.refuse_offscreen_dialogs();
    rt.frame(0.);
    assert!(!rt.state.picking && ed(&rt).is_focused());
    assert!(rt.state.error.is_some());
}

#[test]
fn composition_is_transient_and_discard_cancels_pending_writes() {
    use rune::Ime;
    let dir = isolated("compose");
    let state = dir.join("drafts");
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    rt.state.recovery.init(state.clone()).unwrap();
    rt.frame(0.);
    let empty = || std::fs::read_dir(&state).unwrap().next().is_none();
    rt.ime(Ime::Preedit("に".into(), Some((3, 3)), vec![]));
    rt.frame(1.);
    assert!(empty());
    rt.ime(Ime::Commit("日".into()));
    rt.frame(0.);
    assert_eq!(ed(&rt).source(), "日");
    assert!(rt.state.recovery.next_due().is_some());
    rt.frame(1.);
    assert!(!empty());
    press(&mut rt, Key::Text("!".into()), false);
    shortcut(&mut rt, 'w', false);
    shortcut(&mut rt, 'd', true);
    rt.frame(1.);
    assert!(empty() && rt.state.docs.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bounded_debounce_and_later_preserve_an_untitled_draft() {
    let dir = isolated("later");
    let state = dir.join("drafts");
    let mut a = recovery::Recovery::default();
    a.init(state.clone()).unwrap();
    assert_eq!(a.schedule(DocId(1), 10.), Some(10.65));
    for i in 1..=6 {
        a.schedule(DocId(1), 10. + f64::from(i) * 0.45);
    }
    assert_eq!(a.next_due(), Some(13.));
    a.write(DocId(1), &Document::default(), "مرحبا **日本語**")
        .unwrap();
    drop(a);
    let mut rt = runtime("");
    rt.state.recovery.init(state.clone()).unwrap();
    rt.frame(0.);
    press(&mut rt, Key::Escape, false);
    assert!(!rt.state.recovery.has_offers());
    let mut rt = runtime("");
    rt.state.recovery.init(state.clone()).unwrap();
    rt.frame(0.);
    shortcut(&mut rt, 'r', false);
    assert_eq!(ed(&rt).source(), "مرحبا **日本語**");
    assert!(active_doc(&rt).path.is_none() && rt.state.active_dirty());
    shortcut(&mut rt, 's', false);
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(0.);
    assert!(
        !std::fs::read_dir(&state)
            .unwrap()
            .collect::<Vec<_>>()
            .is_empty()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

fn isolated_unique(label: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = canonical_temp_dir().join(format!(
        "runic-{label}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn config_parsing_precedence_and_malformed_preservation() {
    use crate::config::{
        ConfigLayer, ConfigStore, EffectiveConfig, LayerStatus, ModePreference, ThemePreference,
    };
    use std::{fs, os::unix::fs::MetadataExt};

    // Valid TOML with comments, dotted keys, tables, and round-trip serialization.
    let parsed = ConfigLayer::parse_toml(
        "# User preferences\nversion = 1\n[appearance]\ntheme = \"dark\" # comment\n[editor]\nmode = 'markdown'\n[explorer]\nsidebar_visible = false\n",
    )
    .unwrap();
    assert_eq!(parsed.theme, Some(ThemePreference::Dark));
    assert_eq!(parsed.mode, Some(ModePreference::Markdown));
    assert_eq!(parsed.sidebar_visible, Some(false));
    assert_eq!(ConfigLayer::parse_toml(&parsed.to_toml()).unwrap(), parsed);

    // Invalid version, missing version, malformed syntax, unknown key, invalid enum.
    assert!(ConfigLayer::parse_toml("version = 2\n").is_err());
    assert!(ConfigLayer::parse_toml("[appearance]\ntheme = \"dark\"\n").is_err());
    assert!(ConfigLayer::parse_toml("version = 1\n[appearance]\ntheme = \"sepia\"\n").is_err());
    assert!(ConfigLayer::parse_toml("version = 1\nunknown = true\n").is_err());
    assert!(ConfigLayer::parse_toml("version = 1\nbroken line\n").is_err());

    // Precedence: defaults -> global -> workspace.
    let global = ConfigLayer {
        restore: None,
        theme: Some(ThemePreference::Dark),
        mode: Some(ModePreference::Markdown),
        sidebar_visible: None,
        ..Default::default()
    };
    let ws_layer = ConfigLayer {
        restore: None,
        theme: Some(ThemePreference::Light),
        mode: None,
        sidebar_visible: Some(false),
        ..Default::default()
    };
    let eff = EffectiveConfig::resolve(Some(&global), Some(&ws_layer));
    assert_eq!(eff.theme, ThemePreference::Light);
    assert_eq!(eff.mode, ModePreference::Markdown);
    assert!(!eff.sidebar_visible);

    // Persistence, workspace independence, private state permissions, and never overwriting malformed files.
    let root = isolated_unique("cfg");
    let global_path = root.join("xdg-config/runic/config.toml");
    let state_path = root.join("xdg-state/runic/state.json");
    let ws_a = root.join("ws-a");
    let ws_b = root.join("ws-b");
    fs::create_dir_all(&ws_a).unwrap();
    fs::create_dir_all(&ws_b).unwrap();

    let (mut store, warn) = ConfigStore::with_paths(global_path.clone(), state_path.clone());
    assert!(warn.is_none());
    store
        .update_preference(false, |l| l.theme = Some(ThemePreference::Dark))
        .unwrap();
    assert_eq!(global_path.metadata().unwrap().mode() & 0o777, 0o600);

    // Workspace A overrides theme to Light independently of global Dark.
    assert!(store.load_workspace(&ws_a).is_none());
    store
        .update_preference(true, |l| l.theme = Some(ThemePreference::Light))
        .unwrap();
    assert_eq!(store.effective().theme, ThemePreference::Light);
    assert_eq!(
        store.global.layer().unwrap().theme,
        Some(ThemePreference::Dark)
    );

    // Workspace B has no config, so it inherits global Dark.
    assert!(store.load_workspace(&ws_b).is_none());
    assert_eq!(store.effective().theme, ThemePreference::Dark);

    // Malformed workspace config is reported and NEVER overwritten.
    let bad_toml = "version = 99\n[appearance]\ntheme = \"neon\"\n";
    fs::create_dir_all(ws_b.join(".runic")).unwrap();
    fs::write(ws_b.join(".runic/config.toml"), bad_toml).unwrap();
    let warn = store.load_workspace(&ws_b);
    assert!(warn.is_some());
    assert!(matches!(store.workspace, LayerStatus::Invalid(_)));
    assert!(
        store
            .update_preference(true, |l| l.theme = Some(ThemePreference::Light))
            .is_err()
    );
    assert_eq!(
        fs::read_to_string(ws_b.join(".runic/config.toml")).unwrap(),
        bad_toml
    );

    // Private XDG state round-trip for last_workspace.
    store.save_last_workspace(Some(&ws_a)).unwrap();
    assert_eq!(state_path.metadata().unwrap().mode() & 0o777, 0o600);
    assert_eq!(
        state_path.parent().unwrap().metadata().unwrap().mode() & 0o777,
        0o700
    );
    assert_eq!(store.load_last_workspace().unwrap(), Some(ws_a));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn workspace_tree_sorting_filtering_and_safety_checks() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let root = isolated_unique("ws-tree");
    fs::create_dir_all(root.join("zebra")).unwrap();
    fs::create_dir_all(root.join("Alpha/sub")).unwrap();
    fs::create_dir_all(root.join(".runic")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".runic/config.toml"), "version = 1\n").unwrap();
    fs::write(root.join(".hidden.md"), "hidden").unwrap();
    fs::write(root.join("readme.txt"), "unsupported").unwrap();
    fs::write(root.join("beta.md"), "# Beta").unwrap();
    fs::write(root.join("alpha.MD"), "# Alpha").unwrap();
    fs::write(root.join("Alpha/note.markdown"), "# Note").unwrap();
    fs::write(root.join("Alpha/sub/deep.mdown"), "# Deep").unwrap();

    // Symlinks to external file/dir must be ignored and blocked from operations.
    let outside = isolated_unique("ws-outside");
    fs::write(outside.join("secret.md"), "secret").unwrap();
    std::os::unix::fs::symlink(outside.join("secret.md"), root.join("link.md")).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("linkdir")).unwrap();

    let (mut ws, warn) = workspace::Workspace::open(root.clone()).unwrap();
    assert!(warn.is_none());

    // Deterministic order: directories first (Alpha, zebra), then Markdown files (alpha.MD, beta.md).
    let names: Vec<String> = ws.visible_rows().into_iter().map(|r| r.name).collect();
    assert_eq!(names, vec!["Alpha", "zebra", "alpha.MD", "beta.md"]);

    // Expanding nested directories reveals children in deterministic order.
    ws.expand(Path::new("Alpha"));
    ws.expand(Path::new("Alpha/sub"));
    let expanded_names: Vec<String> = ws.visible_rows().into_iter().map(|r| r.name).collect();
    assert_eq!(
        expanded_names,
        vec![
            "Alpha",
            "sub",
            "deep.mdown",
            "note.markdown",
            "zebra",
            "alpha.MD",
            "beta.md"
        ]
    );

    // Reject collisions, invalid names, workspace escapes, hidden names, unsupported extensions, and symlinks.
    assert!(ws.create_file(Path::new(""), "beta.md").is_err());
    assert!(ws.create_file(Path::new(""), "../escape.md").is_err());
    assert!(ws.create_file(Path::new(""), ".runic").is_err());
    assert!(ws.create_file(Path::new(""), ".secret.md").is_err());
    assert!(ws.create_file(Path::new(""), "plain.txt").is_err());
    assert!(ws.create_file(Path::new("linkdir"), "escape.md").is_err());
    assert!(ws.create_dir(Path::new(""), "zebra").is_err());
    assert!(ws.rename_entry(Path::new("beta.md"), "alpha.MD").is_err());
    assert!(ws.rename_entry(Path::new("beta.md"), "bad.txt").is_err());
    assert!(ws.rename_entry(Path::new("link.md"), "stolen.md").is_err());
    assert!(ws.move_entry(Path::new("Alpha"), "Alpha/sub").is_err());
    assert!(ws.move_entry(Path::new("beta.md"), "../outside").is_err());
    assert!(ws.delete_entry(Path::new("link.md")).is_err());
    assert!(ws.delete_entry(Path::new(".runic")).is_err());

    // Auto-append .md on create_file and verify create/rename/move/delete succeed cleanly.
    let (created, w) = ws.create_file(Path::new("zebra"), "journal").unwrap();
    assert!(w.is_none());
    assert_eq!(created, PathBuf::from("zebra/journal.md"));
    let (_, _, moved, w) = ws.move_entry(&created, "").unwrap();
    assert!(w.is_none());
    assert_eq!(moved, PathBuf::from("journal.md"));
    let (_, _, renamed, w) = ws.rename_entry(&moved, "log.md").unwrap();
    assert!(w.is_none());
    assert_eq!(renamed, PathBuf::from("log.md"));
    let (_, w) = ws.delete_entry(&renamed).unwrap();
    assert!(w.is_none());
    assert!(!root.join("log.md").exists());

    // Permission failure on a read-only directory surfaces error without corrupting workspace.
    let ro = root.join("readonly");
    fs::create_dir(&ro).unwrap();
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o500)).unwrap();
    assert!(ws.create_file(Path::new("readonly"), "blocked.md").is_err());
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o700)).unwrap();

    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

#[test]
fn workspace_open_switch_close_restore_and_dirty_transitions() {
    use crate::config::ConfigStore;
    use std::fs;

    let root = isolated_unique("ws-lifecycle");
    let global_path = root.join("cfg/config.toml");
    let state_path = root.join("state/state.json");
    let ws1 = root.join("notes-one");
    let ws2 = root.join("notes-two");
    fs::create_dir_all(&ws1).unwrap();
    fs::create_dir_all(&ws2).unwrap();
    fs::write(ws1.join("first.md"), "# First").unwrap();
    fs::write(ws2.join("second.md"), "# Second").unwrap();

    let mut rt = Runtime::new(
        App {
            config: ConfigStore::with_paths(global_path.clone(), state_path.clone()).0,
            ..App::default()
        },
        view,
        (860.0, 620.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);

    // Open workspace 1 via Ctrl+Shift+O native folder dialog.
    shortcut(&mut rt, 'o', true);
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(Some(ws1.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.workspace.as_ref().unwrap().name(), "notes-one");
    assert!(rt.state.explorer.visible);

    // Toggle theme in workspace 1 -> saved to workspace 1 config only.
    shortcut(&mut rt, 'k', true);
    assert_eq!(rt.state.dark, Some(true));
    assert!(ws1.join(".runic/config.toml").exists());

    // Open first.md and make unsaved edits.
    rt.update(|s, tx| {
        s.open_file(ws1.join("first.md"), Some(tx));
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(ed(&rt).source(), "# First");
    press(&mut rt, Key::Text("!".into()), false);
    assert!(rt.state.active_dirty());

    // Attempt to switch to workspace 2 -> requires confirmation; Cancel preserves workspace 1 and edits.
    shortcut(&mut rt, 'o', true);
    rt.resolve_file_dialog(Some(ws2.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert!(matches!(rt.state.pending, Some(Action::OpenWorkspace(_))));
    press(&mut rt, Key::Escape, false);
    assert_eq!(rt.state.workspace.as_ref().unwrap().name(), "notes-one");
    assert_eq!(ed(&rt).source(), "!# First");

    // Failed transition to a missing directory preserves existing workspace and active buffer.
    rt.update(|s, _| {
        assert!(!s.open_workspace_now(root.join("does-not-exist"), true, true));
    });
    assert_eq!(rt.state.workspace.as_ref().unwrap().name(), "notes-one");
    assert!(rt.state.error.is_some());
    assert_eq!(ed(&rt).source(), "!# First");

    // Confirm switching to workspace 2 -> resets dirty buffer, restores global/default theme (None).
    shortcut(&mut rt, 'o', true);
    rt.resolve_file_dialog(Some(ws2.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    shortcut(&mut rt, 'd', true);
    assert_eq!(rt.state.workspace.as_ref().unwrap().name(), "notes-two");
    assert!(ed(&rt).is_empty());
    assert_eq!(rt.state.dark, None);

    // State recorded workspace 2 as last_workspace; simulated restart restores it.
    let (reloaded_cfg, _) = ConfigStore::with_paths(global_path, state_path);
    assert_eq!(
        reloaded_cfg.load_last_workspace().unwrap(),
        Some(fs::canonicalize(&ws2).unwrap())
    );

    // Close workspace via Ctrl+Shift+W returns cleanly to standalone mode.
    shortcut(&mut rt, 'w', true);
    assert!(rt.state.workspace.is_none());
    assert!(!rt.state.explorer.visible);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explorer_keyboard_navigation_and_active_document_sync() {
    use std::fs;
    let root = isolated_unique("ws-nav");
    fs::create_dir_all(root.join("folder")).unwrap();
    fs::write(root.join("folder/note.md"), "# Note").unwrap();
    fs::write(root.join("top.md"), "# Top").unwrap();

    let mut rt = Runtime::new(App::default(), view, (860.0, 620.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(rt.state.open_workspace_now(root.clone(), false, false));
    rt.frame(1.0 / 60.0);

    // F6 focuses the explorer tree and selects first row ("folder").
    press(&mut rt, Key::Function(6), false);
    assert_eq!(rt.state.explorer.selected, Some(PathBuf::from("folder")));

    // Right expands "folder", Right again selects "folder/note.md", Enter opens it in editor!
    press(&mut rt, Key::Right, false);
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .is_expanded(Path::new("folder"))
    );
    press(&mut rt, Key::Right, false);
    assert_eq!(
        rt.state.explorer.selected,
        Some(PathBuf::from("folder/note.md"))
    );
    press(&mut rt, Key::Enter, false);
    assert_eq!(ed(&rt).source(), "# Note");
    assert!(ed(&rt).is_focused());

    // Edit the active document so it's dirty, then rename its parent directory via inline UI!
    press(&mut rt, Key::Text("X".into()), false);
    assert!(rt.state.active_dirty());
    assert_eq!(ed(&rt).source(), "X# Note");

    // Focus tree, move Left to parent "folder", press F2 to rename to "docs".
    press(&mut rt, Key::Function(6), false);
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.explorer.selected, Some(PathBuf::from("folder")));
    press(&mut rt, Key::Function(2), false);
    assert!(rt.state.explorer.inline.is_some());
    assert!(rt.state.explorer.input.focused);
    press(&mut rt, Key::Text("docs".into()), false);
    press(&mut rt, Key::Enter, false);
    assert!(rt.state.explorer.inline.is_none());
    assert_eq!(
        active_doc(&rt).path,
        Some(fs::canonicalize(&root).unwrap().join("docs/note.md"))
    );
    assert_eq!(ed(&rt).source(), "X# Note");
    assert!(rt.state.active_dirty());

    // Saving now writes cleanly to the renamed path!
    shortcut(&mut rt, 's', false);
    assert!(!rt.state.active_dirty());
    assert_eq!(
        fs::read_to_string(root.join("docs/note.md")).unwrap(),
        "X# Note"
    );

    // Make dirty again, then delete the active document (with confirmation) -> preserves unsaved content!
    press(&mut rt, Key::Text("!".into()), false);
    assert!(rt.state.active_dirty());
    rt.update(|s, tx| s.request(Action::DeleteEntry(PathBuf::from("docs/note.md")), tx));
    rt.frame(1.0 / 60.0);
    assert!(matches!(rt.state.pending, Some(Action::DeleteEntry(_))));
    shortcut(&mut rt, 'd', true);
    assert!(!root.join("docs/note.md").exists());
    assert_eq!(ed(&rt).source(), "X!# Note");
    assert!(active_doc(&rt).path.is_none());
    assert!(rt.state.active_dirty());

    // Verify clean active document is closed when deleted (leaving the dirty untitled tab active).
    rt.update(|s, tx| {
        s.open_file(fs::canonicalize(&root).unwrap().join("top.md"), Some(tx));
        s.request(Action::DeleteEntry(PathBuf::from("top.md")), tx);
    });
    rt.frame(1.0 / 60.0);
    shortcut(&mut rt, 'd', true);
    assert!(!root.join("top.md").exists());
    assert_eq!(rt.state.docs.len(), 1);
    assert_eq!(ed(&rt).source(), "X!# Note");
    assert!(active_doc(&rt).path.is_none());

    // Verify F5 refresh picks up externally added files while preserving expanded folders.
    fs::write(root.join("docs/external.md"), "# Ext").unwrap();
    press(&mut rt, Key::Function(5), false);
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .find_entry(Path::new("docs/external.md"))
            .is_some()
    );
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .is_expanded(Path::new("docs"))
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn multi_doc_switching_preserves_history_selection_find_and_scroll() {
    let dir = isolated_unique("multi-switch");
    let file_a = dir.join("alpha.md");
    let file_b = dir.join("beta.md");
    let long_a = format!("# Alpha\n\n{}needle-a\n", "alpha line\n".repeat(60));
    let long_b = format!("# Beta\n\n{}needle-b\n", "beta line\n".repeat(60));
    std::fs::write(&file_a, &long_a).unwrap();
    std::fs::write(&file_b, &long_b).unwrap();

    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_file(file_a.clone(), Some(tx)));
        assert!(s.open_file(file_b.clone(), Some(tx)));
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.docs.len(), 2);
    let id_a = rt.state.docs[0].id;
    let id_b = rt.state.docs[1].id;
    assert_eq!(rt.state.active, Some(id_b));

    // Switch to tab A via Ctrl+Shift+Tab.
    press_key_mods(
        &mut rt,
        Key::Tab,
        Mods {
            ctrl: true,
            shift: true,
            ..Mods::NONE
        },
    );
    assert_eq!(rt.state.active, Some(id_a));
    assert!(ed(&rt).is_focused());

    // Edit tab A, set selection, open Find in tab A, and scroll tab A down.
    press(&mut rt, Key::Text("A1 ".into()), false);
    assert!(rt.state.active_dirty());
    rt.update(|s, _| s.active_editor_mut().set_selection(0, 3));
    rt.frame(1.0 / 60.0);
    shortcut(&mut rt, 'f', false);
    press(&mut rt, Key::Text("needle-a".into()), false);
    assert_eq!(ed(&rt).search().matches().len(), 1);
    rt.update(|_, tx| tx.scroll_to_instant("page", 0.0, 240.0));
    rt.frame(1.0 / 60.0);
    let scroll_a = rt.scroll_offset_f64("page").unwrap().1;
    assert!(scroll_a > 100.0);

    // Switch to tab B via Ctrl+Tab: Find must be closed, scroll at 0, clean.
    press_key_mods(
        &mut rt,
        Key::Tab,
        Mods {
            ctrl: true,
            ..Mods::NONE
        },
    );
    assert_eq!(rt.state.active, Some(id_b));
    assert!(!ed(&rt).search().is_open());
    assert!(!rt.state.active_dirty());
    assert_eq!(rt.scroll_offset_f64("page").unwrap().1, 0.0);

    // Edit tab B and scroll to a distinct offset.
    press(&mut rt, Key::Text("B1 ".into()), false);
    assert!(rt.state.active_dirty());
    rt.update(|_, tx| tx.scroll_to_instant("page", 0.0, 90.0));
    rt.frame(1.0 / 60.0);
    let scroll_b = rt.scroll_offset_f64("page").unwrap().1;
    assert!(scroll_b > 40.0 && scroll_b < scroll_a);

    // Switch back to tab A by clicking its tab element.
    click_key(&mut rt, &format!("tab-{}", id_a.0));
    assert_eq!(rt.state.active, Some(id_a));
    assert!(ed(&rt).source().starts_with("A1 # Alpha"));
    assert_eq!(ed(&rt).selected_text(), "A1 ");
    assert!(ed(&rt).search().is_open());
    assert_eq!(ed(&rt).search().query(), "needle-a");
    assert!((rt.scroll_offset_f64("page").unwrap().1 - scroll_a).abs() < 1.0);

    // Undo in tab A only affects tab A; tab B keeps its edit and scroll.
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), long_a);
    assert!(!rt.state.active_dirty());

    click_key(&mut rt, &format!("tab-{}", id_b.0));
    assert_eq!(rt.state.active, Some(id_b));
    assert!(ed(&rt).source().starts_with("B1 # Beta"));
    assert!(rt.state.active_dirty());
    assert!((rt.scroll_offset_f64("page").unwrap().1 - scroll_b).abs() < 1.0);

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_file_prevention_disambiguation_and_failed_load_preservation() {
    let dir = isolated_unique("multi-dup");
    std::fs::create_dir_all(dir.join("work")).unwrap();
    std::fs::create_dir_all(dir.join("personal")).unwrap();
    let work_note = dir.join("work/notes.md");
    let personal_note = dir.join("personal/notes.md");
    std::fs::write(&work_note, "# Work").unwrap();
    std::fs::write(&personal_note, "# Personal").unwrap();

    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_workspace_now(dir.clone(), false, false));
        assert!(s.open_file(work_note.clone(), Some(tx)));
        assert!(s.open_file(personal_note.clone(), Some(tx)));
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.docs.len(), 2);

    // Identical filenames in different directories receive disambiguated tab labels.
    let titles: Vec<String> = rt.state.tab_titles().into_iter().map(|(_, t)| t).collect();
    assert_eq!(titles, vec!["notes.md · work", "notes.md · personal"]);

    // Edit personal/notes.md, switch to work/notes.md, then reopen personal/notes.md ->
    // must activate existing tab without creating a duplicate or discarding edits.
    press(&mut rt, Key::Text("DIRTY ".into()), false);
    let personal_id = rt.state.active.unwrap();
    let work_id = rt.state.docs[0].id;
    rt.update(|s, tx| s.activate_doc(work_id, tx));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.active, Some(work_id));

    rt.update(|s, tx| assert!(s.open_file(personal_note.clone(), Some(tx))));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.docs.len(), 2);
    assert_eq!(rt.state.active, Some(personal_id));
    assert_eq!(ed(&rt).source(), "DIRTY # Personal");

    // Failed load preserves all open documents and active tab.
    let missing = dir.join("missing.md");
    rt.update(|s, tx| assert!(!s.open_file(missing.clone(), Some(tx))));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.docs.len(), 2);
    assert_eq!(rt.state.active, Some(personal_id));
    assert_eq!(ed(&rt).source(), "DIRTY # Personal");
    assert!(rt.state.error.is_some());

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn closing_tabs_clean_dirty_save_discard_cancel_and_empty_state() {
    let dir = isolated_unique("multi-close");
    let file_a = dir.join("a.md");
    let file_b = dir.join("b.md");
    std::fs::write(&file_a, "alpha").unwrap();
    std::fs::write(&file_b, "beta").unwrap();

    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_file(file_a.clone(), Some(tx)));
        assert!(s.open_file(file_b.clone(), Some(tx)));
    });
    rt.frame(1.0 / 60.0);
    // Create a 3rd untitled tab via Ctrl+T.
    shortcut(&mut rt, 't', false);
    assert_eq!(rt.state.docs.len(), 3);
    let id_a = rt.state.docs[0].id;
    let id_b = rt.state.docs[1].id;
    let id_u = rt.state.docs[2].id;
    assert_eq!(rt.state.active, Some(id_u));

    // Close clean untitled tab immediately via Ctrl+W -> selects adjacent tab B.
    shortcut(&mut rt, 'w', false);
    assert_eq!(rt.state.docs.len(), 2);
    assert_eq!(rt.state.active, Some(id_b));

    // Make tab B dirty, press Ctrl+W -> Save/Discard/Cancel prompt.
    press(&mut rt, Key::Text("!".into()), false);
    shortcut(&mut rt, 'w', false);
    assert_eq!(rt.state.pending, Some(Action::CloseTab(id_b)));
    // Cancel preserves tab B and edits.
    click_key(&mut rt, "cancel");
    assert!(rt.state.pending.is_none());
    assert_eq!(rt.state.docs.len(), 2);
    assert_eq!(ed(&rt).source(), "!beta");

    // Request close again and click Save -> writes to disk and closes tab B, activating tab A.
    shortcut(&mut rt, 'w', false);
    assert_eq!(rt.state.pending, Some(Action::CloseTab(id_b)));
    click_key(&mut rt, "save-close");
    assert_eq!(std::fs::read_to_string(&file_b).unwrap(), "!beta");
    assert_eq!(rt.state.docs.len(), 1);
    assert_eq!(rt.state.active, Some(id_a));

    // Make tab A dirty, click tab close button, then Discard -> enters usable empty state.
    press(&mut rt, Key::Text("?".into()), false);
    click_key(&mut rt, &format!("tab-close-{}", id_a.0));
    assert_eq!(rt.state.pending, Some(Action::CloseTab(id_a)));
    click_key(&mut rt, "discard");
    assert!(rt.state.docs.is_empty());
    assert!(rt.state.active.is_none());
    assert_eq!(std::fs::read_to_string(&file_a).unwrap(), "alpha");
    assert!(rt.find("empty-state").is_some());

    // From empty state, clicking "New Document" creates a focused editable tab.
    click_key(&mut rt, "empty-new");
    assert_eq!(rt.state.docs.len(), 1);
    assert!(rt.state.active.is_some());
    assert!(ed(&rt).is_focused());
    press(&mut rt, Key::Text("fresh".into()), false);
    assert_eq!(ed(&rt).source(), "fresh");

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn save_as_rejects_destination_owned_by_another_open_tab() {
    let dir = isolated_unique("multi-saveas");
    let file_a = dir.join("a.md");
    let file_b = dir.join("b.md");
    std::fs::write(&file_a, "alpha").unwrap();
    std::fs::write(&file_b, "beta").unwrap();

    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_file(file_a.clone(), Some(tx)));
        assert!(s.open_file(file_b.clone(), Some(tx)));
        s.activate_doc(s.docs[0].id, tx);
    });
    rt.frame(1.0 / 60.0);
    press(&mut rt, Key::Text("edited ".into()), false);
    assert!(rt.state.active_dirty());

    // Attempt Save As onto file_b (owned by tab 2) -> rejected without touching disk!
    shortcut(&mut rt, 's', true);
    rt.resolve_file_dialog(Some(file_b.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert!(rt.state.error.is_some());
    assert!(
        rt.state
            .error
            .as_deref()
            .unwrap()
            .contains("already open in another tab")
    );
    assert_eq!(std::fs::read_to_string(&file_b).unwrap(), "beta");
    assert!(rt.state.active_dirty());
    assert_eq!(active_doc(&rt).path.as_deref(), Some(file_a.as_path()));

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn multi_doc_quit_and_workspace_transitions_protect_all_dirty_tabs() {
    let dir = isolated_unique("multi-ws-guard");
    let ws1 = dir.join("ws1");
    let ws2 = dir.join("ws2");
    std::fs::create_dir_all(&ws1).unwrap();
    std::fs::create_dir_all(&ws2).unwrap();
    std::fs::write(ws1.join("one.md"), "one").unwrap();
    std::fs::write(ws1.join("two.md"), "two").unwrap();
    std::fs::write(ws2.join("other.md"), "other").unwrap();

    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_workspace_now(ws1.clone(), false, false));
        assert!(s.open_file(ws1.join("one.md"), Some(tx)));
        assert!(s.open_file(ws1.join("two.md"), Some(tx)));
    });
    rt.frame(1.0 / 60.0);

    // Make tab 1 (one.md) dirty, then switch to tab 2 (two.md, clean) and add a clean untitled tab.
    let id_one = rt.state.docs[0].id;
    let id_two = rt.state.docs[1].id;
    rt.update(|s, tx| s.activate_doc(id_one, tx));
    rt.frame(1.0 / 60.0);
    press(&mut rt, Key::Text("DIRTY ".into()), false);
    rt.update(|s, tx| s.activate_doc(id_two, tx));
    rt.frame(1.0 / 60.0);
    shortcut(&mut rt, 't', false);
    assert!(!rt.state.active_dirty());
    assert!(rt.state.any_dirty());
    assert_eq!(rt.state.dirty_count(), 1);
    assert_eq!(rt.state.dirty_workspace_count(), 1);

    // Quit must prompt even though the active tab is clean!
    shortcut(&mut rt, 'q', false);
    assert_eq!(rt.state.pending, Some(Action::Quit));
    press(&mut rt, Key::Escape, false);
    assert_eq!(rt.state.docs.len(), 3);

    // Close Workspace must prompt because inactive workspace tab one.md is dirty!
    shortcut(&mut rt, 'w', true);
    assert_eq!(rt.state.pending, Some(Action::CloseWorkspace));
    press(&mut rt, Key::Escape, false);
    assert!(rt.state.workspace.is_some());
    assert_eq!(rt.state.docs.len(), 3);

    // Failed workspace switch to nonexistent folder must preserve all open documents.
    rt.update(|s, tx| s.request(Action::OpenWorkspace(dir.join("missing")), tx));
    rt.frame(1.0 / 60.0);
    shortcut(&mut rt, 'd', true);
    assert!(rt.state.error.is_some());
    assert_eq!(rt.state.workspace.as_ref().unwrap().name(), "ws1");
    assert_eq!(rt.state.docs.len(), 3);

    // Confirmed Close Workspace closes workspace tabs (one.md, two.md) and keeps standalone untitled tab!
    shortcut(&mut rt, 'w', true);
    assert_eq!(rt.state.pending, Some(Action::CloseWorkspace));
    shortcut(&mut rt, 'd', true);
    assert!(rt.state.workspace.is_none());
    assert_eq!(rt.state.docs.len(), 1);
    assert!(active_doc(&rt).path.is_none());

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn explorer_rename_move_delete_affect_multiple_open_documents() {
    let dir = isolated_unique("multi-explorer");
    std::fs::create_dir_all(dir.join("folder")).unwrap();
    std::fs::create_dir_all(dir.join("dest")).unwrap();
    std::fs::write(dir.join("folder/clean.md"), "clean").unwrap();
    std::fs::write(dir.join("folder/dirty.md"), "dirty").unwrap();
    std::fs::write(dir.join("outside.md"), "outside").unwrap();

    let mut rt = runtime("");
    let canonical = std::fs::canonicalize(&dir).unwrap();
    rt.update(|s, tx| {
        assert!(s.open_workspace_now(dir.clone(), false, false));
        assert!(s.open_file(canonical.join("folder/clean.md"), Some(tx)));
        assert!(s.open_file(canonical.join("folder/dirty.md"), Some(tx)));
        assert!(s.open_file(canonical.join("outside.md"), Some(tx)));
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.docs.len(), 3);

    // Make folder/dirty.md dirty.
    let id_clean = rt.state.docs[0].id;
    let id_dirty = rt.state.docs[1].id;
    let id_out = rt.state.docs[2].id;
    rt.update(|s, tx| s.activate_doc(id_dirty, tx));
    rt.frame(1.0 / 60.0);
    press(&mut rt, Key::Text("EDITED ".into()), false);

    // Rename "folder" -> "renamed": BOTH descendant open tabs update their paths!
    rt.update(|s, tx| {
        s.explorer.selected = Some(PathBuf::from("folder"));
        s.start_rename_selected(tx);
        s.explorer.input.replace_text("renamed");
        s.commit_inline(tx);
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.state.doc_by_id(id_clean).unwrap().doc.path,
        Some(canonical.join("renamed/clean.md"))
    );
    assert_eq!(
        rt.state.doc_by_id(id_dirty).unwrap().doc.path,
        Some(canonical.join("renamed/dirty.md"))
    );
    assert_eq!(
        rt.state.doc_by_id(id_dirty).unwrap().editor.source(),
        "EDITED dirty"
    );

    // Move non-empty "renamed" into "dest": prompts confirmation, then updates BOTH descendant tabs!
    rt.update(|s, tx| {
        s.explorer.selected = Some(PathBuf::from("renamed"));
        s.start_move_selected(tx);
        s.explorer.input.replace_text("dest");
        s.commit_inline(tx);
    });
    settle_chrome(&mut rt);
    assert_eq!(
        rt.state.pending,
        Some(Action::MoveEntry {
            source: PathBuf::from("renamed"),
            dest_dir: PathBuf::from("dest"),
        })
    );
    click_key(&mut rt, "confirm-move");
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.state.doc_by_id(id_clean).unwrap().doc.path,
        Some(canonical.join("dest/renamed/clean.md"))
    );
    assert_eq!(
        rt.state.doc_by_id(id_dirty).unwrap().doc.path,
        Some(canonical.join("dest/renamed/dirty.md"))
    );

    // Failed move (collision/invalid) leaves all open document paths untouched.
    rt.update(|s, tx| {
        s.explorer.selected = Some(PathBuf::from("dest/renamed"));
        s.start_move_selected(tx);
        s.explorer.input.replace_text("../escape");
        s.commit_inline(tx);
    });
    assert!(rt.state.error.is_some());
    assert_eq!(
        rt.state.doc_by_id(id_clean).unwrap().doc.path,
        Some(canonical.join("dest/renamed/clean.md"))
    );

    // Confirmed delete of "dest/renamed": closes clean.md, preserves dirty.md as Untitled, keeps outside.md!
    rt.update(|s, tx| s.request(Action::DeleteEntry(PathBuf::from("dest/renamed")), tx));
    rt.frame(1.0 / 60.0);
    shortcut(&mut rt, 'd', true);
    assert_eq!(rt.state.docs.len(), 2);
    assert!(rt.state.doc_by_id(id_clean).is_none());
    let preserved = rt.state.doc_by_id(id_dirty).unwrap();
    assert!(preserved.doc.path.is_none());
    assert!(preserved.dirty());
    assert_eq!(preserved.editor.source(), "EDITED dirty");
    assert_eq!(
        rt.state.doc_by_id(id_out).unwrap().doc.path,
        Some(canonical.join("outside.md"))
    );

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn multi_doc_crash_recovery_inactive_scheduling_and_recover_all() {
    use std::fs;
    let dir = isolated_unique("multi-recovery");
    let state = dir.join("drafts");
    let file_a = dir.join("a.md");
    fs::write(&file_a, "original-a").unwrap();

    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    rt.state.recovery.init(state.clone()).unwrap();
    rt.update(|s, tx| {
        assert!(s.open_file(file_a.clone(), Some(tx)));
    });
    rt.frame(0.0);

    // Edit file_a, then immediately open a new untitled tab BEFORE 650ms elapses and edit it too!
    press(&mut rt, Key::Text("A-edit ".into()), false);
    shortcut(&mut rt, 't', false);
    press(&mut rt, Key::Text("U-edit".into()), false);
    assert_eq!(rt.state.docs.len(), 2);

    // Advance clock past 650ms: BOTH inactive file_a and active untitled tab flush independent drafts!
    rt.frame(0.8);
    let draft_count = || {
        fs::read_dir(&state)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .ok()
                    .and_then(|d| d.path().extension().map(|ext| ext == "draft"))
                    .unwrap_or(false)
            })
            .count()
    };
    assert_eq!(draft_count(), 2);

    // Undo active untitled tab back to clean -> ONLY its draft is removed; inactive file_a draft stays!
    shortcut(&mut rt, 'z', false);
    assert!(!rt.state.active_dirty());
    assert_eq!(draft_count(), 1);

    // Redo untitled tab and flush again so both drafts exist on disk.
    shortcut(&mut rt, 'z', true);
    rt.frame(0.8);
    assert_eq!(draft_count(), 2);

    // A second live instance cannot claim either locked draft.
    let mut peer = recovery::Recovery::default();
    peer.init(state.clone()).unwrap();
    assert!(!peer.has_offers());

    // Simulate crash (drop rt) and externally modify a.md on disk.
    drop(rt);
    fs::write(&file_a, "external-change").unwrap();

    // Relaunch: both drafts are offered, and Recover All restores both into independent tabs
    // without overwriting a.md on disk!
    let mut rt2 = runtime("");
    assert!(rt2.state.open_file(file_a.clone(), None));
    rt2.update(|s, _| s.recovery.init(state.clone()).unwrap());
    rt2.frame(0.0);
    assert_eq!(rt2.state.recovery.offers.len(), 2);
    click_key(&mut rt2, "recover-all");
    assert!(!rt2.state.recovery.has_offers());
    assert_eq!(rt2.state.docs.len(), 2);
    assert!(rt2.state.error.is_some()); // external modification warning for a.md
    assert_eq!(fs::read_to_string(&file_a).unwrap(), "external-change");

    let sources: Vec<String> = rt2
        .state
        .docs
        .iter()
        .map(|d| d.editor.source().to_owned())
        .collect();
    assert!(sources.contains(&"A-edit original-a".to_owned()));
    assert!(sources.contains(&"U-edit".to_owned()));

    fs::remove_dir_all(dir).unwrap();
}

fn wait_results(rt: &mut Runtime<App>) {
    for _ in 0..250 {
        rt.frame(0.025);
        if rt.state.nav.panel.as_ref().unwrap().status.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!(
        "search timed out: {:?}",
        rt.state.nav.panel.as_ref().unwrap().status
    );
}

#[test]
fn navigation_dirty_buffers_history_local_find_and_focus() {
    let dir = isolated_unique("navigator");
    let workspace = dir.join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let path = workspace.join("one.md");
    std::fs::write(&path, "disk").unwrap();
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    assert!(rt.state.open_workspace_now(workspace, false, false));
    // Keep recovery writes outside the watched tree so they cannot invalidate search before Enter.
    rt.state.recovery.init(dir.join(".drafts")).unwrap();
    rt.update(|s, tx| assert!(s.open_file(path.clone(), Some(tx))));
    rt.frame(0.);
    press(&mut rt, Key::Text("Éß unsaved".into()), false);
    let doc = rt.state.active;
    let rev = ed(&rt).revision();
    let original = ed(&rt).source().to_owned();
    let due = rt.state.recovery.next_due();
    shortcut(&mut rt, 'f', false);
    press(&mut rt, Key::Text("disk".into()), false);
    shortcut(&mut rt, 'p', false);
    assert!(rt.state.nav.panel.as_ref().unwrap().input.focused);
    press(&mut rt, Key::Escape, false);
    assert!(ed(&rt).search().is_query_focused());
    assert_eq!(ed(&rt).search().query(), "disk");
    press(&mut rt, Key::Escape, false);
    shortcut(&mut rt, 't', false);
    press(&mut rt, Key::Text("UNSAVED".into()), false);
    shortcut(&mut rt, 'f', true);
    press(&mut rt, Key::Text("UNSAVED".into()), false);
    wait_results(&mut rt);
    let p = rt.state.nav.panel.as_ref().unwrap();
    assert_eq!(p.results.hits.len(), 1);
    assert_eq!(p.results.hits[0].preview, original);
    assert_eq!(rt.state.docs.len(), 2);
    assert_eq!(rt.state.recovery.next_due(), due);
    press_key_mods(&mut rt, Key::Text("c".into()), Mods::ALT);
    wait_results(&mut rt);
    assert!(rt.state.nav.panel.as_ref().unwrap().results.hits.is_empty());
    click_key(&mut rt, "workspace-case");
    wait_results(&mut rt);
    press(&mut rt, Key::Enter, false);
    assert_eq!(rt.state.active, doc);
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).selected_text(), "unsaved");
    assert_eq!(ed(&rt).revision(), rev);
    assert!(rt.state.active_dirty());
    assert_eq!(rt.state.docs.len(), 2);
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "disk");
    assert_eq!(std::fs::read_to_string(path).unwrap(), "disk");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn navigation_offscreen_stale_and_workspace_switch() {
    let dir = isolated_unique("offscreen-nav");
    let other = isolated_unique("switch-nav");
    std::fs::create_dir(dir.join("東京")).unwrap();
    let path = dir.join("東京/é.md");
    let source = format!("**first**\n{}**last**", "row\n".repeat(150));
    std::fs::write(&path, &source).unwrap();
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    shortcut(&mut rt, 'p', false);
    assert!(rt.state.nav.panel.is_none());
    rt.update(|s, _| assert!(s.open_workspace_now(dir.clone(), false, false)));
    rt.frame(0.);
    shortcut(&mut rt, 'f', true);
    press(&mut rt, Key::Text("*".into()), false);
    rt.frame(0.1);
    press(&mut rt, Key::Text("*".into()), false);
    wait_results(&mut rt);
    assert_eq!(rt.state.nav.panel.as_ref().unwrap().results.hits.len(), 4);
    for _ in 0..3 {
        press(&mut rt, Key::Down, false)
    }
    press(&mut rt, Key::Up, false);
    press(&mut rt, Key::Enter, false);
    rt.frame(0.05);
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).selected_text(), "**");
    assert_eq!(ed(&rt).selection().anchor, source.find("**last").unwrap());
    assert!(rt.scroll_offset_f64("page").unwrap().1 > 100.);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_ref().is_some_and(|s| s.contains("**last**")))
    );
    assert!(!rt.state.active_dirty());
    shortcut(&mut rt, 'p', false);
    wait_results(&mut rt);
    press(&mut rt, Key::Enter, false);
    assert_eq!(rt.state.docs.len(), 1);
    std::fs::write(dir.join("fresh.md"), "fresh").unwrap();
    shortcut(&mut rt, 'f', true);
    press(&mut rt, Key::Text("fresh".into()), false);
    wait_results(&mut rt);
    std::fs::write(dir.join("fresh.md"), "other").unwrap();
    press(&mut rt, Key::Enter, false);
    assert_eq!(rt.state.docs.len(), 1);
    assert!(rt.state.nav.panel.as_ref().unwrap().status.is_some());
    shortcut(&mut rt, 'p', false);
    rt.frame(0.1);
    rt.update(|s, tx| {
        s.config = ConfigStore::with_paths(dir.join(".config"), dir.join(".state")).0;
        s.request(Action::OpenWorkspace(other.clone()), tx)
    });
    rt.frame(0.05);
    assert!(rt.state.nav.panel.is_none());
    shortcut(&mut rt, 'p', false);
    wait_results(&mut rt);
    assert!(rt.state.nav.panel.as_ref().unwrap().results.hits.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_dir_all(other).unwrap();
}

#[test]
fn navigation_discovery_rank_cache_and_limits() {
    use crate::search::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
        sync::atomic::AtomicBool,
    };
    let root = isolated_unique("discovery");
    for folder in ["a", "b", "東京", ".hidden", ".runic"] {
        fs::create_dir(root.join(folder)).unwrap();
        fs::write(root.join(folder).join("Résumé.MD"), "日\nStraße Straße").unwrap();
    }
    fs::write(root.join("Résumé.md.bak.md"), "").unwrap();
    fs::write(root.join("R-é-s-u-m-é.md"), "").unwrap();
    fs::write(root.join("bad.md"), [255]).unwrap();
    fs::write(root.join("binary.md"), [0]).unwrap();
    fs::write(root.join("ignored.txt"), "Straße").unwrap();
    fs::File::create(root.join("huge.md"))
        .unwrap()
        .set_len(FILE_LIMIT as u64 + 1)
        .unwrap();
    symlink(root.join("a"), root.join("alias")).unwrap();
    symlink(root.join("a/Résumé.MD"), root.join("alias.md")).unwrap();
    fs::write(root.join("denied.md"), "Straße").unwrap();
    fs::set_permissions(root.join("denied.md"), fs::Permissions::from_mode(0o000)).unwrap();
    let denied = fs::File::open(root.join("denied.md")).is_err();
    let mut q = Query {
        root: root.clone(),
        kind: Kind::Files,
        needle: "RÉSUMÉ.md".into(),
        sensitive: false,
        buffers: Default::default(),
    };
    let mut cache = Cache::default();
    let mut find = |q: &Query| run(q, &mut cache, &AtomicBool::new(false));
    let hits = find(&q).hits;
    assert_eq!(hits.len(), 5);
    assert_eq!(hits[0].path, Path::new("a/Résumé.MD"));
    assert_eq!(hits[1].path, Path::new("b/Résumé.MD"));
    assert_eq!(hits[3].path, Path::new("Résumé.md.bak.md"));
    q.needle = "東rés".into();
    let result = find(&q);
    assert_eq!(result.hits.len(), 1);
    let hit = &result.hits[0];
    assert_eq!(
        hit.marks
            .iter()
            .map(|r| &hit.path.to_str().unwrap()[r.clone()])
            .collect::<String>(),
        "東Rés"
    );
    q.kind = Kind::Content;
    q.needle = "STRASSE".into();
    let result = find(&q);
    assert_eq!(result.skipped, 3 + usize::from(denied));
    assert_eq!(result.hits.len(), 6 + usize::from(!denied));
    let h = &result.hits[1];
    assert_eq!(h.line, 2);
    assert_eq!(h.range, Some(12..19));
    assert_eq!(&h.preview[h.preview_mark.clone().unwrap()], "Straße");
    assert_eq!(&h.snippet[h.highlight.clone().unwrap()], "Straße");
    q.sensitive = true;
    assert!(find(&q).hits.is_empty());
    fs::rename(root.join("a"), root.join("moved")).unwrap();
    symlink(root.join("moved"), root.join("a")).unwrap();
    assert!(h.reopen(&root).is_err());
    fs::write(root.join("b/Résumé.MD"), "STRASSE").unwrap();
    let new = find(&q);
    assert_eq!(new.hits.len(), 1);
    fs::remove_file(root.join(&new.hits[0].path)).unwrap();
    assert!(new.hits[0].reopen(&root).is_err());
    assert!(find(&q).hits.is_empty());
    fs::write(root.join("new.markdown"), "STRASSE ".repeat(LIMIT + 1)).unwrap();
    let full = find(&q);
    assert!(full.limited);
    assert_eq!(full.hits.len(), LIMIT);
    assert!(
        run(&q, &mut Cache::default(), &AtomicBool::new(true))
            .hits
            .is_empty()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "release workspace search timing, run separately for each size"]
fn measure_workspace_queries() {
    use crate::search::*;
    use std::{fs, sync::atomic::AtomicBool, time::Instant};
    let count = std::env::var("RUNIC_FILES")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let root = isolated_unique("nav-profile");
    let note = "The quick brown fox jumps over the lazy dog.\n".repeat(90);
    for i in 0..count {
        let folder = root.join(format!("notes-{}", i / 100));
        if i % 100 == 0 {
            fs::create_dir(&folder).unwrap()
        }
        fs::write(
            folder.join(format!("sample-{i:05}.md")),
            if i % 100 == 0 {
                format!("{note}TARGET")
            } else {
                note.clone()
            },
        )
        .unwrap();
    }
    let mut q = Query {
        root: root.clone(),
        kind: Kind::Content,
        needle: "target".into(),
        sensitive: false,
        buffers: Default::default(),
    };
    let mut cache = Cache::default();
    for kind in [Kind::Content, Kind::Files] {
        q.kind = kind;
        if kind == Kind::Files {
            q.needle = "smp0".into();
            cache = Cache::default()
        }
        for i in 0..6 {
            let start = Instant::now();
            let r = run(&q, &mut cache, &AtomicBool::new(false));
            eprintln!(
                "{} {i} {:?} {} hits",
                q.needle,
                start.elapsed(),
                r.hits.len()
            );
        }
    }
    drop(cache);
    if std::env::var_os("RUNIC_FRAMES").is_some() {
        let mut rt = runtime("");
        rt.poll = Some(App::poll);
        rt.update(|s, _| assert!(s.open_workspace_now(root.clone(), false, false)));
        rt.frame(0.);
        shortcut(&mut rt, 'f', true);
        press(&mut rt, Key::Text("t".into()), false);
        rt.frame(0.10);
        let mut times = vec![];
        for c in "arget".chars() {
            let start = Instant::now();
            press(&mut rt, Key::Text(c.to_string()), false);
            times.push(start.elapsed());
        }
        let start = Instant::now();
        wait_results(&mut rt);
        assert_eq!(
            rt.state.nav.panel.as_ref().unwrap().results.hits.len(),
            count.div_ceil(100)
        );
        eprintln!(
            "key frames {times:?}, simulated poll wait {:?}",
            start.elapsed()
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn navigation_explorer_escape_empty_tabs_and_changed_buffer() {
    let dir = isolated_unique("nav-focus");
    let path = dir.join("file.md");
    std::fs::write(&path, "target").unwrap();
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    rt.update(|s, _| assert!(s.open_workspace_now(dir.clone(), false, false)));
    rt.frame(0.);
    press(&mut rt, Key::Function(6), false);
    shortcut(&mut rt, 'p', false);
    press(&mut rt, Key::Escape, false);
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("explorer-tree")));
    shortcut(&mut rt, 'w', false);
    assert!(rt.state.docs.is_empty());
    shortcut(&mut rt, 'p', false);
    wait_results(&mut rt);
    press(&mut rt, Key::Enter, false);
    assert_eq!(ed(&rt).source(), "target");
    shortcut(&mut rt, 'f', true);
    press(&mut rt, Key::Text("target".into()), false);
    wait_results(&mut rt);
    rt.update(|s, _| {
        let ed = s.active_editor_mut();
        ed.set_caret(0);
        ed.insert("π");
    });
    press(&mut rt, Key::Enter, false);
    wait_results(&mut rt);
    press(&mut rt, Key::Enter, false);
    assert_eq!(ed(&rt).selection().anchor, 2);
    assert_eq!(ed(&rt).selected_text(), "target");
    std::fs::remove_dir_all(dir).unwrap();
}

fn session_app(dir: &Path) -> App {
    App {
        config: ConfigStore::with_paths(dir.join("config.toml"), dir.join("state/state.json")).0,
        ..App::default()
    }
}

#[test]
fn independent_sessions_restore_positions_and_lock_writers() {
    use std::fs;
    let dir = isolated_unique("sessions");
    let a = dir.join("A");
    let b = dir.join("B");
    fs::create_dir_all(a.join("notes")).unwrap();
    fs::create_dir(&b).unwrap();
    let first = a.join("notes/1.md");
    let second = a.join("2.md");
    fs::write(&first, "café\n".repeat(300)).unwrap();
    fs::write(&second, "second").unwrap();
    fs::write(b.join("b.md"), "bee").unwrap();
    let mut app = session_app(&dir);
    assert!(app.open_workspace_now(a.clone(), false, true));
    assert!(app.open_file(first.clone(), None));
    app.docs[0].editor.set_selection(5, 1);
    app.docs[0].scroll.set((0., 213.));
    assert!(app.open_file(second.clone(), None));
    app.active = Some(app.docs[0].id);
    app.flush_session();
    let mut peer = session_app(&dir);
    assert!(peer.open_workspace_now(a.clone(), false, true));
    assert!(peer.session.is_none());
    assert_eq!(peer.docs.len(), 2);
    peer.docs.clear();
    peer.flush_session();
    assert!(app.open_workspace_now(b.clone(), true, true));
    assert!(app.open_file(b.join("b.md"), None));
    assert!(app.open_workspace_now(a.clone(), true, true));
    assert_eq!(app.docs.len(), 2);
    assert_eq!(app.active, Some(app.docs[0].id));
    assert_eq!(app.docs[1].doc.path.as_ref(), Some(&second));
    assert_eq!(app.docs[0].editor.selection().anchor, 5);
    assert_eq!(app.docs[0].editor.selection().focus, 1);
    assert!(
        app.workspace
            .as_ref()
            .unwrap()
            .is_expanded(Path::new("notes"))
    );
    let mut rt = Runtime::new(app, view, (860., 620.), Env::new(false, 1.));
    rt.poll = Some(App::poll);
    rt.frame(0.);
    rt.frame(0.1);
    assert_eq!(rt.scroll_offset_f64("page").unwrap().1, 213.);
    assert!(rt.state.open_workspace_now(b, true, true));
    assert_eq!(ed(&rt).source(), "bee");
    fs::remove_file(second).unwrap();
    fs::write(&first, "é").unwrap();
    assert!(rt.state.open_workspace_now(a, true, true));
    assert_eq!(rt.state.docs.len(), 1);
    assert_eq!(ed(&rt).source(), "é");
    assert_eq!(ed(&rt).selection().range(), (0, 0));
    assert!(rt.state.error.is_some());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn standalone_session_is_private_and_rejects_partial_state() {
    use std::{fs, os::unix::fs::MetadataExt};
    let dir = isolated_unique("session-state");
    let path = dir.join("state/sessions/standalone/session.json");
    let file = dir.join("doc.md");
    fs::write(&file, "PRIVATE_TEXT").unwrap();
    let mut app = session_app(&dir);
    app.start_session(false);
    app.open_file(file, None);
    app.flush_session();
    drop(app);
    assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
    assert!(!fs::read_to_string(&path).unwrap().contains("PRIVATE_TEXT"));
    fs::write(&path, "{").unwrap();
    let mut app = session_app(&dir);
    app.start_session(true);
    assert!(app.error.is_some());
    app.flush_session();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{");
    fs::write(
        dir.join("config.toml"),
        "version = 1\n[session]\nrestore = false",
    )
    .unwrap();
    let mut app = session_app(&dir);
    app.start_session(true);
    assert!(app.error.is_none() && app.session.is_none());
    fs::remove_dir_all(dir).unwrap();
}

fn drain_changes(rt: &mut Runtime<App>) {
    #[cfg(target_os = "macos")]
    std::thread::sleep(std::time::Duration::from_millis(220));
    rt.frame(0.2);
    rt.frame(0.2);
    rt.frame(0.02);
}

#[test]
fn watcher_tracks_bursts_search_and_workspace_lifetime() {
    use std::fs;
    let root = isolated_unique("watch");
    let a = root.join("A");
    let b = root.join("B");
    fs::create_dir_all(a.join("nested")).unwrap();
    fs::create_dir(&b).unwrap();
    let note = a.join("nested/text.md");
    fs::write(&note, "target").unwrap();
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    assert!(rt.state.open_workspace_now(a.clone(), false, false));
    rt.state
        .workspace
        .as_mut()
        .unwrap()
        .expand(Path::new("nested"));
    rt.state.explorer.selected = Some("nested".into());
    shortcut(&mut rt, 'f', true);
    press(&mut rt, Key::Text("target".into()), false);
    wait_results(&mut rt);
    assert_eq!(rt.state.nav.panel.as_ref().unwrap().results.hits.len(), 1);
    for i in 0..30 {
        fs::write(&note, format!("changed {i}")).unwrap();
    }
    fs::create_dir(a.join("added")).unwrap();
    fs::write(a.join("added/new.md"), "hello").unwrap();
    rt.frame(0.01);
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .find_entry(Path::new("added"))
            .is_none()
    );
    drain_changes(&mut rt);
    wait_results(&mut rt);
    assert!(rt.state.nav.panel.as_ref().unwrap().results.hits.is_empty());
    assert_eq!(
        rt.state.explorer.selected.as_deref(),
        Some(Path::new("nested"))
    );
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .is_expanded(Path::new("nested"))
    );
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .find_entry(Path::new("added/new.md"))
            .is_some()
    );
    fs::rename(a.join("added/new.md"), a.join("moved.md")).unwrap();
    fs::remove_dir_all(a.join("nested")).unwrap();
    drain_changes(&mut rt);
    assert!(rt.state.explorer.selected.is_none());
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .find_entry(Path::new("moved.md"))
            .is_some()
    );
    assert!(rt.state.open_workspace_now(b.clone(), true, false));
    fs::remove_dir_all(a).unwrap();
    drain_changes(&mut rt);
    assert!(rt.state.error.is_none());
    fs::remove_dir_all(&b).unwrap();
    drain_changes(&mut rt);
    assert!(rt.state.error.is_some());
    fs::create_dir(&b).unwrap();
    rt.update(|s, tx| s.refresh_files(tx));
    fs::write(b.join("new.md"), "new").unwrap();
    drain_changes(&mut rt);
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .find_entry(Path::new("new.md"))
            .is_some()
    );
    rt.update(|s, tx| s.close_workspace_now(false, Some(tx)));
    fs::remove_dir_all(root).unwrap();
    drain_changes(&mut rt);
    assert!(rt.state.error.is_none());
}

#[test]
fn watcher_requires_explicit_reload_and_protects_dirty_tabs() {
    use std::fs;
    let dir = isolated_unique("watch-file");
    let file = dir.join("doc.md");
    fs::write(&file, "original").unwrap();
    let mut rt = runtime("");
    rt.poll = Some(App::poll);
    rt.update(|s, tx| assert!(s.open_file(file.clone(), Some(tx))));
    rt.frame(0.);
    rt.state.active_editor_mut().set_selection(1, 4);
    fs::write(&file, "é").unwrap();
    drain_changes(&mut rt);
    assert_eq!(ed(&rt).source(), "original");
    click_key(&mut rt, "reload");
    assert_eq!(ed(&rt).source(), "é");
    assert_eq!(ed(&rt).selection().range(), (0, 0));
    press(&mut rt, Key::Text("mine".into()), false);
    fs::write(&file, "other").unwrap();
    drain_changes(&mut rt);
    assert!(rt.find("external-bar").is_some() && rt.find("reload").is_none());
    rt.update(|s, tx| s.reload_external(tx));
    shortcut(&mut rt, 's', false);
    assert_eq!(ed(&rt).source(), "mineé");
    assert_eq!(fs::read_to_string(&file).unwrap(), "other");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "optimized standalone Rune layout reproduction"]
fn profile_rune_layout() {
    use std::time::Instant;
    for size in [10240, 102400, 1048576] {
        let text = workload::workload(size);
        let edit = TextEdit::new(&text);
        let start = Instant::now();
        let mut rt = Runtime::new(
            edit,
            |s, _| {
                rune::col()
                    .w_full()
                    .h_full()
                    .scroll(Default::default())
                    .child(
                        rune::text_input(s, rune::TextStyle::new(16., 400.))
                            .key("plain")
                            .w_full(),
                    )
            },
            (500., 320.),
            Env::new(false, 1.),
        );
        rt.frame(0.);
        rt.frame(0.);
        eprintln!("bare Rune {} {:?}", text.len(), start.elapsed());
        assert!(rt.find("plain").is_some());
    }
}

#[test]
#[ignore = "optimized session and recovery profile"]
fn profile_session() {
    use std::{fs, time::Instant};
    fn rss() -> String {
        fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find(|s| s.starts_with("VmRSS"))
            .unwrap()
            .into()
    }
    let dir = isolated_unique("profile-session");
    let ws = dir.join("Notes");
    fs::create_dir(&ws).unwrap();
    let note = "abc\n".repeat(1024);
    for i in 0..100 {
        fs::write(ws.join(format!("{i}.md")), &note).unwrap();
    }
    let mut app = session_app(&dir);
    let start = Instant::now();
    assert!(app.open_workspace_now(ws.clone(), false, true));
    eprintln!("workspace + watch {:?}", start.elapsed());
    for i in 0..100 {
        assert!(app.open_file(ws.join(format!("{i}.md")), None));
    }
    app.flush_session();
    drop(app);
    let mut app = session_app(&dir);
    let start = Instant::now();
    assert!(app.open_workspace_now(ws, false, false));
    eprintln!("session load {:?} {}", start.elapsed(), rss());
    assert_eq!(app.docs.len(), 100);
    let start = Instant::now();
    let mut rt = Runtime::new(app, view, (860., 720.), Env::new(false, 1.));
    rt.poll = Some(App::poll);
    rt.frame(0.);
    eprintln!("first frame {:?} {}", start.elapsed(), rss());
    let start = Instant::now();
    for _ in 0..20 {
        rt.update(|s, tx| s.cycle_tab(1, tx));
        rt.frame(0.016);
    }
    eprintln!("switch mean {:?} {}", start.elapsed() / 20, rss());
    rt.update(|s, tx| {
        let start = Instant::now();
        for i in 1..=10000 {
            std::hint::black_box(s.poll_files(i as f64, tx));
        }
        eprintln!("idle watcher mean {:?}", start.elapsed() / 10000);
    });
    let mut recovery = recovery::Recovery::default();
    recovery.init(dir.join("drafts")).unwrap();
    let start = Instant::now();
    for _ in 0..20 {
        recovery
            .write(DocId(1), &rt.state.docs[0].doc, "changed")
            .unwrap();
    }
    eprintln!("checkpoint mean {:?}", start.elapsed() / 20);
    measure_sidebar(&mut rt, "100 tabs");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn session_validates_identity_and_never_follows_replaced_paths() {
    use std::{fs, os::unix::fs::symlink};
    let dir = isolated_unique("session-links");
    let a = dir.join("note.md");
    let b = dir.join("other.md");
    fs::write(&a, "saved").unwrap();
    fs::write(&b, "replacement").unwrap();
    let mut app = session_app(&dir);
    app.open_file(a.clone(), None);
    app.start_session(false);
    app.flush_session();
    drop(app);
    fs::remove_file(&a).unwrap();
    symlink(&b, &a).unwrap();
    let mut app = session_app(&dir);
    app.start_session(true);
    assert!(app.can_reuse_pristine_initial());
    assert!(app.error.is_some());
    drop(app);
    let path = dir.join("state/sessions/standalone/session.json");
    let mut state: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    state["version"] = serde_json::json!(2);
    fs::write(&path, state.to_string()).unwrap();
    let mut app = session_app(&dir);
    app.start_session(true);
    assert!(app.session.is_none() && app.error.is_some());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn window_shortcuts_survive_an_empty_unfocused_shell() {
    let mut rt = runtime("");
    shortcut(&mut rt, 'w', false);
    assert!(rt.state.docs.is_empty());
    rt.update(|_, tx| tx.blur());
    rt.frame(0.);
    rt.update(|s, tx| {
        assert!(tx.focused().is_none());
        assert!(s.unfocused_shortcut(
            &KeyEvent {
                key: Key::Command('t'),
                mods: Mods {
                    ctrl: true,
                    cmd: true,
                    ..Mods::NONE
                }
            },
            tx
        ));
    });
    rt.frame(0.);
    assert_eq!(rt.state.docs.len(), 1);
    assert!(ed(&rt).is_focused());
}

#[test]
fn chrome_fits_and_preserves_reverse_selection_across_appearance_changes() {
    for (width, dark) in [(580., true), (700., false), (1280., true)] {
        let mut app = app_with_source("one **café**");
        app.active_editor_mut().set_selection(11, 6);
        let mut rt = Runtime::new(app, view, (width, 420.), Env::new(dark, 1.));
        rt.frame(0.);
        let selection = ed(&rt).selection();
        let revision = ed(&rt).revision();
        click_key(&mut rt, "theme");
        assert_eq!(rt.state.dark, Some(!dark));
        assert_eq!(
            rt.elements()
                .iter()
                .find(|e| e.key.as_deref() == Some("shell"))
                .unwrap()
                .fill,
            Theme::new(!dark).paper
        );
        assert!(ed(&rt).is_focused());
        assert_eq!(ed(&rt).selection(), selection);
        assert_eq!(ed(&rt).revision(), revision);
        click_key(&mut rt, "sidebar");
        click_key(&mut rt, "find");
        settle_chrome(&mut rt);
        assert!(ed(&rt).search().is_query_focused());
        let elements = rt.elements();
        let rect = |key| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
                .rect
        };
        for group in [
            &[
                "sidebar",
                "file-menu",
                "tab-strip",
                "tab-new",
                "find",
                "hybrid",
                "source",
                "theme",
            ][..],
            &["explorer", "query", "case", "prev", "next", "close"][..],
        ] {
            let mut edge = 0.;
            for key in group {
                let [x, _, w, _] = rect(key);
                assert!(
                    x >= edge - 0.01 && w >= 24. && x + w <= width + 0.01,
                    "{key} at {width} x={x} w={w} previous={edge}"
                );
                edge = x + w;
            }
        }
        assert!(rect("tab-item-1")[2] <= 240.);
        assert_eq!(rect("tab-item-1")[0] - rect("page")[0], 16.);
        assert_eq!(rect("file-controls")[2], rect("explorer")[2]);
        press(&mut rt, Key::Escape, false);
        rt.update(|_, tx| tx.focus("source", true));
        rt.frame(0.);
        press(&mut rt, Key::Tab, false);
        rt.update(|_, tx| assert_eq!(tx.focused(), Some("theme")));
        press(&mut rt, Key::Enter, false);
        assert_eq!(rt.state.dark, Some(dark));
        assert_eq!(ed(&rt).revision(), revision);
    }
}

#[test]
fn file_menu_and_find_restore_writing_focus() {
    let mut rt = runtime("one **café**");
    let revision = ed(&rt).revision();
    click_key(&mut rt, "file-menu");
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("open")));
    press(&mut rt, Key::Down, false);
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("open-folder")));
    press(&mut rt, Key::Escape, false);
    assert!(rt.state.menu.is_none());
    assert!(ed(&rt).is_focused());
    click_key(&mut rt, "find");
    click_key(&mut rt, "find");
    assert!(!ed(&rt).search().is_open());
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).revision(), revision);
}

#[test]
fn context_menu_targets_clicked_file_without_opening_it() {
    let root = isolated_unique("entry-menu");
    std::fs::write(root.join("a.md"), "alpha").unwrap();
    std::fs::write(root.join("b.md"), "beta").unwrap();
    let mut rt = runtime("");
    rt.update(|s, _| assert!(s.open_workspace_now(root.clone(), false, false)));
    rt.frame(0.);
    click_key(&mut rt, "tree-row-0");
    assert_eq!(ed(&rt).source(), "alpha");
    let (x, y) = rt.find("tree-row-1").unwrap();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.);
    click_key(&mut rt, "ws-delete");
    assert_eq!(rt.state.pending, Some(Action::DeleteEntry("b.md".into())));
    assert_eq!(ed(&rt).source(), "alpha");
    assert!(root.join("b.md").exists());
    click_key(&mut rt, "cancel");
    click_key(&mut rt, "workspace-menu");
    click_key(&mut rt, "ws-rename");
    assert!(rt.state.explorer.input.focused);
    assert_eq!(rt.state.explorer.input.text, "b.md");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn compact_workspace_keeps_the_active_tab_and_menu_in_bounds() {
    let root = isolated_unique("narrow-workspace");
    let file = root.join("Long document name that cannot fit in a single tab.md");
    std::fs::write(&file, "abc").unwrap();
    for (width, custom) in [
        (580., false),
        (700., false),
        (860., false),
        (580., true),
        (700., true),
        (860., true),
    ] {
        let mut app = App::default();
        assert!(app.open_workspace_now(root.clone(), false, false));
        if custom {
            app.themes[0].label.size = 16.;
            app.themes[0].label.line_height = 22.;
            app.themes[0].gap = 6.;
        }
        let mut rt = Runtime::new(app, view, (width, 320.), Env::new(false, 1.));
        rt.frame(0.);
        click_key(&mut rt, "tree-row-0");
        rt.frame(0.5);
        let id = rt.state.active.unwrap();
        assert_eq!(active_doc(&rt).path.as_ref(), Some(&file));
        click_key(&mut rt, "workspace-menu");
        let elements = rt.elements();
        let rect = |key: &str| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
                .rect
        };
        let [x, _, w, _] = rect("tab-strip");
        let [tab_left, top, _, height] = rect(&format!("tab-item-{}", id.0));
        assert_eq!(tab_left - rect("page")[0], 16.);
        assert_eq!(height, 32.);
        let center = |[_, y, _, h]: [f32; 4]| y + h / 2.;
        let label = center(rect(&format!("tab-{}", id.0)));
        for key in ["file-menu", "tab-new", "find", "hybrid", "source", "theme"] {
            assert!((center(rect(key)) - label).abs() < 0.01, "{key} at {width}");
        }
        assert!((top + height - rect("page")[1]).abs() < 0.01);
        let [left, _, size, _] = rect(&format!("tab-close-{}", id.0));
        assert!(
            left >= x && left + size <= x + w,
            "{width} {x} {w} {left} {size}"
        );
        let [x, y, w, h] = rect("actions");
        assert!(x >= 0. && x + w <= width && y >= 0. && y + h <= 320.);
        press(&mut rt, Key::Escape, false);
        assert!(ed(&rt).is_focused());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn switching_overflow_tabs_reveals_both_curves_and_close_control() {
    let mut rt = Runtime::new(App::default(), view, (580., 320.), Env::new(true, 1.));
    rt.frame(0.);
    let first = rt.state.active.unwrap();
    for _ in 0..7 {
        shortcut(&mut rt, 't', false);
    }
    let last = rt.state.active.unwrap();
    for id in [last, first, last] {
        rt.update(|s, tx| s.activate_doc(id, tx));
        rt.frame(1. / 60.);
        let elements = rt.elements();
        let rect = |key: &str| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
                .rect
        };
        let [x, _, w, _] = rect("tab-strip");
        let [left, y, width, height] = rect(&format!("tab-item-{}", id.0));
        assert!(
            left >= x + 10. && left + width + 10. <= x + w + 0.01,
            "{x} {w} {left} {width}"
        );
        assert_eq!(y + height, rect("page")[1]);
        assert!(ed(&rt).is_focused());
    }
    click_key(&mut rt, &format!("tab-close-{}", last.0));
    assert!(!rt.state.docs.iter().any(|doc| doc.id == last));
}

#[test]
fn tab_and_explorer_selection_land_with_the_document_on_the_first_frame() {
    let root = isolated_unique("tab-motion");
    std::fs::write(root.join("alpha.md"), "alpha\n".repeat(500)).unwrap();
    std::fs::write(root.join("beta.md"), "beta\n".repeat(500)).unwrap();
    for dark in [false, true] {
        let mut app = App::default();
        assert!(app.open_workspace_now(root.clone(), false, false));
        let mut rt = Runtime::new(app, view, (900., 440.), Env::new(dark, 1.));
        rt.frame(0.);
        click_key(&mut rt, "tree-row-0");
        click_key(&mut rt, "tree-row-1");
        rt.frame(1.);
        let theme = Theme::new(dark);
        // Alternate pointer and keyboard without waiting for any transition.
        for i in [0, 1, 0, 1] {
            if i == 0 {
                click_key(&mut rt, "tab-1");
            } else {
                press_key_mods(
                    &mut rt,
                    Key::Tab,
                    Mods {
                        ctrl: true,
                        ..Mods::NONE
                    },
                );
            }
            let elements = rt.elements();
            let fill = |key: &str| {
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(key))
                    .unwrap()
                    .fill
            };
            assert!(ed(&rt).source().starts_with(["alpha", "beta"][i]));
            assert_eq!(fill(&format!("tab-item-{}", i + 1)), theme.paper);
            assert_eq!(fill(&format!("tab-item-{}", 2 - i)).a, 0.);
            assert_eq!(fill(&format!("tree-row-{i}")), theme.selection);
            assert_eq!(fill(&format!("tree-row-{}", 1 - i)), theme.wash);
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn dirty_indicator_does_not_shift_other_tabs() {
    let mut rt = runtime("");
    shortcut(&mut rt, 't', false);
    click_key(&mut rt, "tab-1");
    let before = rt.find("tab-2").unwrap();
    press(&mut rt, Key::Text("a".into()), false);
    assert!(rt.state.active_dirty());
    assert_eq!(rt.find("tab-2").unwrap(), before);
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.find("tab-2").unwrap(), before);
}

#[test]
fn live_theme_preserves_edit_and_reverse_selection() {
    let mut rt = runtime("");
    press(&mut rt, Key::Text("éabc".into()), false);
    rt.update(|s, _| {
        s.themes[1].body = s.themes[1].body.mono().lh(32.);
        s.themes[1].width = 400.;
        s.active_editor_mut().set_selection(5, 2);
    });
    rt.frame(0.);
    let before = (
        ed(&rt).revision(),
        ed(&rt).selection(),
        rt.state.active_dirty(),
    );
    shortcut(&mut rt, 'k', true);
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).source(), "éabc");
    assert_eq!(
        before,
        (
            ed(&rt).revision(),
            ed(&rt).selection(),
            rt.state.active_dirty()
        )
    );
    shortcut(&mut rt, 'j', true);
    assert_eq!(rt.state.dark, None);
    rt.set_system_dark(true);
    rt.frame(0.5);
    assert_eq!(
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("editor"))
            .unwrap()
            .rect[2],
        400.
    );
    press(&mut rt, Key::Function(5), true);
    assert_eq!(rt.state.themes[1], Theme::new(true));
    assert_eq!(
        before,
        (
            ed(&rt).revision(),
            ed(&rt).selection(),
            rt.state.active_dirty()
        )
    );
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "");
}

#[test]
fn theme_files_merge_without_following_links_or_repairing_bad_data() {
    use std::{fs, os::unix::fs::symlink};
    let dir = isolated_unique("theme-files");
    let ws = dir.join(".runic");
    fs::create_dir(&ws).unwrap();
    fs::write(dir.join("light.toml"), "version=1\nwidth=700\ngutter=18").unwrap();
    let local = ws.join("light.toml");
    fs::write(&local, "version=1\nwidth=600").unwrap();
    let (mut config, _) = ConfigStore::with_paths(dir.join("config.toml"), dir.join("state.json"));
    config.load_workspace(&dir);
    let ([light, dark], warnings) = config.themes();
    assert!(warnings.is_empty());
    assert_eq!((light.width, light.gutter), (600., 18.));
    assert_eq!(dark, Theme::new(true));
    fs::write(&local, "version=42").unwrap();
    let ([light, _], warnings) = config.themes();
    assert_eq!(light.width, 700.);
    assert!(warnings[0].contains("light.toml"));
    assert_eq!(fs::read_to_string(&local).unwrap(), "version=42");
    symlink(dir.join("light.toml"), ws.join("dark.toml")).unwrap();
    assert_eq!(config.themes().1.len(), 2);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dirty_cache_and_session_snapshot_match_stay_exact() {
    use std::fs;
    let dir = isolated_unique("dirty-and-snap");
    let note = dir.join("note.md");
    fs::write(&note, "hello").unwrap();

    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_file(note.clone(), Some(tx)));
    });
    rt.frame(0.);
    assert!(!rt.state.active_dirty());

    // Edit -> dirty; undo back to saved bytes -> clean; redo -> dirty.
    press(&mut rt, Key::Text("!".into()), false);
    assert!(rt.state.active_dirty());
    shortcut(&mut rt, 'z', false);
    assert!(!rt.state.active_dirty());
    shortcut(&mut rt, 'z', true);
    assert!(rt.state.active_dirty());

    // Saving bumps saved_gen and clears dirty cache immediately.
    shortcut(&mut rt, 's', false);
    assert!(!rt.state.active_dirty());

    // Deleting an open clean/dirty file clears saved baseline via clear_saved().
    rt.state.active_doc_mut().unwrap().doc.clear_saved();
    assert!(rt.state.active_dirty());

    // Verify session matches_snapshot skips redundant writes and flushes on every change.
    let mut app = session_app(&dir);
    assert!(app.open_file(note.clone(), None));
    app.start_session(false);
    app.flush_session();
    let session_path = dir.join("state/sessions/standalone/session.json");
    let first_bytes = fs::read(&session_path).unwrap();
    // Repeating flush_session when unchanged hits the zero-allocation fast path.
    app.flush_session();
    assert_eq!(fs::read(&session_path).unwrap(), first_bytes);

    // Changing caret position invalidates matches_snapshot and flushes.
    app.active_editor_mut().set_caret(3);
    app.flush_session();
    let second_bytes = fs::read(&session_path).unwrap();
    assert_ne!(second_bytes, first_bytes);

    // Changing scroll offset invalidates matches_snapshot and flushes.
    app.active_doc().unwrap().scroll.set((0., 120.));
    app.flush_session();
    let third_bytes = fs::read(&session_path).unwrap();
    assert_ne!(third_bytes, second_bytes);

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn appearance_switches_merge_independently() {
    use config::{ConfigLayer, EffectiveConfig};
    let parse = |body: &str| ConfigLayer::parse_toml(&format!("version=1\n[appearance]\n{body}"));
    let global = parse("motion=false\neffects=false").unwrap();
    let local = parse("effects=true").unwrap();
    for layer in [&global, &local] {
        assert_eq!(&ConfigLayer::parse_toml(&layer.to_toml()).unwrap(), layer);
    }
    let settings = EffectiveConfig::resolve(Some(&global), Some(&local));
    assert!(!settings.motion && settings.effects);
    assert!(parse("motion='false'").is_err());
    assert!(parse("effects=1").is_err());
}

fn settle_chrome(rt: &mut Runtime<App>) {
    for _ in 0..60 {
        rt.frame(1. / 60.);
        if !rt.animating() {
            return;
        }
    }
    panic!("chrome still animating after one second");
}

#[test]
fn interrupt_sidebar_and_change_motion_while_editing() {
    let mut rt = runtime("café");
    let revision = ed(&rt).revision();
    let sidebar = |rt: &Runtime<App>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("explorer"))
            .unwrap()
            .rect[0]
    };
    let toggle = |rt: &mut Runtime<App>| press(rt, Key::Command('b'), true);
    toggle(&mut rt);
    rt.frame(0.04);
    assert!(sidebar(&rt) < 0.);
    toggle(&mut rt);
    assert!(!rt.state.explorer.visible);
    toggle(&mut rt);
    rt.set_viewport((880., 540.), 1.);
    rt.set_system_reduced_motion(true);
    rt.frame(0.016);
    settle_chrome(&mut rt);
    assert_eq!(sidebar(&rt), 0.);
    toggle(&mut rt);
    toggle(&mut rt);
    assert_eq!(sidebar(&rt), 0.);
    assert!(!rt.animating());
    rt.set_system_reduced_motion(false);
    rt.frame(0.016);
    toggle(&mut rt);
    settle_chrome(&mut rt);
    toggle(&mut rt);
    assert!(sidebar(&rt) < 0.);
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).revision(), revision);
    press(&mut rt, Key::Text("東".into()), false);
    assert_eq!(ed(&rt).revision(), revision + 1);
    assert!(ed(&rt).source().contains('東'));
    settle_chrome(&mut rt);
}

#[test]
fn open_menu_reacts_to_blur_policy_and_static_config() {
    let mut rt = runtime("a");
    let menu = |rt: &Runtime<App>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("actions"))
            .unwrap()
    };
    click_key(&mut rt, "file-menu");
    settle_chrome(&mut rt);
    assert!(menu(&rt).backdrop_blur > 0.);
    rt.set_blur_policy(rune::BlurPolicy::Disabled);
    rt.frame(0.016);
    assert_eq!(menu(&rt).backdrop_blur, 0.);
    assert_eq!(menu(&rt).fill, Theme::new(false).paper);
    rt.set_blur_policy(rune::BlurPolicy::Always);
    rt.set_system_reduced_transparency(true);
    rt.frame(0.016);
    assert_eq!(menu(&rt).fill, Theme::new(false).paper);
    press(&mut rt, Key::Escape, false);
    settle_chrome(&mut rt);
    rt.set_system_reduced_transparency(false);
    rt.update(|s, _| {
        s.config.global = config::LayerStatus::Loaded(config::ConfigLayer {
            effects: Some(false),
            ..Default::default()
        })
    });
    rt.frame(0.);
    click_key(&mut rt, "file-menu");
    assert_eq!(menu(&rt).backdrop_blur, 0.);
    assert_eq!(menu(&rt).opacity, 1.);
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("open")));
}

#[test]
#[ignore = "release motion frame timings"]
fn profile_window_motion() {
    for size in [10240, 1048576] {
        let mut rt = runtime(&workload::workload(size));
        rt.set_viewport((860., 640.), 1.);
        rt.frame(0.);
        measure_sidebar(&mut rt, &format!("{size}"));
    }
}

fn measure_sidebar(rt: &mut Runtime<App>, fixture: &str) {
    use std::time::Instant;
    let mut frames = Vec::new();
    let mut dispatch = Vec::new();
    for i in 0..8 {
        let start = Instant::now();
        press(rt, Key::Command('b'), true);
        dispatch.push(start.elapsed());
        for _ in 0..if i < 4 { 4 } else { 60 } {
            if !rt.animating() {
                break;
            }
            let start = Instant::now();
            rt.frame(1. / 60.);
            frames.push(start.elapsed());
        }
    }
    assert!(!rt.animating());
    assert!(!frames.is_empty());
    frames.sort();
    dispatch.sort();
    eprintln!(
        "sidebar {fixture} key+frame median {:?} max {:?}, {} ticks median {:?} p95 {:?} max {:?}",
        dispatch[4],
        dispatch[7],
        frames.len(),
        frames[frames.len() / 2],
        frames[frames.len() * 95 / 100],
        frames.last().unwrap()
    );
}

#[test]
fn memoized_tab_press_follows_live_motion_policy() {
    let mut rt = runtime("original");
    for (motion, reduced) in [(true, false), (false, false), (true, true), (true, false)] {
        rt.set_system_reduced_motion(reduced);
        rt.update(|s, _| {
            s.config.global = config::LayerStatus::Loaded(config::ConfigLayer {
                motion: Some(motion),
                ..Default::default()
            })
        });
        rt.frame(0.);
        let (x, y) = rt.find("tab-1").unwrap();
        rt.pointer_down(x, y);
        rt.frame(0.04);
        let tab = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("tab-1"))
            .unwrap();
        assert_eq!(tab.scale < 1., motion && !reduced);
        rt.pointer_up(x, y);
        settle_chrome(&mut rt);
        assert!(ed(&rt).is_focused());
        assert_eq!(ed(&rt).source(), "original");
    }
}

#[test]
fn create_and_rename_at_selected_row() {
    let dir = isolated_unique("instant-create");
    std::fs::write(dir.join("Untitled.md"), "keep").unwrap();
    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_workspace_now(dir.clone(), false, false));
        s.start_create_file(tx);
    });
    rt.frame(0.);
    assert!(dir.join("Untitled 2.md").exists());
    assert!(ed(&rt).is_focused());
    press(&mut rt, Key::Function(2), false);
    assert_eq!(rt.state.explorer.input.range(), (0, 10));
    press(&mut rt, Key::Text("café".into()), false);
    press(&mut rt, Key::Enter, false);
    assert!(dir.join("café.md").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("Untitled.md")).unwrap(),
        "keep"
    );
    press(&mut rt, Key::Function(2), false);
    press(&mut rt, Key::Escape, false);
    assert!(rt.state.explorer.inline.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn settings_window_resolves_layers_and_preserves_user_files() {
    let root = isolated_unique("settings");
    let ws = root.join("workspace");
    std::fs::create_dir_all(&ws).unwrap();
    let global = root.join("config.toml");
    std::fs::write(&global, "version=1\n[editor]\nwriting_size=18\n").unwrap();
    let mut app = app_with_source("**abc**");
    app.config = ConfigStore::with_paths(global.clone(), root.join("state.json")).0;
    assert!(app.open_workspace_now(ws.clone(), false, false));
    let mut rt = Runtime::new(app, settings::view, (760., 560.), Env::new(false, 2.));
    rt.frame(0.);
    click_key(&mut rt, "scope-workspace");
    click_key(&mut rt, "Editor");
    click_key(&mut rt, "writing_size-true");
    assert_eq!(rt.state.themes[0].body.size, 19.);
    assert_eq!(rt.state.themes[1].body.size, 19.);
    let path = ws.join(".runic/config.toml");
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("writing_size = 19")
    );
    click_key(&mut rt, "reset-Writing size");
    assert_eq!(rt.state.themes[0].body.size, 18.);
    click_key(&mut rt, "mode");
    click_key(&mut rt, "reset-category");
    assert_eq!(rt.state.mode, Mode::Hybrid);
    std::fs::write(&path, "malformed").unwrap();
    click_key(&mut rt, "mode");
    assert_eq!(std::fs::read_to_string(path).unwrap(), "malformed");
    assert_eq!(rt.state.mode, Mode::Hybrid);
    assert!(config::ConfigLayer::parse_toml("version=1\neditor.width=0").is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkbox_hit_uses_source_byte_and_one_undo() {
    let mut rt = runtime("hello\n- [ ] café\n");
    let (x, y) = point(&mut rt, 0);
    let position = ed(&rt).selection();
    let rev = ed(&rt).revision();
    rt.pointer_down(x + 6., y + 28.);
    rt.pointer_up(x + 6., y + 28.);
    rt.frame(0.);
    assert_eq!(ed(&rt).source(), "hello\n- [x] café\n");
    assert_eq!(ed(&rt).selection(), position);
    assert_eq!(ed(&rt).revision(), rev + 1);
    shortcut(&mut rt, 'z', false);
    assert_eq!(ed(&rt).source(), "hello\n- [ ] café\n");
}

#[test]
fn find_can_reverse_during_entry_and_reduce_motion() {
    let mut rt = runtime("hello");
    let opacity = |rt: &Runtime<App>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("find-bar"))
            .unwrap()
            .opacity
    };
    shortcut(&mut rt, 'f', false);
    rt.frame(0.035);
    assert!(ed(&rt).search().is_query_focused());
    assert!(opacity(&rt) > 0. && opacity(&rt) < 1.);
    press(&mut rt, Key::Escape, false);
    assert!(ed(&rt).is_focused());
    shortcut(&mut rt, 'f', false);
    press(&mut rt, Key::Text("he".into()), false);
    settle_chrome(&mut rt);
    assert_eq!(ed(&rt).search().matches().len(), 1);
    assert_eq!(opacity(&rt), 1.);
    press(&mut rt, Key::Escape, false);
    settle_chrome(&mut rt);
    rt.set_system_reduced_motion(true);
    shortcut(&mut rt, 'f', false);
    assert_eq!(opacity(&rt), 1.);
}

#[test]
fn explorer_selected_label_edits_folder_without_replacing_a_collision() {
    let dir = isolated_unique("folder-label");
    std::fs::create_dir(dir.join("Untitled Folder")).unwrap();
    let mut rt = runtime("");
    rt.update(|s, tx| {
        assert!(s.open_workspace_now(dir.clone(), false, false));
        s.start_create_dir(tx);
    });
    rt.frame(0.);
    assert_eq!(rt.state.explorer.input.text, "Untitled Folder 2");
    press(&mut rt, Key::Escape, false);
    click_key(&mut rt, "tree-row-1");
    assert!(rt.state.explorer.input.focused);
    press(&mut rt, Key::Text("Untitled Folder".into()), false);
    press(&mut rt, Key::Enter, false);
    assert!(rt.state.error.is_some());
    assert!(dir.join("Untitled Folder 2").is_dir());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preferences_refuse_equivalent_external_rewrites_and_creation_races() {
    let root = isolated_unique("preference-races");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("config.toml");
    let (mut store, _) = config::ConfigStore::with_paths(path.clone(), root.join("state"));
    for bytes in ["version = 1\n", "version = 1\n# user note\n"] {
        std::fs::write(&path, bytes).unwrap();
        assert!(
            store
                .update_preference(false, |l| l.motion = Some(false))
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bytes);
        assert!(store.effective().motion);
        assert!(store.reload_global().is_none());
    }
    store
        .update_preference(false, |l| l.motion = Some(false))
        .unwrap();
    assert!(!store.effective().motion);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn accessible_actions_and_selection_are_distinct() {
    let rt = runtime("draft");
    let tree = rt.accessibility_tree();
    let node = |key: &str| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.author_id() == Some(key))
            .unwrap()
            .1
            .clone()
    };
    assert!(node("settings").toggled().is_none());
    assert!(node("find").toggled().is_some());
    assert!(tree.nodes.iter().any(|(_, n)| n.is_selected() == Some(true)
        && n.description() == Some("Unsaved edits")));

    let mut prefs = Runtime::new(
        App::default(),
        settings::view,
        (760., 560.),
        Env::new(false, 1.5),
    );
    prefs.frame(0.);
    let tree = prefs.accessibility_tree();
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.author_id() == Some("restore") && n.toggled().is_some())
    );
}

#[test]
fn settings_step_from_rendered_line_height() {
    let root = isolated_unique("line-height");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("config.toml");
    std::fs::write(
        &path,
        "version=1\n[editor]\nwriting_height=16\nmono_size=30\n",
    )
    .unwrap();
    let mut app = app_with_source("**unchanged**");
    app.config = ConfigStore::with_paths(path, root.join("state")).0;
    app.apply_effective_config(false);
    let revision = app.active_doc().unwrap().editor.revision();
    let mut rt = Runtime::new(app, settings::view, (660., 450.), Env::new(false, 2.));
    rt.frame(0.);
    click_key(&mut rt, "Editor");
    assert_eq!(rt.state.themes[0].body.line_height, 30.);
    click_key(&mut rt, "writing_height-true");
    assert_eq!(rt.state.config.effective().writing_height, Some(31));
    assert_eq!(ed(&rt).revision(), revision);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "release interaction timings with durable preferences"]
fn profile_interactions() {
    use std::time::Instant;
    fn sample(name: &str, mut action: impl FnMut()) {
        let mut times = Vec::new();
        for _ in 0..20 {
            let start = Instant::now();
            action();
            times.push(start.elapsed());
        }
        times.sort();
        eprintln!(
            "{name} median {:?} p95 {:?} max {:?}",
            (times[9] + times[10]) / 2,
            times[18],
            times[19]
        );
    }
    let source = workload::workload(102400);
    let mut rt = runtime(&source);
    let root = isolated_unique("profile-interactions");
    rt.state.config = ConfigStore::with_paths(root.join("config.toml"), root.join("state")).0;
    sample("scroll", || {
        rt.wheel(150., 120., -100.);
        rt.frame(1. / 60.);
    });
    assert!(rt.scroll_offset_f64("page").unwrap().1 > 0.);
    sample("theme", || click_key(&mut rt, "theme"));
    assert_eq!(ed(&rt).source(), source);
    let mut prefs = Runtime::new(rt.state, settings::view, (760., 560.), Env::new(false, 1.));
    prefs.frame(0.);
    click_key(&mut prefs, "Editor");
    let mut more = false;
    sample("settings", || {
        more = !more;
        click_key(
            &mut prefs,
            if more {
                "writing_size-true"
            } else {
                "writing_size-false"
            },
        );
    });
    assert_eq!(prefs.state.config.effective().writing_size, Some(17));
    assert_eq!(ed(&prefs).source(), source);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn inline_rename_cancels_on_outside_click_with_single_click_action_and_flat_rows() {
    let root = isolated_unique("inline-rename-dismiss");
    std::fs::write(root.join("alpha.md"), "alpha body").unwrap();
    std::fs::write(root.join("beta.md"), "beta body").unwrap();
    let mut app = App::default();
    assert!(app.open_workspace_now(root.clone(), false, false));
    let mut rt = Runtime::new(app, view, (900., 520.), Env::new(false, 1.));
    rt.frame(0.);

    // Open alpha.md so it is active, and verify flat full-width row geometry.
    click_key(&mut rt, "tree-row-0");
    assert_eq!(ed(&rt).source(), "alpha body");
    let row0 = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("tree-row-0"))
        .unwrap();
    assert_eq!(row0.rect[0], 0.);
    assert_eq!(row0.rect[2], 240.);
    assert_eq!(row0.rect[3], 28.);

    // Start inline rename on alpha.md and type uncommitted text.
    press(&mut rt, Key::Function(2), false);
    assert!(rt.state.explorer.inline.is_some());
    assert!(rt.state.explorer.input.focused);
    press(&mut rt, Key::Text("renamed-temp".into()), false);
    let rename_row = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("tree-row-0"))
        .unwrap();
    assert_eq!(rename_row.rect[0], 0.);
    assert_eq!(rename_row.rect[2], 240.);
    assert_eq!(rename_row.rect[3], 28.);

    // 1. Clicking the document ends rename, discards uncommitted text, and focuses editor in one click.
    click_key(&mut rt, "editor");
    assert!(rt.state.explorer.inline.is_none());
    assert!(!rt.state.explorer.input.focused);
    assert!(ed(&rt).is_focused());
    assert!(root.join("alpha.md").exists());
    assert!(!root.join("renamed-temp.md").exists());

    // 2. Clicking another file in the explorer cancels rename and opens it on the first click.
    press(&mut rt, Key::Function(2), false);
    press(&mut rt, Key::Text("unsaved-name".into()), false);
    assert!(rt.state.explorer.inline.is_some());
    click_key(&mut rt, "tree-row-1");
    assert!(rt.state.explorer.inline.is_none());
    assert_eq!(ed(&rt).source(), "beta body");
    assert!(root.join("alpha.md").exists());

    // 3. Clicking a toolbar button (Find) cancels rename and opens Find in one click.
    press(&mut rt, Key::Function(2), false);
    press(&mut rt, Key::Text("other".into()), false);
    click_key(&mut rt, "find");
    assert!(rt.state.explorer.inline.is_none());
    assert!(ed(&rt).search().is_open());
    assert!(ed(&rt).search().is_query_focused());
    press(&mut rt, Key::Escape, false);

    // 4. Clicking another tab cancels rename and switches tabs on the first click.
    press(&mut rt, Key::Function(2), false);
    press(&mut rt, Key::Text("tab-cancel".into()), false);
    let tab0 = rt.state.docs[0].id;
    click_key(&mut rt, &format!("tab-{}", tab0.0));
    assert!(rt.state.explorer.inline.is_none());
    assert_eq!(rt.state.active, Some(tab0));
    assert_eq!(ed(&rt).source(), "alpha body");

    // 5. Clicking empty space in the explorer blurs and cancels rename without leaving stale state.
    press(&mut rt, Key::Function(2), false);
    press(&mut rt, Key::Text("blur-cancel".into()), false);
    assert!(rt.state.explorer.inline.is_some());
    rt.pointer_down(120., 400.);
    rt.pointer_up(120., 400.);
    rt.frame(1. / 60.);
    assert!(rt.state.explorer.inline.is_none());
    assert!(!rt.state.explorer.input.focused);
    assert!(root.join("alpha.md").exists());

    // 6. Clicking a sidebar action (Find file) cancels rename and opens quick-open in one click.
    press(&mut rt, Key::Function(2), false);
    click_key(&mut rt, "ws-files");
    assert!(rt.state.explorer.inline.is_none());
    assert!(rt.state.nav.panel.is_some());
    press(&mut rt, Key::Escape, false);
    assert!(rt.state.nav.panel.is_none());

    // 7. External deletion clears stale rename state on refresh.
    press(&mut rt, Key::Function(2), false);
    assert!(rt.state.explorer.inline.is_some());
    std::fs::remove_file(root.join("alpha.md")).unwrap();
    rt.update(|s, tx| s.refresh_files(tx));
    rt.frame(0.);
    assert!(rt.state.explorer.inline.is_none());

    // 8. Sidebar dismissal clears stale rename state.
    rt.update(|s, tx| {
        s.explorer.selected = Some(PathBuf::from("beta.md"));
        s.start_rename_selected(tx);
    });
    rt.frame(0.);
    assert!(rt.state.explorer.inline.is_some());
    click_key(&mut rt, "sidebar");
    assert!(!rt.state.explorer.visible);
    assert!(rt.state.explorer.inline.is_none());

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn search_palettes_have_perimeter_borders_and_tab_close_geometry_across_themes_and_scales() {
    let root = isolated_unique("palette-border-and-close");
    std::fs::write(root.join("note.md"), "# Note\n\nSearchable body text.").unwrap();
    for (dark, custom, effects_on, scale) in [
        (false, false, true, 1.0_f32),
        (true, false, true, 1.5_f32),
        (false, true, false, 2.0_f32),
    ] {
        let mut app = App::default();
        if !effects_on {
            app.config.global = config::LayerStatus::Loaded(config::ConfigLayer {
                effects: Some(false),
                ..Default::default()
            });
        }
        assert!(app.open_workspace_now(root.clone(), false, false));
        if custom {
            app.themes[0].paper = rune::Color::srgb(0xf4f7fb);
            app.themes[0].ink = rune::Color::srgb(0x1f2836);
        }
        let expected_theme = app.themes[dark as usize];
        let mut rt = Runtime::new(app, view, (900., 600.), Env::new(dark, scale));
        rt.frame(0.);
        click_key(&mut rt, "tree-row-0");
        let id = rt.state.active.unwrap();
        let elements = rt.elements();
        let close = elements
            .iter()
            .find(|e| e.key.as_deref() == Some(&format!("tab-close-{}", id.0)))
            .unwrap();
        assert_eq!(close.rect[2], 26.);
        assert_eq!(close.rect[3], 26.);

        for (key, shift) in [('p', false), ('f', true)] {
            shortcut(&mut rt, key, shift);
            settle_chrome(&mut rt);
            let nav = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("navigator"))
                .unwrap();
            assert_eq!(
                nav.border_color,
                Some(themes::Effects::surface_border(expected_theme))
            );
            assert!(nav.radius > 0.);
            rt.update(|_, tx| assert_eq!(tx.focused(), Some("workspace-query")));
            press(&mut rt, Key::Escape, false);
            settle_chrome(&mut rt);
            assert!(rt.state.nav.panel.is_none());
            assert!(ed(&rt).is_focused());
        }

        // Local Find bar also carries the subtle perimeter border.
        shortcut(&mut rt, 'f', false);
        settle_chrome(&mut rt);
        let find_bar = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("find-bar"))
            .unwrap();
        assert_eq!(
            find_bar.border_color,
            Some(themes::Effects::surface_border(expected_theme))
        );
        press(&mut rt, Key::Escape, false);
        assert!(ed(&rt).is_focused());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn confirmation_dialog_is_modal_keeps_document_stationary_and_defaults_safely() {
    let root = isolated_unique("modal-confirm");
    std::fs::write(root.join("alpha.md"), "alpha").unwrap();
    let mut app = App::default();
    assert!(app.open_workspace_now(root.clone(), false, false));
    let mut rt = Runtime::new(app, view, (900., 600.), Env::new(true, 1.));
    rt.frame(0.);
    click_key(&mut rt, "tree-row-0");
    press(&mut rt, Key::Text("!".into()), false);
    assert!(rt.state.active_dirty());

    let page_before = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("page"))
        .unwrap()
        .rect;

    // 1. Dirty CloseTab opens alertdialog over mounted stationary document and defaults to Save.
    shortcut(&mut rt, 'w', false);
    settle_chrome(&mut rt);
    let elements = rt.elements();
    let page_during = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("page"))
        .unwrap()
        .rect;
    assert_eq!(page_before, page_during);
    let dialog = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("confirm-dialog"))
        .unwrap();
    assert_eq!(dialog.role, "alertdialog");
    assert!(dialog.border_color.is_some());
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("save-close")));

    // Clicking outside the dialog card on the backdrop must NOT discard or dismiss.
    rt.pointer_down(10., 10.);
    rt.pointer_up(10., 10.);
    rt.frame(1. / 60.);
    assert!(rt.state.pending.is_some());
    assert_eq!(ed(&rt).source(), "!alpha");

    // Background shortcuts must not execute behind the modal.
    shortcut(&mut rt, 't', false);
    assert_eq!(rt.state.docs.len(), 1);
    assert!(rt.state.pending.is_some());

    // Tab traversal stays trapped inside the modal dialog buttons.
    for _ in 0..5 {
        press(&mut rt, Key::Tab, false);
        rt.update(|_, tx| {
            assert!(
                matches!(tx.focused(), Some("save-close" | "discard" | "cancel")),
                "focus escaped modal: {:?}",
                tx.focused()
            );
        });
    }

    // Escape cancels and restores editor focus without losing edits.
    press(&mut rt, Key::Escape, false);
    settle_chrome(&mut rt);
    assert!(rt.state.pending.is_none());
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).source(), "!alpha");

    // 2. Quit dialog defaults to Cancel (never destructive); pressing Enter cancels safely.
    shortcut(&mut rt, 'q', false);
    settle_chrome(&mut rt);
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("cancel")));
    press(&mut rt, Key::Enter, false);
    settle_chrome(&mut rt);
    assert!(rt.state.pending.is_none());
    assert!(ed(&rt).is_focused());
    assert_eq!(ed(&rt).source(), "!alpha");

    // 3. Delete dialog opened from explorer-tree restores focus to explorer-tree on Escape.
    press(&mut rt, Key::Function(6), false);
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("explorer-tree")));
    press(&mut rt, Key::Delete, false);
    settle_chrome(&mut rt);
    assert!(matches!(rt.state.pending, Some(Action::DeleteEntry(_))));
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("cancel")));
    press(&mut rt, Key::Escape, false);
    settle_chrome(&mut rt);
    assert!(rt.state.pending.is_none());
    assert!(root.join("alpha.md").exists());
    rt.update(|_, tx| assert_eq!(tx.focused(), Some("explorer-tree")));

    // 4. Reduced motion lands dialog immediately at opacity 1.
    rt.set_system_reduced_motion(true);
    press(&mut rt, Key::Delete, false);
    let dialog = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("confirm-dialog"))
        .unwrap();
    assert_eq!(dialog.opacity, 1.);
    press(&mut rt, Key::Escape, false);

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn explorer_drag_and_drop_moves_files_confirms_non_empty_folders_and_guards_races() {
    let root = isolated_unique("explorer-dnd");
    std::fs::create_dir_all(root.join("alpha/nested")).unwrap();
    std::fs::create_dir_all(root.join("empty_dir")).unwrap();
    std::fs::create_dir_all(root.join("hidden_only")).unwrap();
    std::fs::write(root.join("hidden_only/.secret"), "hidden").unwrap();
    std::fs::create_dir_all(root.join("non_md_only")).unwrap();
    std::fs::write(root.join("non_md_only/data.txt"), "plain").unwrap();
    std::fs::create_dir_all(root.join("target")).unwrap();
    std::fs::write(root.join("alpha/note.md"), "alpha note").unwrap();
    std::fs::write(root.join("loose.md"), "loose body").unwrap();

    let canonical = std::fs::canonicalize(&root).unwrap();
    let mut app = App::default();
    assert!(app.open_workspace_now(root.clone(), false, false));
    let mut rt = Runtime::new(app, view, (900., 600.), Env::new(false, 1.));
    rt.frame(0.);

    // Open loose.md and make it dirty to verify buffer, undo history, and path remapping survive drag.
    let loose_row = |rt: &Runtime<App>, name: &str| {
        let rows = rt.state.workspace.as_ref().unwrap().visible_rows();
        let idx = rows.iter().position(|r| r.rel == Path::new(name)).unwrap();
        format!("tree-row-{idx}")
    };
    let drag_row_to_key = |rt: &mut Runtime<App>, from_key: &str, to_key: &str| {
        let (fx, fy) = rt.find(from_key).unwrap();
        let (tx, ty) = rt.find(to_key).unwrap();
        rt.pointer_down(fx, fy);
        rt.frame(1. / 60.);
        // Cross the 6pt drag threshold before moving to destination.
        rt.pointer_move(fx + 10., fy);
        rt.frame(1. / 60.);
        rt.pointer_move(tx, ty);
        rt.frame(1. / 60.);
        rt.pointer_up(tx, ty);
        rt.frame(1. / 60.);
    };

    let loose_key = loose_row(&rt, "loose.md");
    click_key(&mut rt, &loose_key);
    press(&mut rt, Key::Text("DIRTY ".into()), false);
    assert_eq!(ed(&rt).source(), "DIRTY loose body");
    assert!(rt.state.active_dirty());

    // 1. Drag dirty file loose.md onto folder "target" -> immediate move preserving dirty buffer & undo.
    let from = loose_row(&rt, "loose.md");
    let to = loose_row(&rt, "target");
    drag_row_to_key(&mut rt, &from, &to);
    assert!(rt.state.pending.is_none());
    assert!(canonical.join("target/loose.md").is_file());
    assert!(!canonical.join("loose.md").exists());
    assert_eq!(
        active_doc(&rt).path.as_deref(),
        Some(canonical.join("target/loose.md").as_path())
    );
    assert_eq!(ed(&rt).source(), "DIRTY loose body");
    assert!(rt.state.active_dirty());
    assert!(ed(&rt).can_undo());

    // 2. Drag target/loose.md back to workspace root via ws-files-header -> moves to root immediately.
    let from = loose_row(&rt, "target/loose.md");
    drag_row_to_key(&mut rt, &from, "ws-files-header");
    assert!(canonical.join("loose.md").is_file());
    assert!(!canonical.join("target/loose.md").exists());
    assert_eq!(
        active_doc(&rt).path.as_deref(),
        Some(canonical.join("loose.md").as_path())
    );

    // 3. Drag empty folder "empty_dir" into "target" -> immediate move (no confirmation).
    let from = loose_row(&rt, "empty_dir");
    let to = loose_row(&rt, "target");
    drag_row_to_key(&mut rt, &from, &to);
    assert!(rt.state.pending.is_none());
    assert!(canonical.join("target/empty_dir").is_dir());

    // 4. Dragging a folder containing ONLY hidden files ("hidden_only") MUST prompt confirmation!
    let from = loose_row(&rt, "hidden_only");
    let to = loose_row(&rt, "target");
    drag_row_to_key(&mut rt, &from, &to);
    settle_chrome(&mut rt);
    assert_eq!(
        rt.state.pending,
        Some(Action::MoveEntry {
            source: PathBuf::from("hidden_only"),
            dest_dir: PathBuf::from("target"),
        })
    );
    // Cancel leaves filesystem untouched.
    press(&mut rt, Key::Escape, false);
    settle_chrome(&mut rt);
    assert!(canonical.join("hidden_only/.secret").is_file());
    assert!(!canonical.join("target/hidden_only").exists());

    // 5. Dragging a folder containing ONLY non-Markdown files ("non_md_only") MUST prompt confirmation,
    //    and confirming moves it!
    let from = loose_row(&rt, "non_md_only");
    let to = loose_row(&rt, "target");
    drag_row_to_key(&mut rt, &from, &to);
    settle_chrome(&mut rt);
    assert_eq!(
        rt.state.pending,
        Some(Action::MoveEntry {
            source: PathBuf::from("non_md_only"),
            dest_dir: PathBuf::from("target"),
        })
    );
    click_key(&mut rt, "confirm-move");
    assert!(canonical.join("target/non_md_only/data.txt").is_file());
    assert!(!canonical.join("non_md_only").exists());

    // 6. Invalid drop: dragging folder "alpha" into its descendant "alpha/nested" is rejected (no-op).
    rt.update(|s, _| s.workspace.as_mut().unwrap().expand(Path::new("alpha")));
    rt.frame(1. / 60.);
    let from = loose_row(&rt, "alpha");
    let to = loose_row(&rt, "alpha/nested");
    drag_row_to_key(&mut rt, &from, &to);
    assert!(rt.state.pending.is_none());
    assert!(canonical.join("alpha/nested").is_dir());
    assert!(canonical.join("alpha/note.md").is_file());

    // 7. Escape mid-drag cancels without mutating filesystem.
    let (fx, fy) = rt.find(&loose_row(&rt, "loose.md")).unwrap();
    let (tx, ty) = rt.find(&loose_row(&rt, "target")).unwrap();
    rt.pointer_down(fx, fy);
    rt.frame(1. / 60.);
    rt.pointer_move(fx + 10., fy);
    rt.frame(1. / 60.);
    rt.pointer_move(tx, ty);
    rt.frame(1. / 60.);
    assert!(rt.state.explorer.dragging.is_some());
    press(&mut rt, Key::Escape, false);
    rt.pointer_up(tx, ty);
    rt.frame(1. / 60.);
    assert!(rt.state.explorer.dragging.is_none());
    assert!(canonical.join("loose.md").is_file());

    // 8. Hovering over collapsed folder "alpha" during drag auto-expands it after delay.
    rt.update(|s, _| s.workspace.as_mut().unwrap().collapse(Path::new("alpha")));
    rt.frame(1. / 60.);
    assert!(
        !rt.state
            .workspace
            .as_ref()
            .unwrap()
            .is_expanded(Path::new("alpha"))
    );
    let (fx, fy) = rt.find(&loose_row(&rt, "loose.md")).unwrap();
    let (tx, ty) = rt.find(&loose_row(&rt, "alpha")).unwrap();
    rt.pointer_down(fx, fy);
    rt.frame(1. / 60.);
    rt.pointer_move(fx + 10., fy);
    rt.frame(1. / 60.);
    rt.pointer_move(tx, ty);
    rt.frame(1. / 60.);
    assert!(rt.state.explorer.drag_expand.is_some());
    // Advance poll clock past the 0.55s hover-expand deadline.
    rt.update(|s, tx| {
        let now = tx.clock() + 1.0;
        assert!(s.poll_drag_expand(now, tx));
    });
    rt.frame(1. / 60.);
    assert!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .is_expanded(Path::new("alpha"))
    );
    press(&mut rt, Key::Escape, false);
    rt.pointer_up(tx, ty);
    rt.frame(1. / 60.);

    // 9. Filesystem race: empty folder populated before commit triggers confirmation instead of silent move;
    //    and destination collision created while confirmation is open fails cleanly without overwrite.
    std::fs::create_dir_all(canonical.join("racy_empty")).unwrap();
    rt.update(|s, tx| s.refresh_files(tx));
    rt.frame(0.);
    std::fs::write(canonical.join("racy_empty/late.txt"), "appeared").unwrap();
    rt.update(|s, tx| {
        s.execute_move_entry(
            PathBuf::from("racy_empty"),
            PathBuf::from("target"),
            false,
            tx,
        )
    });
    settle_chrome(&mut rt);
    assert_eq!(
        rt.state.pending,
        Some(Action::MoveEntry {
            source: PathBuf::from("racy_empty"),
            dest_dir: PathBuf::from("target"),
        })
    );
    // Create a destination collision while the modal is open, then confirm -> must fail without overwriting!
    std::fs::create_dir_all(canonical.join("target/racy_empty")).unwrap();
    std::fs::write(canonical.join("target/racy_empty/existing.md"), "keep me").unwrap();
    click_key(&mut rt, "confirm-move");
    assert!(rt.state.error.is_some());
    assert!(canonical.join("racy_empty/late.txt").is_file());
    assert_eq!(
        std::fs::read_to_string(canonical.join("target/racy_empty/existing.md")).unwrap(),
        "keep me"
    );

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn product_name_is_runic_and_preserves_v033_config_paths_and_settings_lifecycle() {
    // 1. Empty state displays "Runic", not "Runic.md".
    let mut rt = runtime("");
    shortcut(&mut rt, 'w', false);
    assert!(rt.state.active.is_none());
    let texts: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts.iter().any(|t| t == "Runic"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("Runic.md")), "{texts:?}");

    // 2. Existing v0.3.3 config/state/recovery paths under `runic/` load backward-compatibly,
    //    and Settings transitions cleanly across workspace switch and close.
    let root = isolated_unique("branding-compat");
    let ws1 = root.join("ws1");
    let ws2 = root.join("ws2");
    std::fs::create_dir_all(ws1.join(".runic")).unwrap();
    std::fs::create_dir_all(&ws2).unwrap();
    let global_cfg = root.join("config/runic/config.toml");
    let state_json = root.join("state/runic/state.json");
    std::fs::create_dir_all(global_cfg.parent().unwrap()).unwrap();
    std::fs::write(
        &global_cfg,
        "version = 1\n[appearance]\ntheme = \"dark\"\n[editor]\nwriting_size = 18\n",
    )
    .unwrap();
    std::fs::write(
        ws1.join(".runic/config.toml"),
        "version = 1\n[editor]\nwriting_size = 20\n",
    )
    .unwrap();

    let mut app = App::default();
    let (store, warn) = ConfigStore::with_paths(global_cfg, state_json);
    assert!(warn.is_none());
    app.config = store;
    app.apply_effective_config(false);
    assert_eq!(app.dark, Some(true));
    assert_eq!(app.themes[1].body.size, 18.);

    assert!(app.open_workspace_now(ws1.clone(), false, false));
    assert_eq!(app.themes[1].body.size, 20.);

    // Settings view switches smoothly when switching or closing workspace.
    let mut prefs = Runtime::new(app, settings::view, (760., 560.), Env::new(true, 1.));
    prefs.frame(0.);
    click_key(&mut prefs, "scope-workspace");
    click_key(&mut prefs, "Editor");
    assert!(prefs.find("scope-workspace").is_some());
    prefs.update(|s, _| assert!(s.open_workspace_now(ws2.clone(), false, false)));
    prefs.frame(0.);
    assert_eq!(prefs.state.themes[1].body.size, 18.);
    prefs.update(|s, _| s.close_workspace_now(false, None));
    prefs.frame(0.);
    assert!(prefs.find("scope-workspace").is_none());
    assert!(prefs.find("scope-global").is_some());

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "release timings for unquoted lists with hanging offsets"]
fn profile_list_wrap() {
    use std::time::Instant;
    for size in [10240, 102400, 1048576] {
        let source = workload::workload(size).replace("> - ", "  - ");
        let mut rt = runtime(&source);
        let mid = source.floor_char_boundary(source.len() / 2);
        rt.update(|s, _| s.active_editor_mut().set_caret(mid));
        rt.frame(0.);
        let start = Instant::now();
        press(&mut rt, Key::Text("!".into()), false);
        let edit = start.elapsed();
        let start = Instant::now();
        for _ in 0..3 {
            press(&mut rt, Key::Left, false);
        }
        eprintln!(
            "list {} edit {edit:?} nav {:?}",
            source.len(),
            start.elapsed() / 3
        );
        assert_eq!(ed(&rt).source().len(), source.len() + 1);
    }
}
