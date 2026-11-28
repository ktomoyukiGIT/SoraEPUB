use super::*;
#[test]
fn export_pairs_each_reference_without_changing_source_book_or_shared_numbers() {
    let source="［＃章：一］\n甲［＃大見出し］\n前［＃注参照：f］［＃注参照：e］\n乙［＃大見出し］\n後［＃注参照：f］［＃注参照：e］\n［＃章：二］\n再参照［＃注参照：f］［＃注参照：e］\n衝突候補［＃注参照：sora-note-3］\n［＃ここから脚注：f］\n説明《せつめい》\n［＃ここで脚注終わり］\n［＃ここから文末注：e］\n巻末の説明\n［＃ここで文末注終わり］\n［＃ここから脚注：sora-note-3］\n別の注\n［＃ここで脚注終わり］";
    let (mut book, _, _) = import_aozora_with_lines("本", source);
    book.metadata.split_at_large_headings = true;
    let before = book.clone();
    let output = crate::notes::for_export(&book);
    crate::notes::validate(&output).unwrap();
    assert_eq!(book.notes.len(), 3);
    assert_eq!(output.notes.len(), 7);
    assert_eq!(output.notes.iter().filter(|n| n.number == 1).count(), 3);
    assert_eq!(output.notes.iter().filter(|n| n.number == 2).count(), 3);
    assert!(output.notes.iter().all(|n| n.backlinks.len() == 1));
    assert!(output.notes.iter().any(|n| n.id == "sora-note-3-1"));
    for note in &output.notes {
        let backlink = &note.backlinks[0];
        if note.kind == crate::notes::NoteKind::Footnote {
            assert_eq!(note.chapter, backlink.chapter);
        } else {
            assert_eq!(note.chapter, output.chapters.len() - 1);
        }
    }
    export_epub(&book).unwrap();
    assert_eq!(book, before);
    let p = render_book_xhtml(&book).unwrap();
    assert_eq!(p.matches("本文へ戻る</a>").count(), 3);
    let round: Book = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
    assert_eq!(round, before);
}
