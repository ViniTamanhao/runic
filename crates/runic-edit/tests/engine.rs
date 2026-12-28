//! Integration tests exercising `runic-edit` strictly through its public API
//! without depending on `runic-app`.
use rune::{
    AppSpec, Cx, El, Env, Ime, Key, KeyEvent, Mods, PhysicalInput, PhysicalKeyCode, Runtime, col,
    row, text,
};
use runic_edit::{Command, Editor, EditorConfig, HistoryMode, Kind, Mode, Theme};

struct SingleHost {
    editor: Editor,
    changes: usize,
}

fn single_view(h: &SingleHost, cx: &mut Cx<SingleHost>) -> El {
    let t = Theme::new(cx.system_dark());
    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.paper)
        .on_key_preview(|s: &mut SingleHost, ev, tx| s.editor.handle_search_key(ev, tx));
    if h.editor.search().is_open() {
        root = root.child(
            row()
                .w_full()
                .child(h.editor.search_input(|s: &mut SingleHost| &mut s.editor, t)),
        );
    }
    root.child(
        col()
            .key("page")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(Default::default())
            .child(
                h.editor
                    .view(|s: &mut SingleHost| &mut s.editor, t)
                    .on_change(|s, _| s.changes += 1)
                    .build(),
            ),
    )
}

fn mount(source: &str) -> Runtime<SingleHost> {
    let mut rt = Runtime::new(
        SingleHost {
            editor: Editor::new(source),
            changes: 0,
        },
        single_view,
        (560., 360.),
        Env::new(false, 1.),
    );
    rt.frame(0.);
    rt
}

fn press(rt: &mut Runtime<SingleHost>, key: Key, shift: bool) {
    rt.key(KeyEvent {
        key,
        mods: Mods {
            shift,
            ..Mods::NONE
        },
    });
    rt.frame(1. / 60.);
}

fn primary_mods() -> Mods {
    if cfg!(target_os = "macos") {
        Mods::CMD
    } else {
        Mods::CMD | Mods::CTRL
    }
}

fn cmd(rt: &mut Runtime<SingleHost>, ch: char, shift: bool) {
    rt.key(KeyEvent {
        key: Key::Command(ch),
        mods: Mods {
            cmd: true,
            ctrl: !cfg!(target_os = "macos"),
            shift,
            ..Mods::NONE
        },
    });
    rt.frame(1. / 60.);
}

fn visible_text<S: 'static>(rt: &Runtime<S>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap()
        .text
        .unwrap()
}

fn caret_rect(rt: &Runtime<SingleHost>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap()
        .caret
        .unwrap()
}

#[test]
fn inactive_delimiters_have_zero_visual_advance_and_reveal_on_entry() {
    let source = "# Title\n\nSee **café** and *日* and `code` and [link](url).\n\n> quote\n\n```rs\nlet x = 1;\n```";
    let mut rt = mount(source);

    // Unfocused in Hybrid mode: concealed markers are absent from displayed text.
    let displayed = visible_text(&rt, "editor");
    assert_eq!(
        displayed,
        "Title\n\nSee café and 日 and code and link.\n\nquote\n\nlet x = 1;"
    );
    // Authoritative source is untouched.
    assert_eq!(rt.state.editor.source(), source);

    // Measure caret width difference when bold markers are concealed vs revealed.
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_caret(source.find("See ").unwrap());
    });
    rt.frame(1. / 60.);
    let x_see = caret_rect(&rt, "editor")[0];

    // Move caret to "and " (outside "**café**") -> "See café " has no "**" width.
    let after_bold = source.find("and ").unwrap();
    rt.update(|s, _| s.editor.set_caret(after_bold));
    rt.frame(1. / 60.);
    let x_after_concealed = caret_rect(&rt, "editor")[0];

    // Switch to Source mode -> "**" now occupies visual width, so x increases.
    rt.update(|s, _| s.editor.set_mode(Mode::Source));
    rt.frame(1. / 60.);
    let x_after_source = caret_rect(&rt, "editor")[0];
    assert!(
        x_after_source > x_after_concealed + 2.0,
        "Source x ({x_after_source}) should exceed concealed Hybrid x ({x_after_concealed}) (See at {x_see})"
    );
    assert_eq!(visible_text(&rt, "editor"), source);

    // Back to Hybrid: step Left from "and " past space into **café** -> reveals **café**!
    rt.update(|s, _| s.editor.set_mode(Mode::Hybrid));
    rt.frame(1. / 60.);
    press(&mut rt, Key::Left, false);
    let shown = visible_text(&rt, "editor");
    assert!(
        shown.contains("See **café** and"),
        "expected revealed bold, got: {shown}"
    );
    // Other inactive constructs stay concealed.
    assert!(!shown.contains("# Title"));
    assert!(!shown.contains("*日*"));
    assert!(!shown.contains("](url)"));
}

#[test]
fn keyboard_navigation_can_reach_and_edit_revealed_syntax() {
    let source = "a **b** z";
    let mut rt = mount(source);
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_caret(1);
    });
    rt.frame(1. / 60.);
    // Concealed while caret is at byte 1.
    assert_eq!(visible_text(&rt, "editor"), "a b z");

    // Step Right past space: lands inside **b** (at byte 4, before 'b') and reveals **b**.
    press(&mut rt, Key::Right, false);
    assert_eq!(rt.state.editor.selection().focus, 4);
    assert_eq!(visible_text(&rt, "editor"), "a **b** z");

    // Now Left steps through the revealed opening delimiters (3, then 2, then 1).
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.editor.selection().focus, 3);
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.editor.selection().focus, 2);
    press(&mut rt, Key::Left, false);
    assert_eq!(rt.state.editor.selection().focus, 1);
    // Leaving **b** re-conceals it!
    assert_eq!(visible_text(&rt, "editor"), "a b z");
}

#[test]
fn clipboard_and_selection_preserve_source_semantics_when_concealed() {
    let source = "See **café** and [link](url).";
    let mut rt = mount(source);
    let clipboard = rune::clipboard::memory();
    rt.use_clipboard(&clipboard);
    rt.update(|s, tx| s.editor.focus(tx));
    rt.frame(1. / 60.);

    // Select all and copy must copy the full authoritative Markdown source.
    cmd(&mut rt, 'a', false);
    assert_eq!(rt.state.editor.selected_text(), source);
    cmd(&mut rt, 'c', false);
    assert_eq!(clipboard.text().as_deref().unwrap(), source);
}

#[test]
fn nested_formatting_reveals_outer_and_inner_and_formats_cleanly() {
    let source = "a **bold *italic* end** z";
    let mut rt = mount(source);
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_caret(source.find("italic").unwrap());
    });
    rt.frame(1. / 60.);
    // Both outer ** and inner * are revealed when caret is inside italic.
    assert_eq!(visible_text(&rt, "editor"), source);

    // Move to "bold" (outside *italic*): outer ** stays revealed, inner * conceals.
    rt.update(|s, _| s.editor.set_caret(source.find("bold").unwrap()));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "a **bold italic end** z");
}

#[test]
fn search_reveals_concealed_delimiters_and_alt_c_toggles_case() {
    let source = "**One** and **one**";
    let mut rt = mount(source);
    rt.update(|s, tx| s.editor.open_search(tx));
    rt.frame(1. / 60.);
    assert!(rt.state.editor.search().is_query_focused());

    press(&mut rt, Key::Text("**one**".into()), false);
    assert_eq!(rt.state.editor.search().matches().len(), 2);
    // Searching for **one** reveals the concealed ** markers so highlights have width.
    assert_eq!(visible_text(&rt, "editor"), source);

    // Alt+C toggles case sensitivity (leaving Ctrl+I free for ToggleItalic).
    rt.key(KeyEvent {
        key: Key::Text("c".into()),
        mods: Mods::ALT,
    });
    rt.frame(1. / 60.);
    assert!(rt.state.editor.search().case_sensitive());
    assert_eq!(rt.state.editor.search().matches().len(), 1);
}

#[test]
fn formatting_shortcuts_do_not_interfere_with_ime_composition() {
    let mut rt = mount("hello");
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_selection(0, 5);
    });
    rt.frame(1. / 60.);
    rt.ime(Ime::Preedit("に".into(), Some((3, 3)), vec![]));
    rt.frame(1. / 60.);
    assert!(rt.state.editor.is_composing());

    // Ctrl+B during composition must not mutate committed source.
    cmd(&mut rt, 'b', false);
    assert_eq!(rt.state.editor.source(), "hello");
    assert_eq!(rt.state.changes, 0);

    rt.ime(Ime::Commit("日".into()));
    rt.frame(1. / 60.);
    assert_eq!(rt.state.editor.source(), "日");
    assert_eq!(rt.state.editor.revision(), 1);
    assert_eq!(rt.state.changes, 1);
}

#[test]
fn mode_switch_keeps_distant_caret_in_view_with_concealment() {
    let source = "# Heading **bold** `code` [link](https://example.org/long/path)\nA paragraph with **several** *formatted* `words` that wraps differently when syntax is concealed versus visible.\n\n".repeat(30);
    let mut rt = mount(&source);
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_caret(source.len());
    });
    rt.frame(1. / 60.);
    press(&mut rt, Key::Left, false);

    for mode in [Mode::Source, Mode::Hybrid] {
        rt.update(|s, tx| s.editor.set_mode_and_follow(mode, tx));
        rt.frame(1. / 60.);
        rt.frame(1. / 60.);
        let tree = rt.elements();
        let find = |k: &str| tree.iter().find(|e| e.key.as_deref() == Some(k)).unwrap();
        let page = find("page").rect;
        let caret = find("editor").caret.unwrap();
        assert!(
            caret[1] >= page[1] - 0.5 && caret[1] + caret[3] <= page[1] + page[3] + 0.5,
            "{mode:?}: caret {caret:?} outside viewport {page:?}"
        );
    }
}

#[test]
fn two_independent_editors_in_one_runtime_stay_isolated() {
    struct DualHost {
        left: Editor,
        right: Editor,
        left_changes: usize,
        right_changes: usize,
    }
    let left_cfg = EditorConfig {
        editor_key: "left".into(),
        query_key: "left-q".into(),
        scroll_viewport: None,
        ..EditorConfig::default()
    };
    let right_cfg = EditorConfig {
        editor_key: "right".into(),
        query_key: "right-q".into(),
        scroll_viewport: None,
        ..EditorConfig::default()
    };
    let mut rt = Runtime::new(
        DualHost {
            left: Editor::with_config("alpha", left_cfg),
            right: Editor::with_config("beta", right_cfg),
            left_changes: 0,
            right_changes: 0,
        },
        |h, cx| {
            let t = Theme::new(cx.system_dark());
            row()
                .w_full()
                .h_full()
                .child(
                    h.left
                        .view(|s: &mut DualHost| &mut s.left, t)
                        .on_change(|s, _| s.left_changes += 1)
                        .build(),
                )
                .child(
                    h.right
                        .view(|s: &mut DualHost| &mut s.right, t)
                        .on_change(|s, _| s.right_changes += 1)
                        .build(),
                )
        },
        (600., 300.),
        Env::new(false, 1.),
    );
    rt.frame(0.);

    // Focus left, select all, bold.
    rt.update(|s, tx| {
        s.left.focus(tx);
        s.left.set_selection(0, 5);
    });
    rt.frame(1. / 60.);
    rt.key(KeyEvent {
        key: Key::Command('b'),
        mods: primary_mods(),
    });
    rt.frame(1. / 60.);
    assert_eq!(rt.state.left.source(), "**alpha**");
    assert_eq!(rt.state.right.source(), "beta");
    assert_eq!(rt.state.left_changes, 1);
    assert_eq!(rt.state.right_changes, 0);

    // Programmatic command and search on right do not touch left.
    rt.state.right.set_selection(0, 4);
    rt.state.right.execute(Command::ToggleItalic);
    rt.state.right.set_search_query("beta");
    assert_eq!(rt.state.right.source(), "*beta*");
    assert_eq!(rt.state.right.search().matches().len(), 1);
    assert!(rt.state.left.search().matches().is_empty());

    // Replace document on left with Reset does not touch right's undo history.
    rt.state.left.replace_document("fresh", HistoryMode::Reset);
    assert!(!rt.state.left.can_undo());
    assert!(rt.state.right.can_undo());

    // Ensure AppSpec compiles cleanly with Editor (type-check host wiring).
    let _spec = AppSpec::new("Dual", (400., 300.), Editor::default, |ed, cx| {
        let t = Theme::new(cx.system_dark());
        col()
            .child(text(ed.source()))
            .child(ed.view(|s: &mut Editor| s, t).build())
    });
}

#[test]
fn repeated_formatting_shortcuts_toggle_in_both_modes_and_undo_cleanly() {
    for mode in [Mode::Hybrid, Mode::Source] {
        // 12 consecutive Ctrl+I toggles on "hello"
        let mut rt = mount("hello");
        rt.update(|s, tx| {
            s.editor.set_mode(mode);
            s.editor.focus(tx);
            s.editor.set_selection(0, 5);
        });
        rt.frame(1. / 60.);

        for step in 0..12 {
            cmd(&mut rt, 'i', false);
            assert_eq!(
                rt.state.editor.selected_text(),
                "hello",
                "{mode:?} step {step}"
            );
            if step % 2 == 0 {
                assert_eq!(rt.state.editor.source(), "*hello*", "{mode:?} step {step}");
                let has_em = rt
                    .state
                    .editor
                    .with_document(|d| d.elements().iter().any(|e| e.kind == Kind::Emphasis));
                assert!(has_em, "{mode:?} step {step}: expected Emphasis");
            } else {
                assert_eq!(rt.state.editor.source(), "hello", "{mode:?} step {step}");
            }
        }
        assert_eq!(rt.state.changes, 12);

        // Single undo restores "*hello*" and selection; redo restores "hello"
        cmd(&mut rt, 'z', false);
        assert_eq!(rt.state.editor.source(), "*hello*");
        assert_eq!(rt.state.editor.selected_text(), "hello");
        cmd(&mut rt, 'z', true);
        assert_eq!(rt.state.editor.source(), "hello");
        assert_eq!(rt.state.editor.selected_text(), "hello");

        // Nested bold + italic via keyboard shortcuts: **hello** -> ***hello*** -> **hello**
        let mut rt = mount("**hello**");
        rt.update(|s, tx| {
            s.editor.set_mode(mode);
            s.editor.focus(tx);
            s.editor.set_selection(2, 7);
        });
        rt.frame(1. / 60.);
        cmd(&mut rt, 'i', false);
        assert_eq!(rt.state.editor.source(), "***hello***", "{mode:?}");
        assert_eq!(rt.state.editor.selected_text(), "hello");
        cmd(&mut rt, 'i', false);
        assert_eq!(rt.state.editor.source(), "**hello**", "{mode:?}");
        assert_eq!(rt.state.editor.selected_text(), "hello");

        // Task list whole-line selection preserves "- [ ] " prefix across repeated Ctrl+I
        let mut rt = mount("- [ ] Buy groceries");
        rt.update(|s, tx| {
            s.editor.set_mode(mode);
            s.editor.focus(tx);
        });
        rt.frame(1. / 60.);
        cmd(&mut rt, 'a', false);
        for step in 0..4 {
            cmd(&mut rt, 'i', false);
            if step % 2 == 0 {
                assert_eq!(
                    rt.state.editor.source(),
                    "- [ ] *Buy groceries*",
                    "{mode:?}"
                );
            } else {
                assert_eq!(rt.state.editor.source(), "- [ ] Buy groceries", "{mode:?}");
            }
        }

        // Multi-paragraph selection toggles cleanly without accumulating delimiters
        let mut rt = mount("one\n\ntwo");
        rt.update(|s, tx| {
            s.editor.set_mode(mode);
            s.editor.focus(tx);
        });
        rt.frame(1. / 60.);
        cmd(&mut rt, 'a', false);
        for step in 0..4 {
            cmd(&mut rt, 'i', false);
            if step % 2 == 0 {
                assert_eq!(rt.state.editor.source(), "*one*\n\n*two*", "{mode:?}");
            } else {
                assert_eq!(rt.state.editor.source(), "one\n\ntwo", "{mode:?}");
            }
        }
    }
}

#[test]
fn holding_formatting_shortcut_key_repeat_does_not_accumulate_or_toggle() {
    let mut rt = mount("hello");
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_selection(0, 5);
    });
    rt.frame(1. / 60.);

    let mods = primary_mods();
    let ev = KeyEvent {
        key: Key::Command('i'),
        mods,
    };

    // Initial press applies italic once.
    rt.physical_key_input(
        PhysicalInput::Key {
            key: PhysicalKeyCode::KeyI,
            mods,
            pressed: true,
            repeat: false,
            text: None,
            consumed_mods: Mods::NONE,
        },
        ev.clone(),
        Some('i'),
    );
    rt.frame(1. / 60.);
    assert_eq!(rt.state.editor.source(), "*hello*");
    assert_eq!(rt.state.changes, 1);

    // 10 OS key-repeat events while held must not toggle or accumulate or add undo steps.
    for _ in 0..10 {
        rt.physical_key_input(
            PhysicalInput::Key {
                key: PhysicalKeyCode::KeyI,
                mods,
                pressed: true,
                repeat: true,
                text: None,
                consumed_mods: Mods::NONE,
            },
            ev.clone(),
            Some('i'),
        );
        rt.frame(1. / 60.);
    }
    assert_eq!(rt.state.editor.source(), "*hello*");
    assert_eq!(rt.state.changes, 1);

    // Single undo reverts cleanly to "hello".
    cmd(&mut rt, 'z', false);
    assert_eq!(rt.state.editor.source(), "hello");
}

#[test]
fn noop_formatting_commands_do_not_create_undo_or_notify_host() {
    // Whitespace-only selection is a no-op for bold/italic.
    let mut rt = mount("   ");
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_selection(0, 3);
    });
    rt.frame(1. / 60.);
    cmd(&mut rt, 'i', false);
    cmd(&mut rt, 'b', false);
    assert_eq!(rt.state.editor.source(), "   ");
    assert_eq!(rt.state.changes, 0);
    assert!(!rt.state.editor.can_undo());

    // Inside fenced code block is a no-op.
    let fenced = "```rs\nlet x = 1;\n```";
    let mut rt = mount(fenced);
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_selection(6, 15);
    });
    rt.frame(1. / 60.);
    cmd(&mut rt, 'b', false);
    assert_eq!(rt.state.editor.source(), fenced);
    assert_eq!(rt.state.changes, 0);
    assert!(!rt.state.editor.can_undo());

    // Ctrl+K inside existing link selects destination URL without mutating text or history.
    let mut rt = mount("see [docs](https://a.b)!");
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_caret(6);
    });
    rt.frame(1. / 60.);
    cmd(&mut rt, 'k', false);
    assert_eq!(rt.state.editor.selected_text(), "https://a.b");
    assert_eq!(rt.state.changes, 0);
    assert!(!rt.state.editor.can_undo());
}

#[test]
fn mouse_selection_on_concealed_formatted_text_and_toggle_shortcut() {
    let source = "See *hello* end";
    let mut rt = mount(source);
    // Unfocused Live Preview conceals the `*` markers.
    assert_eq!(visible_text(&rt, "editor"), "See hello end");

    // Measure caret x positions at the start and end of "hello" in concealed visual layout.
    let ed_rect = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("editor"))
        .unwrap()
        .rect;
    let y = ed_rect[1] + Theme::GUTTER + Theme::BODY.line_px() * 0.5;

    // Click inside "See" first to focus without activating *hello*.
    rt.pointer_down(ed_rect[0] + Theme::GUTTER + 2., y);
    rt.pointer_up(ed_rect[0] + Theme::GUTTER + 2., y);
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See hello end");

    // Double-click or drag over "hello": locate "hello" visually by probing caret at byte 5 and 10
    // after focusing, then drag across it.
    rt.update(|s, _| s.editor.set_caret(5));
    rt.frame(1. / 60.);
    // Entering *hello* reveals its `*` delimiters immediately.
    assert_eq!(visible_text(&rt, "editor"), source);
    let x_start = caret_rect(&rt, "editor")[0];
    rt.update(|s, _| s.editor.set_caret(10));
    rt.frame(1. / 60.);
    let x_end = caret_rect(&rt, "editor")[0];

    // Drag from x_start to x_end to select "hello" with the mouse.
    rt.pointer_down(x_start, y);
    rt.frame(1. / 60.);
    rt.pointer_move(x_end, y);
    rt.frame(1. / 60.);
    rt.pointer_up(x_end, y);
    rt.frame(1. / 60.);
    assert_eq!(rt.state.editor.selected_text(), "hello");

    // Press Ctrl+I -> removes italic formatting cleanly.
    cmd(&mut rt, 'i', false);
    assert_eq!(rt.state.editor.source(), "See hello end");
    assert_eq!(rt.state.editor.selected_text(), "hello");

    // Press Ctrl+I again -> re-applies italic formatting cleanly.
    cmd(&mut rt, 'i', false);
    assert_eq!(rt.state.editor.source(), "See *hello* end");
    assert_eq!(rt.state.editor.selected_text(), "hello");

    // Moving caret back to byte 0 re-conceals the `*` delimiters.
    rt.update(|s, _| s.editor.set_caret(0));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See hello end");
}

#[test]
fn revisions_track_bytes_across_history_and_equal_replacements() {
    let mut ed = Editor::new("日");
    ed.set_selection(3, 0);
    ed.insert("日");
    ed.insert("");
    ed.replace_document("日", HistoryMode::Record);
    assert_eq!(ed.revision(), 0);
    assert!(!ed.can_undo());
    ed.set_search_query("日");
    ed.insert("日");
    assert_eq!(ed.search().matches().len(), 2);
    ed.replace_document("new", HistoryMode::Record);
    assert!(ed.search().matches().is_empty());
    assert!(ed.undo());
    assert_eq!(ed.search().matches().len(), 2);
    assert!(ed.redo());
    assert!(!ed.redo());
    assert_eq!(ed.revision(), 4);
    ed.replace_document("new", HistoryMode::Reset);
    assert!(!ed.search().is_open());
    assert_eq!(ed.selection().focus, 0);
    assert!(!ed.can_undo() && !ed.can_redo());
    assert_eq!(ed.revision(), 4);
    ed.replace_document("日", HistoryMode::Reset);
    assert_eq!(ed.revision(), 5);
}

#[test]
fn interactive_edits_notify_once_and_direct_edits_use_revision() {
    let mut rt = mount("");
    rt.update(|s, tx| s.editor.focus(tx));
    rt.frame(0.);
    press(&mut rt, Key::Backspace, false);
    press(&mut rt, Key::Text("é".into()), false);
    cmd(&mut rt, 'a', false);
    rt.paste("é");
    rt.frame(0.);
    assert_eq!(rt.state.changes, 1);
    rt.paste("a\r\n");
    rt.frame(0.);
    assert_eq!(rt.state.editor.source(), "éa\r\n");
    assert_eq!(rt.state.changes, 2);
    press(&mut rt, Key::Backspace, false);
    cmd(&mut rt, 'z', false);
    cmd(&mut rt, 'z', true);
    assert_eq!(rt.state.changes, 5);
    assert_eq!(rt.state.editor.revision(), 5);
    rt.update(|s, _| {
        s.editor.insert("x");
        s.editor.toggle_mode();
        s.editor.set_theme(Some(Theme::new(true)));
        s.editor.set_search_query("x");
    });
    rt.frame(0.);
    assert_eq!(rt.state.changes, 5);
    assert_eq!(rt.state.editor.revision(), 6);
}

#[test]
fn closing_find_removes_reveal_and_retains_query_for_reopen() {
    let mut rt = mount("prefix **one**");
    rt.update(|s, _| s.editor.set_search_query("**"));
    rt.frame(0.);
    assert_eq!(visible_text(&rt, "editor"), "prefix **one**");
    rt.update(|s, tx| s.editor.close_search(tx));
    rt.frame(0.);
    assert_eq!(visible_text(&rt, "editor"), "prefix one");
    assert!(rt.state.editor.search().matches().is_empty());
    rt.update(|s, tx| s.editor.open_search(tx));
    rt.frame(0.);
    assert_eq!(rt.state.editor.search().matches().len(), 2);
    assert_eq!(rt.state.editor.revision(), 0);
}

#[test]
fn cached_document_allows_nested_read_only_inspection() {
    let editor = Editor::new("**日**");
    editor.with_document(|doc| {
        assert_eq!(doc.source(), editor.source());
        assert_eq!(editor.concealed_ranges().len(), 2);
        editor.with_document(|again| assert!(std::ptr::eq(doc, again)));
    });
}

#[test]
fn blur_clears_editor_and_search_query_focus() {
    let mut rt = mount("hello world");
    rt.update(|s, tx| s.editor.focus(tx));
    rt.frame(1. / 60.);
    assert!(rt.state.editor.is_focused());

    rt.update(|s, tx| s.editor.open_search(tx));
    rt.frame(1. / 60.);
    assert!(rt.state.editor.search().is_open());
    assert!(rt.state.editor.search().is_query_focused());

    rt.update(|s, _| s.editor.blur());
    assert!(!rt.state.editor.is_focused());
    assert!(!rt.state.editor.search().is_query_focused());
    // Search stays open with its query preserved after blur.
    assert!(rt.state.editor.search().is_open());
}

#[test]
fn editor_view_memo_reuses_unchanged_and_invalidates_on_state_changes() {
    struct TickHost {
        editor: Editor,
        tick: u64,
    }
    let mut rt = Runtime::new(
        TickHost {
            editor: Editor::new("See **bold** and **bold**"),
            tick: 0,
        },
        |h, cx| {
            let t = Theme::new(cx.system_dark());
            col()
                .w_full()
                .h_full()
                .child(text(format!("tick {}", h.tick)))
                .child(h.editor.view(|s: &mut TickHost| &mut s.editor, t).build())
        },
        (500., 300.),
        Env::new(false, 1.),
    );
    rt.frame(1. / 60.);

    // Unfocused Hybrid conceals both `**` pairs.
    assert_eq!(visible_text(&rt, "editor"), "See bold and bold");

    // Unrelated host updates trigger view() commits while editor state is unchanged.
    for next in 1..=5 {
        rt.update(|s, _| s.tick = next);
        rt.frame(1. / 60.);
        assert_eq!(visible_text(&rt, "editor"), "See bold and bold");
        assert_eq!(rt.state.editor.revision(), 0);
    }

    // Focus + caret move inside first `**bold**` invalidates memo and reveals its delimiters.
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_caret(6);
    });
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See **bold** and bold");

    // Selection across second `**bold**` reveals both.
    rt.update(|s, _| s.editor.set_selection(6, 20));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See **bold** and **bold**");

    // Blur and reset caret to byte 0 so inactive syntax re-conceals.
    rt.update(|s, _| {
        s.editor.set_caret(0);
        s.editor.blur();
    });
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See bold and bold");

    // Mode switch to Source reveals all syntax without mutating bytes.
    rt.update(|s, _| s.editor.set_mode(Mode::Source));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See **bold** and **bold**");
    rt.update(|s, _| s.editor.set_mode(Mode::Hybrid));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See bold and bold");

    // Search query, stepping, case toggle, and close all invalidate presentation.
    rt.update(|s, _| s.editor.set_search_query("**"));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See **bold** and **bold**");
    assert_eq!(rt.state.editor.search().current_index(), Some(0));
    rt.update(|s, tx| {
        s.editor.next_match(tx);
    });
    rt.frame(1. / 60.);
    assert_eq!(rt.state.editor.search().current_index(), Some(1));
    rt.update(|s, tx| s.editor.close_search(tx));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "See bold and bold");

    // Theme override and system dark change invalidate memo cleanly.
    let mut custom = Theme::new(true);
    custom.width = 420.;
    rt.update(|s, tx| {
        tx.instant();
        s.editor.set_theme(Some(custom));
    });
    rt.frame(1. / 60.);
    let ed_w = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("editor"))
        .unwrap()
        .rect[2];
    assert_eq!(ed_w, 420.);

    // Committed text edit invalidates memo and updates visible text.
    rt.update(|s, _| {
        s.editor.set_caret(0);
        s.editor.insert("Hi ");
    });
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), "Hi See bold and bold");
    assert_eq!(rt.state.editor.revision(), 1);
}

#[test]
fn unicode_bullets_checkboxes_and_multilingual_content_preserve_source_bytes() {
    let source =
        "# São Paulo · 東京\n\n- café and **日本語**\n- [X] مرحبا · Привет\n  * [ ] 👩🏽‍💻 notes\n";
    let mut rt = mount(source);

    let displayed = visible_text(&rt, "editor");
    assert_eq!(
        displayed,
        "São Paulo · 東京\n\n• café and 日本語\n☑ مرحبا · Привет\n  ☐ 👩🏽‍💻 notes\n"
    );
    assert_eq!(rt.state.editor.source(), source);
    assert_eq!(rt.state.editor.revision(), 0);

    // Switching to Source and back preserves exact UTF-8 source bytes and glyphs.
    rt.update(|s, _| s.editor.set_mode(Mode::Source));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), source);
    rt.update(|s, _| s.editor.set_mode(Mode::Hybrid));
    rt.frame(1. / 60.);
    assert_eq!(visible_text(&rt, "editor"), displayed);
    assert_eq!(rt.state.editor.source(), source);
    assert_eq!(rt.state.editor.revision(), 0);

    // Moving caret into the checked task reveals its syntax while keeping siblings replaced.
    let target = source.find("مرحبا").unwrap();
    rt.update(|s, tx| {
        s.editor.focus(tx);
        s.editor.set_caret(target);
    });
    rt.frame(1. / 60.);
    let revealed = visible_text(&rt, "editor");
    assert!(revealed.contains("• café and 日本語"), "{revealed:?}");
    assert!(revealed.contains("- [X] مرحبا · Привет"), "{revealed:?}");
    assert!(revealed.contains("☐ 👩🏽‍💻 notes"), "{revealed:?}");
    assert_eq!(rt.state.editor.source(), source);
}
