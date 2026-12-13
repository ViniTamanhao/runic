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
    let (x, y) = rt.find("editor").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.focused);
}

#[test]
fn preview_and_source_share_one_buffer() {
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
    assert_eq!(visible(&rt), "See café.");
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
