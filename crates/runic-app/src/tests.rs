use super::view::view;
use super::*;
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use runic_edit::{Mode, Theme, search};

fn runtime(source: &str) -> Runtime<App> {
    let mut rt = Runtime::new(
        App {
            editor: Editor::new(source),
            ..App::default()
        },
        view,
        (500.0, 320.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    rt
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
    assert!(rt.state.editor.is_focused());
}

fn shortcut(rt: &mut Runtime<App>, letter: char, shift: bool) {
    rt.key(KeyEvent {
        key: Key::Command(letter),
        mods: Mods {
            ctrl: true,
            cmd: true,
            shift,
            ..Mods::NONE
        },
    });
    rt.frame(1.0 / 60.0);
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
    assert_eq!(rt.state.editor.source(), source);

    // Focusing at caret 0 keeps **café** inactive and concealed.
    click(&mut rt);
    rt.update(|s, _| s.editor.set_caret(0));
    rt.frame(1. / 60.);
    assert_eq!(visible(&rt), "See café.");
    assert_eq!(rt.state.editor.source(), source);

    // Moving caret inside **café** reveals its syntax.
    rt.update(|s, _| s.editor.set_caret(source.find("café").unwrap()));
    rt.frame(1. / 60.);
    assert_eq!(visible(&rt), source);
    assert_eq!(rt.state.editor.source(), source);
}

#[test]
fn navigation_and_selection_use_utf8_boundaries() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("é".into()), false);
    press(&mut rt, Key::Enter, false);
    press(&mut rt, Key::Text("東京".into()), false);
    assert_eq!(rt.state.editor.source(), "é\n東京");
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.editor.selection().focus, "é\n東".len());
    press(&mut rt, Key::Left, true);
    assert_eq!(rt.state.editor.selected_text(), "東");
    press(&mut rt, Key::Text("北".into()), false);
    assert_eq!(rt.state.editor.source(), "é\n北京");
    press(&mut rt, Key::Up, false);
    assert!(rt.state.editor.selection().focus <= "é".len());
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
    let source = "  **café**  \r\n\t東京\n[[raw]] ";
    let mut rt = runtime(source);
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    click(&mut rt);
    shortcut(&mut rt, 'a', false);
    assert_eq!(rt.state.editor.selected_text(), source);
    shortcut(&mut rt, 'c', false);
    assert_eq!(clipboard.text().as_deref().unwrap(), source);
    assert_eq!(rt.state.editor.source(), source);
    shortcut(&mut rt, 'x', false);
    assert_eq!(rt.state.editor.source(), "");
    assert_eq!(clipboard.text().as_deref().unwrap(), source);
    shortcut(&mut rt, 'v', false);
    // Rune delivers the queued paste on the next frame.
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.editor.source(), source);
    assert_eq!(
        rt.state.editor.selection().range(),
        (source.len(), source.len())
    );
    shortcut(&mut rt, 'z', false);
    assert!(rt.state.editor.is_empty());
    shortcut(&mut rt, 'z', true);
    assert_eq!(rt.state.editor.source(), source);
    rt.update(|s, _| s.editor.set_caret(source.find('\n').unwrap() + 1));
    press(&mut rt, Key::Backspace, false);
    assert_eq!(rt.state.editor.source(), source.replacen("\r\n", "", 1));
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
    assert_eq!(rt.state.editor.selected_text(), "**é**\n東京");
    let before = rt.state.editor.selection();
    press(&mut rt, Key::Text("*new*".into()), false);
    assert_eq!(rt.state.editor.source(), "A *new*");
    assert_eq!(rt.state.editor.selection().range(), (7, 7));
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), "A **é**\n東京");
    assert_eq!(rt.state.editor.selection(), before);
    shortcut(&mut rt, 'z', true);
    assert_eq!(rt.state.editor.source(), "A *new*");
    assert_eq!(rt.state.editor.selection().range(), (7, 7));
}

#[test]
fn navigation_and_deletion_respect_clusters() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("é👩🏽‍💻🇧🇷".into()), false);
    press(&mut rt, Key::Left, true);
    assert_eq!(rt.state.editor.selected_text(), "🇧🇷");
    press(&mut rt, Key::Delete, false);
    press(&mut rt, Key::Backspace, false);
    assert_eq!(rt.state.editor.source(), "é");
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.editor.selection().focus, 0);
    press(&mut rt, Key::Delete, false);
    assert_eq!(rt.state.editor.source(), "");
    press(&mut rt, Key::Text("é".into()), false);
    press(&mut rt, Key::Backspace, false);
    assert_eq!(rt.state.editor.source(), "e");
}

#[test]
fn ime_preedit_is_transient_and_commit_is_undoable() {
    use rune::Ime;
    let mut rt = runtime("**x**");
    click(&mut rt);
    rt.update(|s, _| s.editor.set_selection(2, 3));
    rt.frame(1.0 / 60.0);
    rt.ime(Ime::Preedit("に".into(), Some((3, 3)), vec![]));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.editor.source(), "**x**");
    assert!(rt.state.editor.is_composing());
    rt.ime(Ime::Commit("日".into()));
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.editor.is_composing());
    assert_eq!(rt.state.editor.source(), "**日**");
    assert_eq!(rt.state.editor.selection().range(), (5, 5));
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), "**x**");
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
    assert_eq!(rt.state.editor.selection().focus, 0);
}

#[test]
fn typing_in_a_long_document_keeps_the_suffix() {
    let source = "# Heading\n\nA **bold** word and `code`.\n\n".repeat(250);
    let mut rt = runtime(&source);
    click(&mut rt);
    let middle = source.len() / 2;
    rt.update(|s, _| s.editor.set_caret(middle));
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
    assert_eq!(rt.state.editor.selection().focus, middle + "*東京*".len());
    let start = std::time::Instant::now();
    for _ in 0..4 {
        press(&mut rt, Key::Left, false);
    }
    eprintln!("four left arrows and frames: {:?}", start.elapsed());
    assert_eq!(rt.state.editor.selection().focus, middle);
    let mut expected = source;
    expected.insert_str(middle, "*東京*");
    assert_eq!(rt.state.editor.source(), expected);
}

#[test]
fn paste_replaces_only_the_selected_bytes() {
    for pasted in ["**new**\n東京", "**new**\r\n東京", "a\rb"] {
        let mut rt = runtime("é\r\nold\t ");
        click(&mut rt);
        let start = "é\r\n".len();
        rt.update(|s, _| s.editor.set_selection(start, start + 3));
        rt.paste(pasted);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.editor.source(), format!("é\r\n{pasted}\t "));
        assert_eq!(rt.state.editor.selection().focus, start + pasted.len());
        shortcut(&mut rt, 'z', false);
        assert_eq!(rt.state.editor.source(), "é\r\nold\t ");
        assert_eq!(rt.state.editor.selected_text(), "old");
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
    assert_eq!(rt.state.editor.mode(), mode);
    assert!(rt.state.editor.is_focused());
}

#[test]
fn switching_modes_preserves_selection_and_history() {
    let source = "# Title\n**café** and `東京`";
    let mut rt = runtime(source);
    click(&mut rt);
    rt.update(|s, _| s.editor.set_selection(source.len(), 2));
    rt.frame(1. / 60.);
    choose(&mut rt, Mode::Source);
    let sel = rt.state.editor.selection();
    assert_eq!((sel.anchor, sel.focus), (source.len(), 2));
    press(&mut rt, Key::Text("é".into()), false);
    assert_eq!(rt.state.editor.source(), "# é");
    choose(&mut rt, Mode::Hybrid);
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), source);
    assert_eq!(rt.state.editor.selected_text(), &source[2..]);
    choose(&mut rt, Mode::Source);
    shortcut(&mut rt, 'z', true);
    assert_eq!(rt.state.editor.source(), "# é");
}

fn point(rt: &mut Runtime<App>, byte: usize) -> (f32, f32) {
    rt.update(|s, _| s.editor.set_caret(byte));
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
    assert_eq!(rt.state.editor.selection().focus, start);
    rt.pointer_move(u, v);
    rt.frame(1. / 60.);
    rt.pointer_up(u, v);
    rt.frame(1. / 60.);
    assert_eq!(rt.state.editor.selected_text(), &source[start..end]);
    assert_eq!(point(&mut rt, end), (u, v));
}

#[test]
fn arrows_walk_every_marker_in_source_and_reveal_in_hybrid() {
    let mut rt = runtime("a**é👩🏽‍💻**!");
    click(&mut rt);

    // Source mode: every marker byte and grapheme is visited sequentially.
    choose(&mut rt, Mode::Source);
    rt.update(|s, _| s.editor.set_caret(0));
    rt.frame(1. / 60.);
    for byte in [1, 2, 3, 6, 21, 22, 23, 24] {
        press(&mut rt, Key::Right, false);
        assert_eq!(rt.state.editor.selection().focus, byte);
    }
    for byte in [23, 22, 21, 6, 3, 2, 1, 0] {
        press(&mut rt, Key::Left, true);
        assert_eq!(rt.state.editor.selection().focus, byte);
    }
    assert_eq!(rt.state.editor.selected_text(), rt.state.editor.source());

    // Hybrid mode: inactive opening delimiters collapse visually on entry to byte 3
    // (revealing the bold span), after which every marker byte is reachable via arrows.
    choose(&mut rt, Mode::Hybrid);
    rt.update(|s, _| s.editor.set_caret(0));
    rt.frame(1. / 60.);
    press(&mut rt, Key::Right, false);
    assert_eq!(rt.state.editor.selection().focus, 3);
    // Now revealed: stepping Left visits every opening delimiter byte (2, 1, 0).
    for byte in [2, 1, 0] {
        press(&mut rt, Key::Left, false);
        assert_eq!(rt.state.editor.selection().focus, byte);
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
        assert_eq!(rt.state.editor.selection().focus, source.len() - 1);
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
    assert!(rt.state.editor.is_focused());
    rt.update(|s, _| s.editor.set_caret(source.len()));
    rt.frame(0.);
    press(&mut rt, Key::Text("!".into()), false);
    shortcut(&mut rt, 'f', false);
    assert!(rt.state.editor.search().is_query_focused());
    press(&mut rt, Key::Text("**one**".into()), false);
    assert_eq!(rt.state.editor.search().matches().len(), 2);
    press(&mut rt, Key::Enter, false);
    rt.frame(0.);
    assert_eq!(rt.state.editor.search().current_index(), Some(1));
    assert!(rt.scroll_offset_f64("page").unwrap().1 > 100.);
    shortcut(&mut rt, 'g', false);
    assert_eq!(rt.state.editor.search().current_index(), Some(0));
    press(&mut rt, Key::Function(3), true);
    assert_eq!(rt.state.editor.search().current_index(), Some(1));
    // Alt+C toggles case sensitivity (Ctrl+I is now ToggleItalic).
    rt.key(KeyEvent {
        key: Key::Text("c".into()),
        mods: Mods::ALT,
    });
    rt.frame(1. / 60.);
    assert_eq!(rt.state.editor.search().matches().len(), 1);
    shortcut(&mut rt, 'e', false);
    assert_eq!(rt.state.editor.mode(), Mode::Source);
    press(&mut rt, Key::Escape, false);
    assert!(!rt.state.editor.search().is_open());
    assert!(rt.state.editor.is_focused());
    assert_eq!(rt.state.editor.source(), format!("{source}!"));
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), source);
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
    assert!(!rt.state.dirty());
    assert!(rt.state.recovery.due.is_none());

    // Type text, save baseline, then apply formatting commands via shortcuts.
    let file = dir.join("note.md");
    press(&mut rt, Key::Text("hello".into()), false);
    rt.state.save_to(file.clone());
    assert!(!rt.state.dirty());
    assert!(rt.state.recovery.due.is_none());

    let saved_revision = rt.state.editor.revision();
    shortcut(&mut rt, 'a', false);
    rt.paste("hello");
    rt.frame(0.);
    assert_eq!(rt.state.editor.revision(), saved_revision);
    assert!(!rt.state.dirty());
    assert!(rt.state.recovery.due.is_none());

    // Select "hello" and press Ctrl+B -> dirty + recovery scheduled.
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, 'b', false);
    assert_eq!(rt.state.editor.source(), "**hello**");
    assert!(rt.state.dirty());
    assert!(rt.state.recovery.due.is_some());

    // Ctrl+I nests italic inside bold.
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.editor.source(), "***hello***");

    // Ctrl+1 promotes line to H1.
    shortcut(&mut rt, '1', false);
    assert_eq!(rt.state.editor.source(), "# ***hello***");

    // Undo three logical steps returns to clean saved baseline and clears recovery.
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), "***hello***");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), "**hello**");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), "hello");
    assert!(!rt.state.dirty());

    // Verify no-op formatting (whitespace-only selection) does not dirty or schedule recovery.
    rt.state.editor.replace_document("   ", HistoryMode::Reset);
    rt.state.save_to(file.clone());
    assert!(!rt.state.dirty());
    assert!(rt.state.recovery.due.is_none());
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.editor.source(), "   ");
    assert!(!rt.state.dirty());
    assert!(rt.state.recovery.due.is_none());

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
    assert!(rt.state.dirty());
    shortcut(&mut rt, 'n', false);
    assert!(matches!(rt.state.pending, Some(Action::New)));
    press(&mut rt, Key::Escape, false);
    assert_eq!(rt.state.editor.source(), "draft");
    shortcut(&mut rt, 'q', false);
    assert!(matches!(rt.state.pending, Some(Action::Quit)));
    press(&mut rt, Key::Escape, false);
    shortcut(&mut rt, 's', true);
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(0.);
    assert!(rt.state.dirty());
    shortcut(&mut rt, 'o', false);
    rt.resolve_file_dialog(Some("../../scripts/carriage.md".into()))
        .unwrap();
    rt.frame(0.);
    assert!(matches!(rt.state.pending, Some(Action::Open(_))));
    assert_eq!(rt.state.editor.source(), "draft");
    shortcut(&mut rt, 'd', true);
    assert_eq!(
        rt.state.editor.source(),
        include_str!("../../../scripts/carriage.md")
    );
    assert!(!rt.state.dirty());
    shortcut(&mut rt, 'n', false);
    assert!(rt.state.editor.is_empty());
    assert!(rt.state.editor.is_focused());
    shortcut(&mut rt, 'z', false);
    assert!(rt.state.editor.is_empty());
}

#[test]
fn save_and_external_conflict_keep_the_live_buffer() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("runic-flow-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("draft.md");
    let mut rt = runtime("");
    rt.frame(0.);
    rt.paste("**test**\r\né");
    rt.frame(0.);
    shortcut(&mut rt, 's', false);
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(0.);
    assert!(!rt.state.dirty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "**test**\r\né");
    press(&mut rt, Key::Text("!".into()), false);
    assert!(rt.state.dirty());
    shortcut(&mut rt, 'z', false);
    assert!(!rt.state.dirty());
    shortcut(&mut rt, 'z', true);
    fs::write(&path, "external").unwrap();
    shortcut(&mut rt, 's', false);
    assert_eq!(fs::read_to_string(&path).unwrap(), "external");
    assert_eq!(rt.state.editor.source(), "**test**\r\né!");
    assert!(rt.state.dirty() && rt.state.error.is_some());
    shortcut(&mut rt, 's', true);
    let copy = dir.join("copy.md");
    rt.resolve_file_dialog(Some(copy.clone())).unwrap();
    rt.frame(0.);
    assert_eq!(fs::read_to_string(copy).unwrap(), rt.state.editor.source());
    assert!(!rt.state.dirty() && rt.state.error.is_none());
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
    assert!(rt.state.editor.search().matches().is_empty());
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
        rt.update(|s, _| s.editor.set_caret(mid));
        rt.frame(0.);
        let start = Instant::now();
        press(&mut rt, Key::Text("!".into()), false);
        let edit = start.elapsed();
        let start = Instant::now();
        for _ in 0..3 {
            press(&mut rt, Key::Left, false);
        }
        let nav = start.elapsed() / 3;
        assert_eq!(rt.state.editor.source().len(), source.len() + 1);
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
    let dir = std::env::temp_dir().join(format!("runic-{label}-{}", std::process::id()));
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
    a.write(&Document::default(), "a").unwrap();
    a.write(&Document::default(), "latest").unwrap();
    let mut b = open();
    assert!(b.offer.is_none());
    b.write(&Document::default(), "b").unwrap();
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
    assert!(open().offer.is_none());
    let (doc, text) = c.accept().unwrap();
    assert!(doc.path.is_none());
    assert_eq!(text, "latest");
    c.clear().unwrap();
    drop(b);
    let mut d = open();
    assert_eq!(d.offer.as_ref().unwrap().text, "b");
    d.reject().unwrap();
    assert!(paths().is_empty());
    d.write(&Document::default(), "corrupt me").unwrap();
    drop(d);
    let path = paths().pop().unwrap();
    let mut bytes = fs::read(&path).unwrap();
    bytes[10] ^= 1;
    for data in [&bytes[..], &bytes[..3]] {
        fs::write(&path, data).unwrap();
        let mut r = recovery::Recovery::default();
        assert!(r.init(state.clone()).is_err());
        assert!(r.offer.is_none() && path.exists());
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
        s.load(Some(file.clone()));
        s.editor.focus(tx);
    });
    rt.frame(0.);
    rt.paste("日\r\n");
    rt.frame(0.);
    assert!(rt.state.recovery.due.is_some());
    let empty = || fs::read_dir(&state).unwrap().next().is_none();
    rt.frame(0.3);
    assert!(empty());
    rt.frame(0.5);
    assert!(!empty());
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), "base");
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
    assert_eq!(rt.state.doc.saved, "base");
    assert_eq!(rt.state.editor.source(), "日\r\nbase");
    assert!(rt.state.dirty() && rt.state.error.is_some());
    shortcut(&mut rt, 's', false);
    assert_eq!(fs::read_to_string(&file).unwrap(), "someone else");
    assert!(!empty());
    rt.state.save_to(dir.join("safe.md"));
    assert!(!rt.state.dirty() && empty());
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
    assert!(rt.state.editor.is_focused());
    shortcut(&mut rt, 's', true);
    shortcut(&mut rt, 'n', false);
    assert!(rt.state.editor.search().is_open());
    rt.refuse_offscreen_dialogs();
    rt.frame(0.);
    assert!(!rt.state.picking && rt.state.editor.is_focused());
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
    assert_eq!(rt.state.editor.source(), "日");
    assert!(rt.state.recovery.due.is_some());
    rt.frame(1.);
    assert!(!empty());
    press(&mut rt, Key::Text("!".into()), false);
    shortcut(&mut rt, 'n', false);
    shortcut(&mut rt, 'd', true);
    rt.frame(1.);
    assert!(empty() && rt.state.editor.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bounded_debounce_and_later_preserve_an_untitled_draft() {
    let dir = isolated("later");
    let state = dir.join("drafts");
    let mut a = recovery::Recovery::default();
    a.init(state.clone()).unwrap();
    assert_eq!(a.schedule(10.), Some(10.65));
    for i in 1..=6 {
        a.schedule(10. + f64::from(i) * 0.45);
    }
    assert_eq!(a.due, Some(13.));
    a.write(&Document::default(), "مرحبا **日本語**").unwrap();
    drop(a);
    let mut rt = runtime("");
    rt.state.recovery.init(state.clone()).unwrap();
    rt.frame(0.);
    press(&mut rt, Key::Escape, false);
    assert!(rt.state.recovery.offer.is_none());
    let mut rt = runtime("");
    rt.state.recovery.init(state.clone()).unwrap();
    rt.frame(0.);
    shortcut(&mut rt, 'r', false);
    assert_eq!(rt.state.editor.source(), "مرحبا **日本語**");
    assert!(rt.state.doc.path.is_none() && rt.state.dirty());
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
