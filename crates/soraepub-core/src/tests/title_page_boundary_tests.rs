use super::*;
fn title() -> Block {
    StructuredBlock::SectionStart {
        path: vec!["章".into()],
        anchor: "chapter-title".into(),
        image: Some("title.jpg".into()),
    }
    .into()
}
fn blank() -> Block {
    TextBlock {
        text: String::new(),
        ranges: vec![],
    }
    .into()
}
#[test]
fn title_page_break_is_not_duplicated_but_source_blocks_are_retained() {
    let blocks = vec![
        title(),
        blank(),
        blank(),
        StructuredBlock::PageBreak.into(),
        blank(),
        TextBlock {
            text: "本文".into(),
            ranges: vec![],
        }
        .into(),
    ];
    let original = blocks.clone();
    let h = render_chapter_blocks(&blocks).unwrap();
    assert_eq!(h.matches("redundant-page-break").count(), 1);
    assert_eq!(h.matches("<p>").count(), 4);
    assert_eq!(blocks, original);
    let b = Book {
        chapters: vec![Chapter {
            id: "c".into(),
            title: "章".into(),
            blocks,
        }],
        ..Default::default()
    };
    let preview = render_book_xhtml(&b).unwrap();
    assert!(preview.contains(&h));
    assert!(BOOK_CSS.contains(".redundant-page-break{break-before:auto"));
    assert!(BOOK_CSS.contains(".chapter-title-page:first-child{break-before:auto"));
}
#[test]
fn explicit_blank_pages_and_ordinary_page_breaks_remain() {
    for blocks in [
        vec![
            title(),
            blank(),
            StructuredBlock::PageBreak.into(),
            blank(),
            StructuredBlock::PageBreak.into(),
        ],
        vec![blank(), StructuredBlock::PageBreak.into(), blank()],
    ] {
        let h = render_chapter_blocks(&blocks).unwrap();
        assert!(!h.contains("redundant-page-break"));
    }
    assert!(
        BOOK_CSS.contains("break-inside:auto;page-break-inside:auto}.vertical-rl .page-centered")
    );
}
