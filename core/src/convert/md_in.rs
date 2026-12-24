//! Reads Markdown. A library does the reading, and this turns it into headings, text, lists and tables.

use super::doc::{Block, Mark, Run, Words, add, plain, trim, with_links};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

pub fn read(text: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut page = Page::default();
    for event in Parser::new_ext(text, options) {
        page.event(event);
    }
    page.flush(false);
    page.blocks
}

#[derive(Default)]
struct Page {
    blocks: Vec<Block>,
    words: Words,
    /// How many of each are open right now.
    bold: usize,
    italic: usize,
    struck: usize,
    code: usize,
    quotes: usize,
    links: Vec<Option<String>>,
    /// The number of the next row, for every list that is open.
    lists: Vec<Option<u64>>,
    /// The mark of a row that has no words yet.
    mark: Option<Mark>,
    /// The rows of the table that is open.
    rows: Option<Vec<Vec<Words>>>,
    /// Text that isn't words: a piece of code, web code, or settings at the top of the file.
    raw: Option<String>,
}

impl Page {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => match &mut self.raw {
                Some(raw) => raw.push_str(&text),
                None => self.put(&text),
            },
            Event::Code(text) => {
                self.code += 1;
                self.put(&text);
                self.code -= 1;
            }
            Event::Html(text) => match &mut self.raw {
                Some(raw) => raw.push_str(&text),
                None => self.html(&text),
            },
            Event::InlineHtml(text) => self.html(&text),
            Event::InlineMath(text) | Event::DisplayMath(text) => self.put(&text),
            Event::FootnoteReference(name) => self.put(&format!("[{name}]")),
            Event::SoftBreak => self.put(" "),
            Event::HardBreak => self.put("\n"),
            Event::Rule => {
                self.flush(false);
                self.blocks.push(Block::Line);
            }
            Event::TaskListMarker(done) => self.mark = Some(Mark::Tick(done)),
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph | Tag::Heading { .. } => self.flush(true),
            Tag::BlockQuote(_) => {
                self.flush(true);
                self.quotes += 1;
            }
            Tag::CodeBlock(kind) => {
                self.flush(true);
                let _: CodeBlockKind = kind;
                self.raw = Some(String::new());
            }
            Tag::HtmlBlock | Tag::MetadataBlock(_) => {
                self.flush(true);
                self.raw = Some(String::new());
            }
            Tag::List(first) => {
                self.flush(true);
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush(true);
                self.mark = Some(match self.lists.last_mut() {
                    Some(Some(n)) => {
                        *n += 1;
                        Mark::Number(*n as u32 - 1, format!("{}.", *n - 1))
                    }
                    _ => Mark::Dot,
                });
            }
            Tag::FootnoteDefinition(name) => {
                self.flush(true);
                self.put(&format!("[{name}] "));
            }
            Tag::Table(_) => {
                self.flush(true);
                self.rows = Some(Vec::new());
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(rows) = &mut self.rows {
                    rows.push(Vec::new());
                }
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.struck += 1,
            Tag::Link { dest_url, .. } => self.links.push(address(&dest_url)),
            Tag::Image { dest_url, .. } => {
                self.links.push(address(&dest_url));
                self.italic += 1;
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush(false),
            TagEnd::Heading(level) => {
                let mut words = std::mem::take(&mut self.words);
                trim(&mut words);
                words.iter_mut().for_each(|run| run.bold = false);
                if !words.is_empty() {
                    self.blocks.push(Block::Heading(level as u8, with_links(words)));
                }
            }
            TagEnd::BlockQuote(_) => {
                self.flush(false);
                self.quotes -= 1;
            }
            TagEnd::CodeBlock => {
                let text = self.raw.take().unwrap_or_default();
                self.row();
                self.blocks.push(Block::Code { text: text.trim_end().into(), inside: self.lists.len() });
            }
            TagEnd::MetadataBlock(_) => self.raw = None,
            TagEnd::HtmlBlock => {
                let text = self.raw.take().unwrap_or_default();
                self.html(&text);
                self.flush(false);
            }
            TagEnd::List(_) => {
                self.flush(true);
                self.lists.pop();
            }
            TagEnd::Item => {
                self.flush(true);
                self.row();
            }
            TagEnd::Table => {
                if let Some(rows) = self.rows.take() {
                    self.blocks.push(Block::Table(rows));
                }
            }
            TagEnd::TableCell => {
                let mut words = std::mem::take(&mut self.words);
                trim(&mut words);
                if let Some(row) = self.rows.as_mut().and_then(|rows| rows.last_mut()) {
                    row.push(with_links(words));
                }
            }
            TagEnd::Emphasis => self.italic -= 1,
            TagEnd::Strong => self.bold -= 1,
            TagEnd::Strikethrough => self.struck -= 1,
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                self.links.pop();
                self.italic -= 1;
            }
            _ => {}
        }
    }

    fn put(&mut self, text: &str) {
        // Where something was left out, only one space stays.
        let twice = self.code == 0 && self.words.last().is_some_and(|run| run.text.ends_with(' '));
        let text = if twice { text.trim_start_matches(' ') } else { text };
        let look = Run {
            text: text.into(),
            bold: self.bold > 0,
            italic: self.italic > 0,
            code: self.code > 0,
            struck: self.struck > 0,
            link: self.links.iter().rev().find_map(Clone::clone),
        };
        add(&mut self.words, look);
    }

    /// Ends the paragraph. In a list with no empty lines, the rows are close to each other.
    fn flush(&mut self, close: bool) {
        let mut words = std::mem::take(&mut self.words);
        trim(&mut words);
        if words.is_empty() {
            return;
        }
        let words = with_links(words);
        let (inside, quote) = (self.lists.len(), self.quotes > 0);
        let in_list =
            matches!(self.blocks.last(), Some(Block::Item { .. } | Block::Text { inside: 1.., .. }));
        self.blocks.push(match self.mark.take() {
            Some(mark) => {
                Block::Item { mark, inside: inside.saturating_sub(1), words, close: close && in_list }
            }
            None => Block::Text { words, inside, quote, close: false },
        });
    }

    /// A row with nothing in it, or that starts with something else than words.
    fn row(&mut self) {
        if let Some(mark) = self.mark.take() {
            let inside = self.lists.len().saturating_sub(1);
            self.blocks.push(Block::Item { mark, inside, words: Vec::new(), close: false });
        }
    }

    /// Web code inside the text. The words stay, and the simple marks work.
    fn html(&mut self, text: &str) {
        let mut rest = text;
        while !rest.is_empty() {
            let at = rest.find('<').unwrap_or(rest.len());
            let words = rest[..at].split_whitespace().collect::<Vec<_>>().join(" ");
            if !words.is_empty() {
                let around = |yes: bool| if yes { " " } else { "" };
                let front = around(rest.starts_with(char::is_whitespace) && !self.words.is_empty());
                let back = around(rest[..at].ends_with(char::is_whitespace));
                self.put(&format!("{front}{words}{back}"));
            }
            rest = &rest[at..];
            if let Some(note) = rest.strip_prefix("<!--") {
                rest = note.split_once("-->").map_or("", |(_, after)| after);
                continue;
            }
            let Some(end) = rest.find('>') else { return };
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            let (open, name) = match tag.strip_prefix('/') {
                Some(name) => (false, name),
                None => (true, tag),
            };
            let name =
                name.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_lowercase();
            let step = |n: &mut usize| *n = if open { *n + 1 } else { n.saturating_sub(1) };
            match name.as_str() {
                "br" => self.put("\n"),
                "b" | "strong" => step(&mut self.bold),
                "i" | "em" => step(&mut self.italic),
                "s" | "del" | "strike" => step(&mut self.struck),
                "code" | "kbd" => step(&mut self.code),
                "a" if open => self.links.push(inside(tag, "href").and_then(|to| address(&to))),
                "a" => {
                    self.links.pop();
                }
                "img" => {
                    if let Some(text) = inside(tag, "alt").filter(|t| !t.trim().is_empty()) {
                        self.italic += 1;
                        self.put(&text);
                        self.italic -= 1;
                    }
                }
                "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "summary"
                | "details"
                    if self.rows.is_none() =>
                {
                    self.flush(false)
                }
                "script" | "style" if open => {
                    rest = rest.split_once(&format!("</{name}>")).map_or("", |(_, after)| after);
                }
                _ => {}
            }
        }
    }
}

/// Only links to the web work outside of the folder that the file is in.
fn address(link: &str) -> Option<String> {
    let low = link.to_lowercase();
    ["http://", "https://", "mailto:", "tel:"].iter().any(|s| low.starts_with(s)).then(|| link.to_string())
}

/// The "x" in `<a href="x">`.
fn inside(tag: &str, name: &str) -> Option<String> {
    let at = tag.find(&format!("{name}="))? + name.len() + 1;
    let quote = tag[at..].chars().next().filter(|c| matches!(c, '"' | '\''))?;
    Some(tag[at + 1..].split(quote).next()?.replace("&amp;", "&"))
}

/// Plain text. Every line stays a line.
pub fn plain_text(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for part in text.replace("\r\n", "\n").replace('\r', "\n").split("\n\n") {
        let lines: Vec<&str> = part.trim_matches('\n').split('\n').map(str::trim_end).collect();
        if lines.iter().all(|line| line.is_empty()) {
            continue;
        }
        // Columns that were lined up with spaces only fit when every letter is as wide as the others.
        let lined_up = |line: &&&str| line.trim_start().contains("   ") || line.trim_start().contains('\t');
        let ruler = |line: &&&str| line.len() > 3 && line.chars().all(|c| "+-|=_ ".contains(c));
        if lines.len() > 1 && lines.iter().filter(lined_up).count() > 1
            || lines.iter().filter(ruler).count() > 1
        {
            out.push(Block::Code { text: without_tabs(&lines.join("\n")), inside: 0 });
            continue;
        }
        for (i, line) in lines.iter().enumerate().filter(|(_, line)| !line.is_empty()) {
            let text = line.trim_start();
            // Spaces in front move it away from the side.
            let gap = "\u{A0}".repeat(without_tabs(&line[..line.len() - text.len()]).len().min(40));
            let words = with_links(vec![plain(gap + &text.replace('\t', "    "))]);
            out.push(Block::Text { words, inside: 0, quote: false, close: i > 0 });
        }
    }
    out
}

/// A tab goes on to the next eighth letter.
fn without_tabs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for c in text.chars() {
        match c {
            '\t' => {
                let more = 8 - at % 8;
                out.extend(std::iter::repeat_n(' ', more));
                at += more;
            }
            '\n' => {
                out.push(c);
                at = 0;
            }
            _ => {
                out.push(c);
                at += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::doc::to_markdown;
    use super::*;

    /// What comes out is the same document, written the way TaDock writes it.
    #[test]
    fn there_and_back() {
        let text = "\
# Weekly report

Hi **Ana**, this is *almost* done. ~~Old~~ `cargo test` and [the plan](https://example.com/plan).

- Buy milk
- Call Leo
  1. Ask about Friday
  2. Ask about `x`
- [x] Send it
- [ ] File it

> A quote
> goes on

```
let a = 1;

    let b = 2;
```

| Item  | Total |
| ----- | ----- |
| Paper | ₱120  |

---

Line one  
line two
";
        let once = to_markdown(&read(text));
        assert_eq!(once, text.replace("> A quote\n> goes on", "> A quote goes on"));
        assert_eq!(to_markdown(&read(&once)), once);
    }

    #[test]
    fn web_code() {
        let text = "---\ntitle: x\n---\n<p align=\"center\"><img src=\"a.png\" alt=\"Logo\"></p>\n\nA<br>b <b>c</b> <!-- no --> https://a.ph.\n";
        assert_eq!(to_markdown(&read(text)), "*Logo*\n\nA  \nb **c** https://a.ph.\n");
    }

    #[test]
    fn text_with_columns() {
        let blocks = plain_text(
            "Dear Ana,\n\nLine one\r\n  line two\n\n\nName    Total\nPaper   120\nInk     300\n\nBye",
        );
        assert_eq!(blocks.len(), 5);
        assert!(
            matches!(&blocks[2], Block::Text { close: true, words, .. } if words[0].text == "\u{A0}\u{A0}line two")
        );
        assert!(matches!(&blocks[3], Block::Code { text, .. } if text.ends_with("Ink     300")));
    }
}
