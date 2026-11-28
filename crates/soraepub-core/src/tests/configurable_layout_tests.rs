use super::*;
#[test]
fn arbitrary_two_stage_indents_work_in_ranges_and_single_lines() {
    for (first, rest) in [(7, 2), (0, 5), (5, 0), (65535, 1)] {
        for source in [format!("［＃ここから{first}字下げ、折り返して{rest}字下げ］\n本文\n［＃ここで字下げ終わり］"),format!("［＃{first}字下げ、折り返して{rest}字下げ］本文")] {
            let (book,d)=import_aozora_text("",&source);
            assert!(d.is_empty(),"{source}: {d:?}");
            assert!(matches!(book.chapters[0].blocks[0],Block::Structured(StructuredBlock::HangingIndent{first_em,rest_em,..}) if first_em==first && rest_em==rest));
            for mode in [WritingMode::VerticalRl,WritingMode::HorizontalTb] {
                assert!(render_chapter_xhtml(&book.chapters[0],mode).unwrap().contains(&format!("--first-indent:{}em",i32::from(first)-i32::from(rest))));
            }
        }
    }
}
#[test]
fn compound_order_does_not_hide_measure_or_ground_alignment() {
    for name in [
        "１７字詰め、折り返して４字下げ",
        "折り返して４字下げ、１７字詰め",
        "地から３字上げ、４字下げ、折り返して１字下げ、２３字詰め",
    ] {
        let (book, d) = import_aozora_text(
            "",
            &format!("［＃ここから{name}］\n本文\n［＃ここで字下げ終わり］"),
        );
        assert!(d.is_empty(), "{name}: {d:?}");
        assert!(render_book_xhtml(&book)
            .unwrap()
            .contains("paragraph-layout"));
    }
    for name in [
        "地付き揃え、１３字詰め",
        "１３字詰め、地付き揃え",
        " １３字詰め 、 地付き揃え ",
    ] {
        for source in [
            format!("［＃ここから{name}］\n本文\n\n短文\n［＃ここで地付き揃え終わり］"),
            format!("［＃{name}］本文"),
        ] {
            let (book, d) = import_aozora_text("", &source);
            assert!(d.is_empty(), "{source}: {d:?}");
            assert!(render_book_xhtml(&book)
                .unwrap()
                .contains("max-inline-size:min(13em,calc(100% - 2em))"));
        }
    }
}
#[test]
fn invalid_joined_layout_is_kept_and_not_partly_applied() {
    for name in [
        "地付き揃え、0字詰め",
        "地付き揃え、13字詰め、2字下げ",
        "13字詰め、13字詰め",
        "2字下げ、65536字下げ",
        "折り返して１字下げ、折り返して２字下げ",
        "地付き揃え、地付き揃え",
    ] {
        let source = format!("［＃{name}］本文");
        let (book, d) = import_aozora_text("", &source);
        assert!(!d.is_empty(), "{source}");
        assert!(
            render_book_xhtml(&book).unwrap().contains(&source),
            "{source}"
        );
    }
}
