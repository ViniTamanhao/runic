use super::{Document, Kind::*};

#[test]
fn nested_ranges_and_boundaries() {
    let source = "> ## [**é *東京***](url)\r\n";
    let doc = Document::parse(source);
    let pos = source.find('東').unwrap();
    let path: Vec<_> = doc.at(pos).map(|e| e.kind).collect();
    assert_eq!(path, [BlockQuote, Heading(2), Link, Strong, Emphasis]);
    for (i, e) in doc.elements().iter().enumerate() {
        assert_eq!(e.parent, i.checked_sub(1));
    }
    assert_eq!(
        &source[doc.elements()[2].range.clone()],
        "[**é *東京***](url)"
    );
    assert_eq!(&source[doc.elements()[3].range.clone()], "**é *東京***");
    let inner = doc.elements()[4].range.clone();
    assert_eq!(&source[inner.clone()], "*東京*");
    assert_eq!(doc.at(inner.start).last().unwrap().kind, Emphasis);
    assert_eq!(doc.at(inner.end).last().unwrap().kind, Strong);
    for invalid in [pos + 1, source.len(), usize::MAX] {
        assert!(doc.at(invalid).next().is_none());
    }
}

#[test]
fn blocks_and_tasks() {
    let source = "3. [X] done\r\n4. [ ] later\r\n\r\n---\n\n~~~rs\n**literal**\n~~~\n";
    let doc = Document::parse(source);
    let kinds: Vec<_> = doc.elements().iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            List { start: Some(3) },
            Item,
            TaskMarker { checked: true },
            Item,
            TaskMarker { checked: false },
            ThematicBreak,
            FencedCode
        ]
    );
    assert_eq!(&source[doc.elements()[2].range.clone()], "[X]");
    assert_eq!(doc.elements()[3].parent, Some(0));
    assert_eq!(doc.elements()[5].parent, None);
    assert_eq!(
        doc.at(source.find("literal").unwrap()).last().unwrap().kind,
        FencedCode
    );
}

#[test]
fn raw_bytes_survive_escapes_entities_and_unsupported_syntax() {
    let source =
        "  café\t&amp; \\*escaped* `**raw**`  \r\n__one__ **two**\n\n<!-- odd -->\r\n[[note]]\t ";
    let doc = Document::parse(source);
    assert_eq!(doc.source().as_ptr(), source.as_ptr());
    assert_eq!(doc.source(), source);
    let inline: Vec<_> = doc
        .elements()
        .iter()
        .filter(|e| e.kind != Paragraph)
        .map(|e| (e.kind, &source[e.range.clone()]))
        .collect();
    assert_eq!(
        inline,
        [
            (InlineCode, "`**raw**`"),
            (Strong, "__one__"),
            (Strong, "**two**")
        ]
    );
}

#[test]
fn incomplete_input_and_every_utf8_prefix() {
    assert!(Document::parse("").elements().is_empty());
    assert_eq!(Document::parse("**unfinished [x](").elements().len(), 1);
    let input = "- [ ] **é**\r\n\n[東京](a)\n\n~~~\n*unclosed";
    for end in (0..=input.len()).filter(|&i| input.is_char_boundary(i)) {
        let doc = Document::parse(&input[..end]);
        for marker in doc.syntax() {
            assert!(doc.source().get(marker.range.clone()).is_some());
            let owner = &doc.elements()[marker.owner].range;
            assert!(owner.start <= marker.range.start && marker.range.end <= owner.end);
        }
        for e in doc.elements() {
            assert!(doc.source().get(e.range.clone()).is_some());
        }
    }
    assert_eq!(
        Document::parse(input).elements().last().unwrap().kind,
        FencedCode
    );
}

#[test]
fn repeated_sections_keep_late_offsets() {
    let section = "# Café\n\n- [x] **東京** and [link](url)\n\n";
    let source = section.repeat(2500);
    let start = std::time::Instant::now();
    let doc = Document::parse(&source);
    eprintln!("{} bytes parsed in {:?}", source.len(), start.elapsed());
    assert_eq!(doc.elements().len(), 6 * 2500);
    assert_eq!(
        doc.at(source.rfind('東').unwrap()).last().unwrap().kind,
        Strong
    );
}

#[test]
fn syntax_is_bound_to_parsed_structures() {
    for (source, expected) in [
        (
            "> ## [**é *東京***](url) ###\r\n",
            vec![">", "##", "###", "[", "**", "**", "*", "*", "](url)"],
        ),
        (
            "3. [X] done\n4) later\n- item",
            vec!["3.", "[X]", "4)", "-"],
        ),
        ("~~~rs\n**literal**\n~~~\n", vec!["~~~", "~~~"]),
        ("\nTitle\r\n===\r\n\r\n---", vec!["===", "---"]),
        (
            "[a `]` b](a(b)) [](x) <https://example.org>",
            vec!["[", "`", "`", "](a(b))", "[", "](x)", "<", ">"],
        ),
        ("**open [a]( \\*x\\* ``a`b``", vec!["``", "``"]),
    ] {
        let doc = Document::parse(source);
        let tokens: Vec<_> = doc
            .syntax()
            .iter()
            .map(|s| {
                let owner = &doc.elements()[s.owner].range;
                assert!(owner.start <= s.range.start && s.range.end <= owner.end);
                &source[s.range.clone()]
            })
            .collect();
        assert_eq!(tokens, expected, "{source}");
    }
}
