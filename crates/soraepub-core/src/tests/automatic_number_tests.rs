use super::*;
use std::io::Read;
fn input(source: &str) -> app::ManuscriptInput {
    serde_json::from_value(serde_json::json!({"title":"自動番号","identifier":"urn:test:auto-numbers","writing_mode":"vertical_rl","source":source})).unwrap()
}
#[test]
fn ordered_markers_keep_values_gaps_and_original_body_positions() {
    let mut source = "本文12\n［＃ここから番号付きリスト］\n".to_string();
    for n in 1..=105 {
        source.push_str(&format!("項目{n} 本文12\n"));
        if n == 9 {
            source.push('\n')
        }
    }
    source.push_str("［＃ここで番号付きリスト終わり］");
    let p = app::preview(&input(&source)).unwrap();
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.xhtml.matches("class=\"list-marker\"").count(), 105);
    assert!(p.xhtml.contains("<li value=\"9\" class=\"list-gap\""));
    assert!(p
        .xhtml
        .contains("<span class=\"auto-number auto-number-tcy\">10</span>"));
    assert!(p
        .xhtml
        .contains("<span class=\"auto-number auto-number-tcy\">100</span>"));
    assert!(p.xhtml.contains("<p>本文12</p>"));
    assert!(p.xhtml.contains("<p>項目10 本文12</p>"));
    assert!(p.xhtml.contains("role=\"list\""));
    assert_eq!(p.block_lines.len(), 107);
    let offset = source[..source.find("項目10 ").unwrap()]
        .encode_utf16()
        .count();
    assert!(p.source_map.iter().flatten().any(|s| s[2] == offset));
    assert_eq!(
        serde_json::from_str::<Book>(&serde_json::to_string(&p.book).unwrap()).unwrap(),
        p.book
    );
    let data = export_epub(&p.book).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    let mut x = String::new();
    z.by_name("OEBPS/text/chapter1.xhtml")
        .unwrap()
        .read_to_string(&mut x)
        .unwrap();
    assert_eq!(x.matches("class=\"list-marker\"").count(), 105);
}
#[test]
fn note_reference_labels_and_backlinks_use_compact_numbers_without_changing_ids() {
    let mut source = String::new();
    for n in 1..=100 {
        source.push_str(&format!("参照{n}［＃注参照：n{n}］\n"));
    }
    for _ in 0..11 {
        source.push_str("再参照［＃注参照：n1］\n");
    }
    for n in 1..=100 {
        source.push_str(&format!(
            "［＃ここから脚注：n{n}］\n注本文{n}\n［＃ここで脚注終わり］\n"
        ));
    }
    let p = app::preview(&input(&source)).unwrap();
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.book.notes.len(), 100);
    assert_eq!(p.book.notes[0].backlinks.len(), 12);
    assert!(p
        .xhtml
        .contains("[<span class=\"auto-number auto-number-tcy\">10</span>]</a>"));
    assert!(p
        .xhtml
        .contains("[<span class=\"auto-number auto-number-tcy\">100</span>]</div>"));
    assert_eq!(p.xhtml.matches("本文へ戻る</a>").count(), 100);
    assert!(p.xhtml.contains("id=\"note-n100\""));
    assert!(p.xhtml.contains("href=\"#note-ref-1\""));
    assert!(!p.xhtml.contains("href=\"#note-ref-111\""));
    export_epub(&p.book).unwrap();
}
#[test]
fn authored_numbers_and_manual_tcy_are_not_rewritten_by_automatic_numbers() {
    let source="本文12・100\n［＃縦中横］34［＃縦中横終わり］\n［＃ここから横組み］\n［＃ここから番号付きリスト］\n横組み12\n［＃ここで番号付きリスト終わり］\n［＃ここで横組み終わり］";
    let i = input(source);
    let p = app::preview(&i).unwrap();
    assert!(p.diagnostics.is_empty());
    assert!(p.xhtml.contains("<p>本文12・100</p>"));
    assert!(p.xhtml.contains("class=\"tcy\">34</span>"));
    assert!(p.xhtml.contains("<p>横組み12</p>"));
    assert_eq!(p.xhtml.matches("class=\"auto-number").count(), 1);
    assert_eq!(i.source, source);
}

#[test]
fn automatic_numbers_combine_through_three_digits_and_keep_four_digit_fallback() {
    for n in [1, 12, 100, 999] {
        assert_eq!(
            crate::render::automatic_number(n),
            format!("<span class=\"auto-number auto-number-tcy\">{n}</span>")
        );
    }
    assert_eq!(
        crate::render::automatic_number(1000),
        "<span class=\"auto-number\">1000</span>"
    );
    let p = app::preview(&input(
        "［＃ここから番号付きリスト］\n甲\n［＃ここで番号付きリスト終わり］",
    ))
    .unwrap();
    assert!(p
        .xhtml
        .contains("<span class=\"list-marker-period\">．</span>"));
}
