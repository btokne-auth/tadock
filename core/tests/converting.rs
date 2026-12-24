//! Reads the documents in the folder "files" and compares what comes out. They were made with Word-like
//! programs, a browser and Excel-like programs, because each of them writes the same thing differently.

use std::fs::read as file;
use tadock_core::convert::{
    Album, Block, Fonts, Gif, Inside, Kind, Paper, look_at_jpg, read, to_docx, to_md, to_pdf, to_txt,
};
use tadock_core::snap::Piece;

fn path(name: &str) -> String {
    format!("{}/tests/files/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn blind(_page: usize) -> Option<Vec<Vec<Piece>>> {
    None
}

/// The document as Markdown.
fn markdown(kind: Kind, bytes: &[u8]) -> String {
    let blocks = read(kind, bytes, &mut blind).unwrap_or_else(|why| panic!("{kind:?}: {why:?}"));
    String::from_utf8(to_md(&blocks)).unwrap()
}

#[test]
fn every_file() {
    for name in ["certificate.docx", "certificate.pdf", "minutes.pdf", "columns.pdf", "budget.xlsx"] {
        let got = markdown(Kind::of(name).unwrap(), &file(path(name)).unwrap());
        // Git may have changed how the lines end.
        let wanted =
            String::from_utf8(file(path(&format!("{name}.md"))).unwrap()).unwrap().replace("\r\n", "\n");
        assert!(got == wanted, "{name} is different now:\n\n{got}");
    }
}

/// A document that is converted and read again still says the same.
#[test]
fn there_and_back() {
    let text = file(path("certificate.docx.md")).unwrap();
    let text = String::from_utf8(text).unwrap().replace("\r\n", "\n");
    let blocks = read(Kind::Md, text.as_bytes(), &mut blind).unwrap();
    assert_eq!(markdown(Kind::Docx, &to_docx(&blocks, "Test", Paper::Letter)), text);

    let font = |name: &str| file(format!("{}/../app/fonts/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (normal, bold) = (font("Geist-Regular.ttf"), font("Geist-SemiBold.ttf"));
    let fonts = || Fonts { normal: &normal, bold: &bold, code: None, more: &|_| None };
    assert_eq!(markdown(Kind::Pdf, &to_pdf(&blocks, "Test", Paper::A4, fonts())), text);

    // Many pages: every line is there once, and a table goes on.
    let mut long: String = (1..400).map(|n| format!("Line number {n} of a long document.\n\n")).collect();
    long += "| No. | Name |\n| --- | ---- |\n";
    long.extend((1..150).map(|n| format!("| {n} | Row {n} |\n")));
    let blocks = read(Kind::Md, long.as_bytes(), &mut blind).unwrap();
    let pdf = to_pdf(&blocks, "Long", Paper::A4, fonts());
    assert!(pdf.len() < 60_000, "{} bytes", pdf.len());
    let back = markdown(Kind::Pdf, &pdf);
    for n in 1..400 {
        assert_eq!(back.matches(&format!("Line number {n} of")).count(), 1, "line {n}");
    }
    assert_eq!(back.matches("Row ").count(), 149);
    assert_eq!(back.matches("No.").count(), 1, "the names of the columns are only there once");
}

/// A page that is only a picture has no words, so Windows reads them from the picture.
/// Code that is lined up with spaces isn't two columns of text, and it goes on on the next page.
#[test]
fn code_stays_in_order() {
    let mut code = String::from("for each request:\n");
    for i in 1..=70 {
        code += &format!("  {i:2}. step_{i}.py     Reads the notes and writes answer {i},\n");
        code += "                     then it waits for the next one\n";
    }
    let words = "It reads every note once, and it says `why` when it leaves something out. ".repeat(30);
    let text = format!("{words}\n\n```\n{}\n```\n\nThat's all.\n", code.trim_end());
    let blocks = read(Kind::Md, text.as_bytes(), &mut blind).unwrap();
    let font = |name: &str| file(format!("{}/../app/fonts/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (normal, bold) = (font("Geist-Regular.ttf"), font("Geist-SemiBold.ttf"));
    let pdf = |blocks: &[Block]| {
        let fonts = Fonts { normal: &normal, bold: &bold, code: None, more: &|_| None };
        to_pdf(blocks, "Notes", Paper::A4, fonts)
    };
    let back = markdown(Kind::Pdf, &pdf(&blocks));
    assert!(back.contains(code.trim_end()), "{back}");

    // A line that is a little too long gets smaller letters, instead of going on below.
    let text = format!("{}\n\n```\n{}end\n```\n", words.trim_end(), "word ".repeat(20));
    let blocks = read(Kind::Md, text.as_bytes(), &mut blind).unwrap();
    assert_eq!(markdown(Kind::Pdf, &pdf(&blocks)), text);
}

#[test]
fn a_scanned_page() {
    let pdf = file(path("scanned.pdf")).unwrap();
    assert!(read(Kind::Pdf, &pdf, &mut blind).is_err(), "there is no text without reading it");
    let word =
        |text: &str, x: f32, y: f32| Piece { text: text.into(), x, y, w: 8.0 * text.len() as f32, h: 13.0 };
    let mut pages = Vec::new();
    let mut eyes = |page: usize| {
        pages.push(page);
        Some(vec![
            vec![word("Barangay", 34.0, 38.0), word("Clearance", 102.0, 38.0)],
            vec![word("Fee:", 34.0, 90.0), word("PHP", 70.0, 90.0), word("50.00", 98.0, 90.0)],
        ])
    };
    let blocks = read(Kind::Pdf, &pdf, &mut eyes).unwrap();
    let text = String::from_utf8(to_txt(&blocks)).unwrap();
    assert_eq!(text, "Barangay Clearance\r\n\r\nFee: PHP 50.00\r\n");
    assert_eq!(pages, [0]);
}

/// Every picture in it looks the way it shows, even though only the changes are saved.
#[test]
fn a_moving_picture() {
    let bytes = file(path("moving.gif")).unwrap();
    let mut gif = Gif::open(&bytes).unwrap_or_else(|why| panic!("{why:?}"));
    assert_eq!(gif.count(), 4);
    let (paper, green, black) = ([250, 248, 240, 255], [11, 122, 91, 255], [27, 28, 30, 255]);
    for i in 0..4 {
        let picture = gif.next_picture().unwrap();
        assert_eq!((picture.w, picture.h), (48, 36));
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&picture.pixels[(y * 48 + x) * 4..][..4]).unwrap();
        for square in 0..4 {
            let wanted = if square == i { green } else { paper };
            assert_eq!(at(8 + square * 10, 12), wanted, "picture {i}, square {square}");
        }
        assert_eq!((at(4 + i * 12, 28), at(5 + i * 12, 28)), (black, paper));
    }
    assert!(gif.next_picture().is_none());
}

/// A photo that was taken with the phone on its side. It goes in the PDF as it is, but turned.
#[test]
fn a_photo() {
    let bytes = file(path("notice.jpg")).unwrap();
    let jpg = look_at_jpg(&bytes).unwrap();
    assert_eq!((jpg.w, jpg.h, jpg.turned), (360, 560, 6));
    let mut album = Album::new(Paper::A4);
    assert!(album.add(Inside::Jpg(&bytes)));
    let pdf = album.finish("Notice");
    let has = |part: &[u8]| pdf.windows(part.len()).any(|some| some == part);
    assert!(has(&bytes) && has(b"/MediaBox[0 0 420.00 270.00]"));
    assert!(look_at_jpg(b"\x89PNG").is_none() && look_at_jpg(&bytes[..200]).is_none());
}

#[test]
fn plain_text() {
    let blocks = read(Kind::Txt, "Dear Ana,\r\n\r\nLine one\r\nLine two\r\n".as_bytes(), &mut blind).unwrap();
    assert_eq!(String::from_utf8(to_txt(&blocks)).unwrap(), "Dear Ana,\r\n\r\nLine one\r\nLine two\r\n");
    let table = read(Kind::Xlsx, &file(path("budget.xlsx")).unwrap(), &mut blind).unwrap();
    let table = String::from_utf8(to_txt(&table)).unwrap();
    assert!(
        table.contains("Ink, black            Dec 24, 2026      ₱13,000.00  50.0%  FALSE\r\n"),
        "{table}"
    );
}

/// Files that are damaged, empty or something else than their name says. None of them may stop TaDock.
#[test]
fn damaged_files() {
    for name in ["certificate.docx", "certificate.pdf", "minutes.pdf", "budget.xlsx"] {
        let kind = Kind::of(name).unwrap();
        let whole = file(path(name)).unwrap();
        for part in 0..12 {
            let _ = read(kind, &whole[..whole.len() * part / 12], &mut blind);
            let mut broken = whole.clone();
            broken.iter_mut().skip(part * 7).step_by(211 + part * 31).for_each(|b| *b = b.wrapping_add(77));
            let _ = read(kind, &broken, &mut blind);
        }
        for other in ["certificate.docx", "minutes.pdf", "budget.xlsx"] {
            let same = Kind::of(other) == Some(kind);
            assert_eq!(
                read(kind, &file(path(other)).unwrap(), &mut blind).is_ok(),
                same,
                "{other} as {kind:?}"
            );
        }
    }
    for kind in [Kind::Docx, Kind::Xlsx, Kind::Pdf, Kind::Md, Kind::Txt] {
        assert!(read(kind, b"", &mut blind).is_err());
    }
}
