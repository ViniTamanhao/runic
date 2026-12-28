//! Standalone Rune reproduction. No editor, parser, app window or filesystem.
use rune::{Env, Key, KeyEvent, LineFill, Runtime, Span, TextEdit, TextStyle};
use std::time::Instant;

#[test]
#[ignore = "release only, run with --test-threads=1"]
fn profile_rune_events() {
    for variant in 0..5 {
        // Stable offsets on either side of an undecorated insertion line.
        let line = "**sample** text ".repeat(4) + "\n";
        let half = line.repeat(8000);
        let source = format!("{half}insert here\n{half}");
        let mut edit = TextEdit::new(&source);
        edit.set_caret(half.len() + 3);
        let mut rt = Runtime::new(
            (edit, variant),
            |(edit, variant), _| {
                let mut field = rune::text_input(edit, TextStyle::new(17., 400.).lh(28.))
                    .key("field")
                    .w_full()
                    .on_edit(|s: &mut (TextEdit, i32)| &mut s.0);
                if *variant != 0 {
                    let starts = (0..8000)
                        .map(|i| 65 * i)
                        .chain((1..=8000).rev().map(|i| edit.text.len() - 65 * i));
                    let hidden = starts.clone().flat_map(|i| [i..i + 2, i + 8..i + 10]);
                    let fills = starts
                        .clone()
                        .step_by(4)
                        .map(|i| LineFill::new(i, i + 64).left_bar(2., rune::Color::BLACK));
                    let spans = starts
                        .clone()
                        .flat_map(|i| {
                            [
                                Span::new(i, i + 10).bold(),
                                Span::new(i + 16, i + 26).italic(),
                            ]
                        })
                        .collect::<Vec<_>>();
                    if *variant == 4 {
                        field =
                            field.replace_ranges(starts.step_by(3).map(|i| (i + 11..i + 12, "•")));
                    }
                    field = field.conceal(hidden);
                    field = match variant {
                        1 => field,
                        2 => field.spans(spans).line_fills(fills),
                        _ => field.line_fills(fills).spans(spans),
                    };
                }
                rune::col()
                    .w_full()
                    .h_full()
                    .scroll(Default::default())
                    .child(field)
            },
            (500., 320.),
            Env::new(false, 1.),
        );
        rt.frame(0.);
        rt.update(|_, tx| tx.focus("field", false));
        rt.frame(0.);
        let mut event = |key| {
            let start = Instant::now();
            rt.key(KeyEvent {
                key,
                mods: Default::default(),
            });
            let dispatch = start.elapsed();
            rt.frame(1. / 60.);
            (dispatch, start.elapsed() - dispatch)
        };
        let insert = event(Key::Text("!".into()));
        let left = (0..3).map(|_| event(Key::Left)).fold(
            (std::time::Duration::ZERO, std::time::Duration::ZERO),
            |(a, b), (c, d)| (a + c / 3, b + d / 3),
        );
        assert_eq!(rt.state.0.text.len(), source.len() + 1);
        assert_eq!(rt.state.0.focus, half.len() + 1);
        eprintln!("Rune variant {variant} insert {insert:?} left {left:?}");
    }
}
