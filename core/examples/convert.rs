//! Converts a document without TaDock, to try the converter:
//! `cargo run -p tadock-core --example convert -- report.docx report.md`

use tadock_core::convert::{Fonts, Kind, Paper, read, to_docx, to_md, to_pdf, to_txt};

fn main() {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = &names[..] else { panic!("two names, please: the file, and the new one") };
    let kind = |name: &str| Kind::of(name).unwrap_or_else(|| panic!("TaDock can't convert {name}"));
    let mut eyes = |page: usize| {
        eprintln!("Page {} is a picture. Only TaDock on Windows can read that.", page + 1);
        None
    };
    let blocks = read(kind(from), &std::fs::read(from).unwrap(), &mut eyes);
    let blocks = blocks.unwrap_or_else(|why| panic!("{why:?}"));
    let font =
        |name: &str| std::fs::read(format!("{}/../app/fonts/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let new = match kind(to) {
        Kind::Docx => to_docx(&blocks, "Test", Paper::A4),
        Kind::Md => to_md(&blocks),
        Kind::Pdf => {
            let (normal, bold) = (font("Geist-Regular.ttf"), font("Geist-SemiBold.ttf"));
            // MORE has the names of font files with other letters, with a ":" between them.
            let more: Vec<String> =
                std::env::var("MORE").unwrap_or_default().split(':').map(Into::into).collect();
            let code = std::env::var("CODE").ok().and_then(|name| std::fs::read(name).ok());
            let more = |i: usize| more.get(i).map(|name| std::fs::read(name).unwrap_or_default());
            to_pdf(&blocks, "Test", Paper::A4, Fonts { normal: &normal, bold: &bold, code, more: &more })
        }
        _ => to_txt(&blocks),
    };
    std::fs::write(to, new).unwrap();
}
