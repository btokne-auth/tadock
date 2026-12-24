//! Writes Word files (.docx). Everything uses Word's own styles, so the look can be changed there at once.

use super::Paper;
use super::doc::{Block, Mark, Run, Words, letters};
use super::pack::Zipper;
use super::xml::safe;

const TOP: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";
/// How far a list goes in, for every level. Word counts in twentieths of a point.
const STEP: usize = 540;

pub fn write(blocks: &[Block], title: &str, paper: Paper) -> Vec<u8> {
    let (wide, high) = paper.points();
    let (wide, high) = ((wide * 20.0).round() as usize, (high * 20.0).round() as usize);
    let mut page = Page {
        text: String::new(),
        room: wide - 2 * 1440,
        links: Vec::new(),
        lists: Vec::new(),
        open: Vec::new(),
    };
    for (i, block) in blocks.iter().enumerate() {
        page.block(block, blocks.get(i + 1));
    }
    let text = format!(
        "{TOP}<w:document xmlns:w=\"{WORD}\" xmlns:r=\"{OFFICE}\"><w:body>{}<w:sectPr>\
         <w:pgSz w:w=\"{wide}\" w:h=\"{high}\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" \
         w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>",
        page.text
    );
    let part = |name: &str, kind: &str| {
        format!("<Override PartName=\"/{name}\" ContentType=\"application/vnd.openxmlformats-{kind}+xml\"/>")
    };
    let word = "officedocument.wordprocessingml";
    let kinds = [
        part("word/document.xml", &format!("{word}.document.main")),
        part("word/styles.xml", &format!("{word}.styles")),
        part("word/numbering.xml", &format!("{word}.numbering")),
        part("word/settings.xml", &format!("{word}.settings")),
        part("docProps/core.xml", "package.core-properties"),
    ];
    let link = |id: &str, kind: &str, to: &str| {
        format!("<Relationship Id=\"{id}\" Type=\"{kind}\" Target=\"{to}\"/>")
    };
    let own = ["styles", "numbering", "settings"]
        .map(|name| link(name, &format!("{OFFICE}/{name}"), &format!("{name}.xml")));
    let web: String = page
        .links
        .iter()
        .enumerate()
        .map(|(i, to)| {
            format!("<Relationship Id=\"link{i}\" Type=\"{OFFICE}/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", safe(to))
        })
        .collect();
    let list = |inside: &str| {
        format!("{TOP}<Relationships xmlns=\"{PACKAGE}/relationships\">{inside}</Relationships>")
    };

    let mut zip = Zipper::default();
    let mut add = |name: &str, text: String| zip.add(name, text.as_bytes());
    add(
        "[Content_Types].xml",
        format!(
            "{TOP}<Types xmlns=\"{PACKAGE}/content-types\"><Default Extension=\"rels\" \
             ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>{}</Types>",
            kinds.concat()
        ),
    );
    add(
        "_rels/.rels",
        list(
            &(link("document", &format!("{OFFICE}/officeDocument"), "word/document.xml")
                + &link(
                    "about",
                    &format!("{PACKAGE}/relationships/metadata/core-properties"),
                    "docProps/core.xml",
                )),
        ),
    );
    add("word/document.xml", text);
    add("word/_rels/document.xml.rels", list(&(own.concat() + &web)));
    add("word/styles.xml", styles());
    add("word/numbering.xml", page.numbering());
    // Without this, Word opens the file as if it came from Word 2007.
    add(
        "word/settings.xml",
        format!(
            "{TOP}<w:settings xmlns:w=\"{WORD}\"><w:defaultTabStop w:val=\"720\"/><w:compat><w:compatSetting \
             w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/>\
             </w:compat></w:settings>"
        ),
    );
    add(
        "docProps/core.xml",
        format!(
            "{TOP}<cp:coreProperties xmlns:cp=\"{PACKAGE}/metadata/core-properties\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
            safe(title)
        ),
    );
    zip.finish()
}

struct Page {
    text: String,
    /// How wide the text can be.
    room: usize,
    links: Vec<String>,
    /// Every list with numbers: its level, and the number it starts with.
    lists: Vec<(usize, u32)>,
    /// The lists that are going on: which one it is, and its last number.
    open: Vec<Option<(usize, u32)>>,
}

impl Page {
    fn block(&mut self, block: &Block, next: Option<&Block>) {
        let close = matches!(next, Some(Block::Text { close: true, .. } | Block::Item { close: true, .. }));
        // The room below a paragraph is up to the one that comes after it.
        let below = if close { "<w:spacing w:after=\"0\"/>" } else { "" };
        match block {
            Block::Heading(level, words) => {
                let style = format!("<w:pStyle w:val=\"Heading{}\"/>", (*level).clamp(1, 6));
                self.paragraph(&style, words);
            }
            Block::Text { words, inside, quote, .. } => {
                let style = if *quote { "<w:pStyle w:val=\"Quote\"/>" } else { "" };
                let left = if *inside > 0 {
                    format!("<w:ind w:left=\"{}\"/>", STEP * inside)
                } else {
                    String::new()
                };
                self.paragraph(&format!("{style}{below}{left}"), words);
            }
            Block::Item { mark, inside, words, .. } => self.item(mark, (*inside).min(8), words, below),
            Block::Code { text, inside } => {
                let count = text.split('\n').count();
                for (i, line) in text.split('\n').enumerate() {
                    let below = if i + 1 < count { "<w:spacing w:after=\"0\"/>" } else { "" };
                    let left = if *inside > 0 {
                        format!("<w:ind w:left=\"{}\"/>", STEP * inside)
                    } else {
                        String::new()
                    };
                    let line = [Run { text: line.into(), ..Run::default() }];
                    self.paragraph(&format!("<w:pStyle w:val=\"Code\"/>{below}{left}"), &line);
                }
            }
            Block::Table(rows) => self.table(rows),
            Block::Line => {
                self.text.push_str(
                    "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"BFC3C8\"/>\
                     </w:pBdr></w:pPr></w:p>",
                );
            }
        }
        let in_list = matches!(
            block,
            Block::Item { .. } | Block::Text { inside: 1.., .. } | Block::Code { inside: 1.., .. }
        );
        if !in_list {
            self.open.clear();
        }
    }

    fn item(&mut self, mark: &Mark, inside: usize, words: &[Run], below: &str) {
        self.open.truncate(inside + 1);
        self.open.resize(inside + 1, None);
        // Close rows are the usual look of a list.
        let room = if below.is_empty() { "<w:contextualSpacing w:val=\"0\"/>" } else { "" };
        let list = match mark {
            Mark::Dot => 1,
            Mark::Number(n, _) => {
                let list = match self.open[inside] {
                    Some((list, last)) if *n == last + 1 => list,
                    _ => {
                        self.lists.push((inside, *n));
                        self.lists.len() + 1
                    }
                };
                self.open[inside] = Some((list, *n));
                list
            }
            Mark::Tick(done) => {
                let left = STEP * (inside + 1);
                let look = format!(
                    "<w:pStyle w:val=\"ListParagraph\"/>{below}<w:ind w:left=\"{left}\" w:hanging=\"360\"/>{room}"
                );
                let mut all = vec![super::doc::plain(if *done { "☒\t" } else { "☐\t" })];
                all.extend(words.iter().cloned());
                return self.paragraph(&look, &all);
            }
        };
        let look = format!(
            "<w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"{inside}\"/><w:numId w:val=\"{list}\"/>\
             </w:numPr>{below}{room}"
        );
        self.paragraph(&look, words);
    }

    fn paragraph(&mut self, look: &str, words: &[Run]) {
        let words = self.words(words, "");
        let look = if look.is_empty() { String::new() } else { format!("<w:pPr>{look}</w:pPr>") };
        self.text.push_str(&format!("<w:p>{look}{words}</w:p>"));
    }

    fn words(&mut self, words: &[Run], more: &str) -> String {
        let mut out = String::new();
        for run in words {
            let mut look = String::new();
            match (run.link.is_some(), run.code) {
                (true, _) => look.push_str("<w:rStyle w:val=\"Hyperlink\"/>"),
                (_, true) => look.push_str("<w:rStyle w:val=\"CodeChar\"/>"),
                _ => {}
            }
            if run.bold || more.contains("bold") {
                look.push_str("<w:b/>");
            }
            if run.italic {
                look.push_str("<w:i/>");
            }
            if run.struck {
                look.push_str("<w:strike/>");
            }
            let look = if look.is_empty() { look } else { format!("<w:rPr>{look}</w:rPr>") };
            let mut text = String::new();
            let mut rest = run.text.as_str();
            while !rest.is_empty() {
                let at = rest.find(['\n', '\t']).unwrap_or(rest.len());
                if at > 0 {
                    text.push_str(&format!("<w:t xml:space=\"preserve\">{}</w:t>", safe(&rest[..at])));
                }
                match rest.as_bytes().get(at) {
                    Some(b'\n') => text.push_str("<w:br/>"),
                    Some(_) => text.push_str("<w:tab/>"),
                    None => break,
                }
                rest = &rest[at + 1..];
            }
            let text = format!("<w:r>{look}{text}</w:r>");
            match &run.link {
                Some(link) => {
                    let link = tidy(link);
                    let at = self.links.iter().position(|l| *l == link).unwrap_or_else(|| {
                        self.links.push(link);
                        self.links.len() - 1
                    });
                    out.push_str(&format!(
                        "<w:hyperlink r:id=\"link{at}\" w:history=\"1\">{text}</w:hyperlink>"
                    ));
                }
                None => out.push_str(&text),
            }
        }
        out
    }

    fn table(&mut self, rows: &[Vec<Words>]) {
        let count = rows.iter().map(Vec::len).max().unwrap_or(0).min(63);
        if count == 0 {
            return;
        }
        // Wider for columns with more text. Word makes it fit better once it's opened there.
        let longest = |c: usize| {
            let lines = rows
                .iter()
                .filter_map(|row| row.get(c))
                .map(|cell| letters(cell).split('\n').map(|line| line.chars().count()).max().unwrap_or(0));
            lines.max().unwrap_or(0).clamp(4, 45)
        };
        let widths: Vec<f32> = (0..count).map(|c| (longest(c) * 125 + 270) as f32).collect();
        let widths: Vec<usize> =
            super::doc::fit(&widths, self.room as f32).iter().map(|w| *w as usize).collect();
        let grid: String = widths.iter().map(|w| format!("<w:gridCol w:w=\"{w}\"/>")).collect();
        self.text.push_str(&format!(
            "<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"{}\" w:type=\"dxa\"/>\
             <w:tblLook w:val=\"0020\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" \
             w:noHBand=\"1\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>",
            widths.iter().sum::<usize>()
        ));
        for (r, row) in rows.iter().enumerate() {
            let first = r == 0 && rows.len() > 1;
            let about = if first { "<w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>" } else { "" };
            self.text.push_str(&format!("<w:tr>{about}"));
            for (c, width) in widths.iter().enumerate() {
                let shade =
                    if first { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F1F2F4\"/>" } else { "" };
                let words =
                    self.words(row.get(c).map_or(&[], Vec::as_slice), if first { "bold" } else { "" });
                self.text.push_str(&format!(
                    "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>{shade}</w:tcPr><w:p><w:pPr>\
                     <w:spacing w:after=\"0\"/></w:pPr>{words}</w:p></w:tc>"
                ));
            }
            self.text.push_str("</w:tr>");
        }
        // Two tables without anything between them would become one.
        self.text.push_str("</w:tbl><w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"200\" w:lineRule=\"exact\"/></w:pPr></w:p>");
    }

    fn numbering(&self) -> String {
        let level = |i: usize, way: &str, text: &str| {
            format!(
                "<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{way}\"/><w:lvlText w:val=\"{text}\"/>\
                 <w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                STEP * (i + 1)
            )
        };
        let dots: String = (0..9).map(|i| level(i, "bullet", ["•", "◦", "▪"][i % 3])).collect();
        let ways = ["decimal", "lowerLetter", "lowerRoman"];
        let numbers: String = (0..9).map(|i| level(i, ways[i % 3], &format!("%{}.", i + 1))).collect();
        let kind = |id: usize, levels: &str| {
            format!(
                "<w:abstractNum w:abstractNumId=\"{id}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{levels}</w:abstractNum>"
            )
        };
        let list = |(i, (level, start)): (usize, &(usize, u32))| {
            format!(
                "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"{level}\">\
                 <w:startOverride w:val=\"{start}\"/></w:lvlOverride></w:num>",
                i + 2
            )
        };
        format!(
            "{TOP}<w:numbering xmlns:w=\"{WORD}\">{}{}<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>{}</w:numbering>",
            kind(0, &dots),
            kind(1, &numbers),
            self.lists.iter().enumerate().map(list).collect::<String>()
        )
    }
}

/// A web address can't have spaces or quotes in it.
fn tidy(link: &str) -> String {
    let one = |c: char| match c {
        ' ' | '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}' => format!("%{:02X}", c as u32),
        c if c.is_control() => String::new(),
        c => c.to_string(),
    };
    link.trim().chars().map(one).collect()
}

fn styles() -> String {
    let style = |kind: &str, id: &str, name: &str, on: &str, p: &str, r: &str| {
        let usual = if id == "Normal" { " w:default=\"1\"" } else { "" };
        let on = if on.is_empty() { String::new() } else { format!("<w:basedOn w:val=\"{on}\"/>") };
        let next = if id.starts_with("Heading") { "<w:next w:val=\"Normal\"/>" } else { "" };
        let p = if p.is_empty() { String::new() } else { format!("<w:pPr>{p}</w:pPr>") };
        let r = if r.is_empty() { String::new() } else { format!("<w:rPr>{r}</w:rPr>") };
        format!(
            "<w:style w:type=\"{kind}\"{usual} w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{on}{next}<w:qFormat/>{p}{r}</w:style>"
        )
    };
    let font = |name: &str| {
        format!("<w:rFonts w:ascii=\"{name}\" w:hAnsi=\"{name}\" w:eastAsia=\"{name}\" w:cs=\"{name}\"/>")
    };
    let size = |points: f32| format!("<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", (points * 2.0) as u32);
    let mut all = style("paragraph", "Normal", "Normal", "", "", "");
    for (i, (points, above)) in
        [(20.0, 360), (16.0, 320), (13.0, 280), (12.0, 240), (11.0, 200), (11.0, 200)].iter().enumerate()
    {
        let look = format!(
            "<w:keepNext/><w:keepLines/><w:spacing w:before=\"{above}\" w:after=\"100\" w:line=\"240\" \
             w:lineRule=\"auto\"/><w:outlineLvl w:val=\"{i}\"/>"
        );
        let n = i + 1;
        all += &style(
            "paragraph",
            &format!("Heading{n}"),
            &format!("heading {n}"),
            "Normal",
            &look,
            &format!("<w:b/>{}", size(*points)),
        );
    }
    let list = format!("<w:ind w:left=\"{STEP}\"/><w:contextualSpacing/>");
    all += &style("paragraph", "ListParagraph", "List Paragraph", "Normal", &list, "");
    all += &style(
        "paragraph",
        "Quote",
        "Quote",
        "Normal",
        "<w:ind w:left=\"540\" w:right=\"540\"/>",
        "<w:i/><w:color w:val=\"55585E\"/>",
    );
    let code = "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F3F4F5\"/><w:spacing w:line=\"240\" w:lineRule=\"auto\"/>";
    all += &style("paragraph", "Code", "Code", "Normal", code, &(font("Consolas") + &size(9.5)));
    let shade = "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F3F4F5\"/>";
    all += &style("character", "CodeChar", "Code Char", "", "", &(font("Consolas") + &size(10.0) + shade));
    all += &style(
        "character",
        "Hyperlink",
        "Hyperlink",
        "",
        "",
        "<w:color w:val=\"0B57D0\"/><w:u w:val=\"single\"/>",
    );
    let line =
        |side: &str| format!("<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFC3C8\"/>");
    let lines: String = ["top", "left", "bottom", "right", "insideH", "insideV"].map(line).concat();
    all += &format!(
        "<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/>\
         <w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/>\
         <w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/>\
         </w:tblCellMar></w:tblPr></w:style><w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name \
         w:val=\"Table Grid\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr><w:tblBorders>{lines}</w:tblBorders>\
         <w:tblCellMar><w:top w:w=\"50\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"50\" \
         w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>"
    );
    format!(
        "{TOP}<w:styles xmlns:w=\"{WORD}\"><w:docDefaults><w:rPrDefault><w:rPr>{}{}</w:rPr></w:rPrDefault>\
         <w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault>\
         </w:docDefaults>{all}</w:styles>",
        font("Calibri"),
        size(11.0)
    )
}
