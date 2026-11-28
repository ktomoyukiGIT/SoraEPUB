use super::*;
#[test]
fn range_and_line_ground_measure_share_one_close_and_keep_blank_lines() {
    for source in ["［＃ここから地付き揃え、２０字詰め］\n長い行の本文\n\n短い行\n［＃ここで地付き揃え終わり］","［＃地付き揃え、２０字詰め］本文"]{let (book,diagnostics,_)=import_aozora_with_lines("",source);assert!(diagnostics.is_empty(),"{diagnostics:?}");let x=render_book_xhtml(&book).unwrap();assert!(x.contains("max-inline-size:min(20em,calc(100% - 2em))"));assert!(x.contains("ground-aligned-content"));}
    assert!(BOOK_CSS.contains("inline-size:fit-content;max-inline-size:calc(100% - 2em)"));
}
