//! Turns one kind of document into another. Bytes come in and bytes go out: no files are opened here.
//!
//! Every file is first read into the same few blocks (`doc.rs`): headings, text, lists, tables and code.
//! From there it can be written as any other kind.

mod doc;
mod docx_in;
mod docx_out;
mod font;
mod gif;
mod md_in;
mod pack;
mod pdf_file;
mod pdf_fonts;
mod pdf_in;
mod pdf_ink;
mod pdf_names;
mod pdf_out;
mod picture;
mod xlsx_in;
mod xml;

use crate::snap::Piece;
pub use doc::Block;
pub use gif::{Gif, write as write_gif};
pub use pdf_out::Fonts;
pub use picture::{Inside, Jpg, Picture, look_at_jpg};

/// The kinds of files that TaDock can convert.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Docx,
    Xlsx,
    Pdf,
    Md,
    Txt,
    Png,
    Jpg,
    Gif,
    /// Other pictures, like WEBP. Windows can open them, but nobody asks for a new one.
    Photo,
}

/// Who does the work. Some things only look right when the real program does them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// TaDock itself.
    Here,
    Word,
    Excel,
    /// The PDF tools that come with Windows.
    Pages,
    /// The picture tools that come with Windows.
    Pictures,
}

impl Kind {
    /// From the name of a file. None if TaDock can't convert it.
    pub fn of(name: &str) -> Option<Kind> {
        let (_, ending) = name.rsplit_once('.')?;
        Some(match ending.to_lowercase().as_str() {
            "docx" => Kind::Docx,
            "xlsx" => Kind::Xlsx,
            "pdf" => Kind::Pdf,
            "md" | "markdown" => Kind::Md,
            "txt" => Kind::Txt,
            "png" => Kind::Png,
            "jpg" | "jpeg" | "jfif" => Kind::Jpg,
            "gif" => Kind::Gif,
            "webp" | "bmp" | "tif" | "tiff" | "heic" => Kind::Photo,
            _ => return None,
        })
    }

    pub fn ending(self) -> &'static str {
        match self {
            Kind::Docx => "docx",
            Kind::Xlsx => "xlsx",
            Kind::Pdf => "pdf",
            Kind::Md => "md",
            Kind::Txt => "txt",
            Kind::Png => "png",
            Kind::Jpg => "jpg",
            Kind::Gif => "gif",
            Kind::Photo => "",
        }
    }

    /// What it can become, the one that people want most first.
    pub fn choices(self) -> &'static [Kind] {
        match self {
            Kind::Docx | Kind::Xlsx => &[Kind::Pdf, Kind::Txt, Kind::Md],
            Kind::Pdf => &[Kind::Docx, Kind::Png, Kind::Txt, Kind::Md],
            Kind::Md | Kind::Txt => &[Kind::Pdf, Kind::Docx],
            Kind::Png => &[Kind::Pdf, Kind::Jpg, Kind::Gif, Kind::Txt],
            Kind::Jpg => &[Kind::Pdf, Kind::Png, Kind::Gif, Kind::Txt],
            Kind::Photo => &[Kind::Png, Kind::Jpg, Kind::Pdf, Kind::Txt],
            Kind::Gif => &[Kind::Png],
        }
    }

    pub fn way(self, to: Kind) -> Way {
        match (self, to) {
            (Kind::Docx, Kind::Pdf) | (Kind::Pdf, Kind::Docx) => Way::Word,
            (Kind::Xlsx, Kind::Pdf) => Way::Excel,
            (Kind::Pdf, Kind::Png) => Way::Pages,
            (Kind::Png | Kind::Jpg | Kind::Gif | Kind::Photo, _) => Way::Pictures,
            _ => Way::Here,
        }
    }
}

/// Why a file can't be converted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// It isn't what its name says, or a part of it is missing.
    Damaged,
    /// It opens only with a password, or its owner doesn't allow copying from it.
    Locked,
    TooBig,
    /// There are no words in it.
    Empty,
}

/// The size of the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Paper {
    #[default]
    A4,
    /// What the US uses, also called short bond paper.
    Letter,
}

impl Paper {
    /// Width and height. There are 72 points in an inch.
    fn points(self) -> (f32, f32) {
        match self {
            Paper::A4 => (595.3, 841.9),
            Paper::Letter => (612.0, 792.0),
        }
    }
}

/// Everything in a file. `eyes` reads the pages of a PDF that are only pictures: it gets the number of
/// the page, and gives back rows of words with their places, in points.
pub fn read(
    from: Kind,
    bytes: &[u8],
    eyes: &mut dyn FnMut(usize) -> Option<Vec<Vec<Piece>>>,
) -> Result<Vec<Block>, Trouble> {
    let blocks = match from {
        Kind::Docx => docx_in::read(bytes)?,
        Kind::Xlsx => xlsx_in::read(bytes)?,
        Kind::Pdf => pdf_in::read(bytes, eyes)?,
        Kind::Md => md_in::read(&xml::text_of(bytes)),
        Kind::Txt => md_in::plain_text(&xml::text_of(bytes)),
        Kind::Png | Kind::Jpg | Kind::Gif | Kind::Photo => return Err(Trouble::Damaged),
    };
    if blocks.is_empty() { Err(Trouble::Empty) } else { Ok(blocks) }
}

/// A quick look before Word or Excel gets it. Only finds what they would ask about.
pub fn check(from: Kind, bytes: &[u8]) -> Result<(), Trouble> {
    match from {
        Kind::Docx | Kind::Xlsx => pack::Zip::open(bytes).map(|_| ()),
        Kind::Pdf => match pdf_file::Pdf::open(bytes) {
            Err(Trouble::Locked) => Err(Trouble::Locked),
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

/// Plain text, the way Notepad saves it.
pub fn to_txt(blocks: &[Block]) -> Vec<u8> {
    doc::to_text(blocks).replace('\n', "\r\n").into_bytes()
}

pub fn to_md(blocks: &[Block]) -> Vec<u8> {
    doc::to_markdown(blocks).into_bytes()
}

pub fn to_docx(blocks: &[Block], title: &str, paper: Paper) -> Vec<u8> {
    docx_out::write(blocks, title, paper)
}

pub fn to_pdf(blocks: &[Block], title: &str, paper: Paper, fonts: Fonts) -> Vec<u8> {
    pdf_out::write(blocks, title, paper, fonts)
}

/// A PDF with one picture in it. None if this JPG can't go in as it is, but its pixels can.
pub fn picture_to_pdf(picture: Inside, title: &str, paper: Paper) -> Option<Vec<u8>> {
    picture::to_pdf(picture, title, paper)
}
