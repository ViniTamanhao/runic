use super::*;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn runtime(source: &str) -> Runtime<TextEdit> {
    let mut rt = Runtime::new(
        TextEdit::new(source),
        view,
        (500.0, 320.0),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<TextEdit>, key: Key, shift: bool) {
    rt.key(KeyEvent {
        key,
        mods: Mods {
            shift,
            ..Mods::default()
        },
    });
    rt.frame(1.0 / 60.0);
}

fn click(rt: &mut Runtime<TextEdit>) {
    let (x, y) = rt.find("page").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.focused);
}

#[test]
fn source_stays_visible_across_focus() {
    let source = "See **café**.";
    let mut rt = runtime(source);
    let visible = |rt: &Runtime<TextEdit>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("editor"))
            .unwrap()
            .text
            .unwrap()
    };
    assert_eq!(visible(&rt), source);
    assert_eq!(rt.state.text, source);
    click(&mut rt);
    assert_eq!(visible(&rt), source);
    assert_eq!(rt.state.text, source);
}

#[test]
fn navigation_and_selection_use_utf8_boundaries() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("é".into()), false);
    press(&mut rt, Key::Enter, false);
    press(&mut rt, Key::Text("東京".into()), false);
    assert_eq!(rt.state.text, "é\n東京");
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.focus, "é\n東".len());
    press(&mut rt, Key::Left, true);
    assert_eq!(&rt.state.text[rt.state.focus..rt.state.anchor], "東");
    press(&mut rt, Key::Text("北".into()), false);
    assert_eq!(rt.state.text, "é\n北京");
    press(&mut rt, Key::Up, false);
    assert!(rt.state.focus <= "é".len());
}

#[test]
fn wheel_scrolls_the_document() {
    let mut rt = runtime(&"line\n".repeat(40));
    assert_eq!(rt.scroll_offset_f64("page").unwrap().1, 0.0);
    rt.wheel(150.0, 120.0, -100.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.scroll_offset_f64("page").unwrap().1 > 0.0);
}

fn shortcut(rt: &mut Runtime<TextEdit>, letter: char, shift: bool) {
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
fn shortcuts_round_trip_raw_multiline_source() {
    let source = "  **café**  \r\n\t東京\n[[raw]] ";
    let mut rt = runtime(source);
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    click(&mut rt);
    shortcut(&mut rt, 'a', false);
    assert_eq!(rt.state.selected(), source);
    shortcut(&mut rt, 'c', false);
    assert_eq!(clipboard.text().as_deref().unwrap(), source);
    assert_eq!(rt.state.text, source);
    shortcut(&mut rt, 'x', false);
    assert_eq!(rt.state.text, "");
    assert_eq!(clipboard.text().as_deref().unwrap(), source);
    shortcut(&mut rt, 'v', false);
    // Rune delivers the queued paste on the next frame.
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.text, source);
    assert_eq!(rt.state.range(), (source.len(), source.len()));
    shortcut(&mut rt, 'z', false);
    assert!(rt.state.text.is_empty());
    shortcut(&mut rt, 'z', true);
    assert_eq!(rt.state.text, source);
    rt.state.set_caret(source.find('\n').unwrap() + 1);
    press(&mut rt, Key::Backspace, false);
    assert_eq!(rt.state.text, source.replacen("\r\n", "", 1));
}

#[test]
fn multiline_replacement_history_restores_selection_and_caret() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("A **é**\n東京".into()), false);
    for _ in 0..8 {
        press(&mut rt, Key::Left, true);
    }
    assert_eq!(rt.state.selected(), "**é**\n東京");
    let before = (rt.state.anchor, rt.state.focus);
    press(&mut rt, Key::Text("*new*".into()), false);
    assert_eq!(rt.state.text, "A *new*");
    assert_eq!(rt.state.range(), (7, 7));
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.text, "A **é**\n東京");
    assert_eq!((rt.state.anchor, rt.state.focus), before);
    shortcut(&mut rt, 'z', true);
    assert_eq!(rt.state.text, "A *new*");
    assert_eq!(rt.state.range(), (7, 7));
}

#[test]
fn navigation_and_deletion_respect_clusters() {
    let mut rt = runtime("");
    click(&mut rt);
    press(&mut rt, Key::Text("é👩🏽‍💻🇧🇷".into()), false);
    press(&mut rt, Key::Left, true);
    assert_eq!(rt.state.selected(), "🇧🇷");
    press(&mut rt, Key::Delete, false);
    press(&mut rt, Key::Backspace, false);
    assert_eq!(rt.state.text, "é");
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.focus, 0);
    press(&mut rt, Key::Delete, false);
    assert_eq!(rt.state.text, "");
    press(&mut rt, Key::Text("é".into()), false);
    press(&mut rt, Key::Backspace, false);
    assert_eq!(rt.state.text, "e");
}

#[test]
fn ime_preedit_is_transient_and_commit_is_undoable() {
    use rune::Ime;
    let mut rt = runtime("**x**");
    click(&mut rt);
    rt.state.set_selection(2, 3);
    rt.frame(1.0 / 60.0);
    rt.ime(Ime::Preedit("に".into(), Some((3, 3)), vec![]));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.text, "**x**");
    assert!(rt.state.is_composing());
    rt.ime(Ime::Commit("日".into()));
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.is_composing());
    assert_eq!(rt.state.text, "**日**");
    assert_eq!(rt.state.range(), (5, 5));
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.text, "**x**");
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
    assert_eq!(rt.state.focus, 0);
}

#[test]
fn typing_in_a_long_document_keeps_the_suffix() {
    let source = "# Heading\n\nA **bold** word and `code`.\n\n".repeat(250);
    let mut rt = runtime(&source);
    click(&mut rt);
    let middle = source.len() / 2;
    rt.state.set_caret(middle);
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
    assert_eq!(rt.state.focus, middle + "*東京*".len());
    let mut expected = source;
    expected.insert_str(middle, "*東京*");
    assert_eq!(rt.state.text, expected);
}

#[test]
fn paste_replaces_only_the_selected_bytes() {
    for pasted in ["**new**\n東京", "**new**\r\n東京", "a\rb"] {
        let mut rt = runtime("é\r\nold\t ");
        click(&mut rt);
        let start = "é\r\n".len();
        rt.state.set_selection(start, start + 3);
        rt.paste(pasted);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.text, format!("é\r\n{pasted}\t "));
        assert_eq!(rt.state.focus, start + pasted.len());
        shortcut(&mut rt, 'z', false);
        assert_eq!(rt.state.text, "é\r\nold\t ");
        assert_eq!(rt.state.selected(), "old");
    }
}
