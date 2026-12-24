//! Reads Word files (.docx): headings, text, lists, tables, links and notes. Pictures are left out.

use super::Trouble;
use super::doc::{Block, Mark, Run, Words, add, letters, plain, trim};
use super::pack::Zip;
use super::xml::{Node, text_of};
use std::collections::HashMap;

pub fn read(bytes: &[u8]) -> Result<Vec<Block>, Trouble> {
    let zip = Zip::open(bytes)?;
    let part = |name: &str| zip.read(name).map(|bytes| text_of(&bytes));
    let main = links(&part("_rels/.rels").unwrap_or_default());
    let main = main.values().find(|l| l.kind == "officeDocument").map_or("word/document.xml", |l| &l.to);
    let main = main.trim_start_matches('/');
    let text = part(main).ok_or(Trouble::Damaged)?;
    let (folder, name) = main.rsplit_once('/').unwrap_or(("", main));
    let links = links(&part(&format!("{folder}/_rels/{name}.rels")).unwrap_or_default());
    // The files beside it, like the styles.
    let beside = |kind: &str| {
        let to = &links.values().find(|l| l.kind == kind)?.to;
        part(&if to.starts_with('/') { to.clone() } else { format!("{folder}/{to}") })
    };
    let (styles, numbers) = (beside("styles").unwrap_or_default(), beside("numbering").unwrap_or_default());
    let (feet, ends) = (beside("footnotes").unwrap_or_default(), beside("endnotes").unwrap_or_default());
    let styles = Styles::read(&Node::read(&styles));
    let numbers = Numbers::read(&Node::read(&numbers), &styles);
    let (feet, ends) = (Node::read(&feet), Node::read(&ends));

    let all = Node::read(&text);
    let body = all.find("body").ok_or(Trouble::Damaged)?;
    let mut reader =
        Reader { styles, numbers, links, notes: Vec::new(), fields: Vec::new(), boxes: Vec::new() };
    let mut blocks = reader.blocks(body);
    // What the small numbers in the text point to. A note can have a note of its own.
    let mut done = 0;
    while done < reader.notes.len() {
        let (kind, id) = reader.notes[done].clone();
        done += 1;
        let list = if kind == "footnoteReference" { &feet } else { &ends };
        let is_it = |n: &&Node| n.get("id").as_deref() == Some(&id);
        let Some(note) = list.inside.iter().flat_map(|n| &n.inside).find(is_it) else { continue };
        let mut words = vec![plain(format!("[{done}] "))];
        for run in in_one(&reader.blocks(note)) {
            add(&mut words, run);
        }
        if done == 1 {
            blocks.push(Block::Line);
        }
        blocks.push(Block::Text { words, inside: 0, quote: false, close: done > 1 });
    }
    Ok(blocks)
}

/// Another part of the file, or a place on the web.
struct Link {
    kind: String,
    to: String,
    web: bool,
}

fn links(text: &str) -> HashMap<String, Link> {
    let all = Node::read(text);
    let one = |n: &Node| {
        let kind = n.get("Type")?.rsplit('/').next()?.to_string();
        let web = n.get("TargetMode").as_deref() == Some("External");
        Some((n.get("Id")?.into_owned(), Link { kind, to: n.get("Target")?.into_owned(), web }))
    };
    all.child("Relationships").iter().flat_map(|r| &r.inside).filter_map(one).collect()
}

/// How paragraphs and letters look. A style can build on another one.
#[derive(Default)]
struct Styles {
    all: HashMap<String, Style>,
    /// For a paragraph that doesn't say which one it has.
    usual: Option<String>,
    base: Look,
}

#[derive(Default)]
struct Style {
    name: String,
    on: Option<String>,
    look: Look,
}

/// Only what TaDock needs. None if it isn't said.
#[derive(Default, Clone)]
struct Look {
    bold: Option<bool>,
    italic: Option<bool>,
    struck: Option<bool>,
    hidden: Option<bool>,
    code: Option<bool>,
    /// 0 is a heading of the first level, 9 is normal text.
    level: Option<i64>,
    list: Option<String>,
    deep: Option<i64>,
    above: Option<i64>,
    below: Option<i64>,
    /// No room between two paragraphs of the same style.
    joined: Option<bool>,
    left: Option<i64>,
}

const CODE_FONTS: [&str; 9] = [
    "consolas",
    "cascadia code",
    "cascadia mono",
    "source code pro",
    "fira code",
    "jetbrains mono",
    "menlo",
    "monaco",
    "lucida console",
];

impl Look {
    /// From the settings of a paragraph and of its letters.
    fn read(paragraph: Option<&Node>, letters: Option<&Node>) -> Look {
        let mut look = Look::default();
        if let Some(p) = paragraph {
            look.level = p.child("outlineLvl").and_then(|n| n.tag.number("val"));
            if let Some(list) = p.child("numPr") {
                look.list = list.value("numId").map(|id| id.into_owned());
                look.deep = list.child("ilvl").and_then(|n| n.tag.number("val"));
            }
            if let Some(room) = p.child("spacing") {
                let auto = |name: &str| matches!(room.get(name).as_deref(), Some("1" | "true" | "on"));
                look.above = if auto("beforeAutospacing") { Some(280) } else { room.tag.number("before") };
                look.below = if auto("afterAutospacing") { Some(280) } else { room.tag.number("after") };
            }
            look.joined = p.on("contextualSpacing");
            look.left = p.child("ind").and_then(|n| n.tag.number("left").or(n.tag.number("start")));
        }
        if let Some(r) = letters {
            look.bold = r.on("b");
            look.italic = r.on("i");
            look.struck = r.on("strike").or(r.on("dstrike"));
            look.hidden = r.on("vanish");
            let font = r.child("rFonts").and_then(|f| f.get("ascii"));
            look.code = font.map(|f| CODE_FONTS.contains(&f.to_lowercase().as_str()));
        }
        look
    }
}

impl Styles {
    fn read(all: &Node) -> Styles {
        let mut styles = Styles::default();
        let Some(list) = all.child("styles") else { return styles };
        if let Some(base) = list.child("docDefaults") {
            let inside = |a: &str, b: &str| base.child(a).and_then(|n| n.child(b));
            styles.base = Look::read(inside("pPrDefault", "pPr"), inside("rPrDefault", "rPr"));
            styles.base.code = None;
        }
        for style in list.all("style") {
            let Some(id) = style.get("styleId") else { continue };
            let kind = style.get("type");
            if kind.as_deref() == Some("paragraph")
                && matches!(style.get("default").as_deref(), Some("1" | "true"))
            {
                styles.usual = Some(id.to_string());
            }
            let name = style.value("name").unwrap_or_default().to_lowercase();
            let mut look = Look::read(style.child("pPr"), style.child("rPr"));
            if ["code", "verbatim", "preformatted", "macro text"].iter().any(|w| name.contains(w)) {
                look.code = Some(true);
            }
            let on = style.value("basedOn").map(|id| id.into_owned());
            styles.all.insert(id.into_owned(), Style { name, on, look });
        }
        styles
    }

    /// The first answer from the style itself, then from the ones it builds on.
    fn say<T>(&self, id: Option<&str>, what: impl Fn(&Look) -> Option<T>) -> Option<T> {
        let mut next = id.and_then(|id| self.all.get(id));
        for _ in 0..20 {
            let Some(style) = next else { break };
            if let Some(answer) = what(&style.look) {
                return Some(answer);
            }
            next = style.on.as_ref().and_then(|id| self.all.get(id));
        }
        what(&self.base)
    }

    fn name(&self, id: Option<&str>) -> &str {
        id.and_then(|id| self.all.get(id)).map_or("", |style| &style.name)
    }
}

/// Lists. Word saves how they count apart from the text.
#[derive(Default)]
struct Numbers {
    /// Which kind of list it is, and where it starts over.
    lists: HashMap<String, (String, HashMap<usize, u32>)>,
    kinds: HashMap<String, Vec<Level>>,
    counts: HashMap<String, [Option<u32>; 9]>,
    /// Lists that already started over.
    started: Vec<(String, usize)>,
}

#[derive(Clone, Default)]
struct Level {
    way: String,
    start: u32,
    text: String,
    /// Only normal numbers, like in "1.2".
    plain: bool,
}

impl Numbers {
    fn read(all: &Node, styles: &Styles) -> Numbers {
        let mut numbers = Numbers::default();
        let Some(all) = all.child("numbering") else { return numbers };
        let level = |n: &Node| Level {
            way: n.value("numFmt").unwrap_or("decimal".into()).into_owned(),
            start: n.child("start").and_then(|s| s.tag.number("val")).unwrap_or(1).max(0) as u32,
            text: n.value("lvlText").unwrap_or_default().into_owned(),
            plain: n.on("isLgl") == Some(true),
        };
        for list in all.all("num") {
            let (Some(id), Some(kind)) = (list.get("numId"), list.value("abstractNumId")) else { continue };
            let mut again = HashMap::new();
            for change in list.all("lvlOverride") {
                let at = change.tag.number("ilvl").unwrap_or(0).clamp(0, 8) as usize;
                if let Some(start) = change.child("startOverride").and_then(|n| n.tag.number("val")) {
                    again.insert(at, start.max(0) as u32);
                }
            }
            numbers.lists.insert(id.into_owned(), (kind.into_owned(), again));
        }
        let mut same = Vec::new();
        for kind in all.all("abstractNum") {
            let Some(id) = kind.get("abstractNumId") else { continue };
            // Some only say "the same as the list of that style".
            if let Some(style) = kind.value("numStyleLink") {
                same.push((id.to_string(), style.into_owned()));
            }
            let mut levels = vec![Level::default(); 9];
            for n in kind.all("lvl") {
                levels[n.tag.number("ilvl").unwrap_or(0).clamp(0, 8) as usize] = level(n);
            }
            numbers.kinds.insert(id.into_owned(), levels);
        }
        for (id, style) in same {
            let list = styles.say(Some(&style), |look| look.list.clone());
            let kind = list.and_then(|l| numbers.lists.get(&l)).and_then(|(kind, _)| numbers.kinds.get(kind));
            if let Some(levels) = kind.cloned() {
                numbers.kinds.insert(id, levels);
            }
        }
        numbers
    }

    /// The next one in this list. None if it isn't a list after all.
    fn next(&mut self, list: &str, deep: usize) -> Option<Mark> {
        let (kind, again) = self.lists.get(list)?;
        let levels = self.kinds.get(kind)?;
        let deep = deep.min(8);
        let level = &levels[deep];
        if level.way == "bullet" {
            // Some programs use an empty dot for a second paragraph in the same row.
            return (!level.text.trim().is_empty()).then_some(Mark::Dot);
        }
        let counts = self.counts.entry(kind.clone()).or_default();
        if let Some(start) = again.get(&deep).filter(|_| !self.started.contains(&(list.to_string(), deep))) {
            counts[deep] = Some(*start);
            self.started.push((list.to_string(), deep));
        } else {
            counts[deep] = Some(counts[deep].map_or(level.start, |n| n + 1));
        }
        counts[deep + 1..].fill(None);
        let mut label = level.text.clone();
        for (i, one) in levels.iter().enumerate().take(deep + 1) {
            let n = *counts[i].get_or_insert(one.start);
            let way = if level.plain { "decimal" } else { &one.way };
            label = label.replace(&format!("%{}", i + 1), &count(n, way));
        }
        let label = label.trim().to_string();
        (level.way != "none" && !label.is_empty()).then(|| Mark::Number(counts[deep].unwrap_or(1), label))
    }
}

/// 3 is "3", "c" or "iii".
fn count(n: u32, way: &str) -> String {
    let abc = |first: u8| match n {
        0 => String::new(),
        // After z comes aa, then bb.
        n => ((first + ((n - 1) % 26) as u8) as char).to_string().repeat(((n - 1) / 26 + 1).min(20) as usize),
    };
    let roman = || {
        let parts = [
            (1000, "m"),
            (900, "cm"),
            (500, "d"),
            (400, "cd"),
            (100, "c"),
            (90, "xc"),
            (50, "l"),
            (40, "xl"),
            (10, "x"),
            (9, "ix"),
            (5, "v"),
            (4, "iv"),
            (1, "i"),
        ];
        let (mut left, mut out) = (n.min(9999), String::new());
        for (size, letters) in parts {
            while left >= size {
                out.push_str(letters);
                left -= size;
            }
        }
        out
    };
    match way {
        "lowerLetter" => abc(b'a'),
        "upperLetter" => abc(b'A'),
        "lowerRoman" => roman(),
        "upperRoman" => roman().to_uppercase(),
        "decimalZero" => format!("{n:02}"),
        "ordinal" => crate::say::ordinal(n),
        "bullet" => "•".into(),
        "none" => String::new(),
        _ => n.to_string(),
    }
}

/// Something that Word works out by itself, like a link or the list of contents.
struct Field {
    /// Still in the part that says what it is. That part doesn't show.
    code: bool,
    text: String,
    link: Option<String>,
}

struct Reader {
    styles: Styles,
    numbers: Numbers,
    links: HashMap<String, Link>,
    /// The notes that the text points to: footnote or endnote, and which one.
    notes: Vec<(&'static str, String)>,
    fields: Vec<Field>,
    /// Text in a box on the page. It comes right after the paragraph that the box belongs to.
    boxes: Vec<Block>,
}

impl Reader {
    /// Everything in the text, in a cell, in a box or in a note.
    fn blocks(&mut self, node: &Node) -> Vec<Block> {
        let mut out = Vec::new();
        let mut before = Before::default();
        self.go_on(node, &mut out, &mut before);
        out
    }

    fn go_on(&mut self, node: &Node, out: &mut Vec<Block>, before: &mut Before) {
        for n in &node.inside {
            match n.name() {
                "p" => self.paragraph(n, out, before),
                "tbl" => {
                    self.table(n, out);
                    *before = Before::default();
                }
                // Deleted or moved away, and Word still remembers it.
                "del" | "moveFrom" | "Fallback" | "sdtPr" | "sectPr" => {}
                "" => {}
                _ => self.go_on(n, out, before),
            }
        }
    }

    fn paragraph(&mut self, p: &Node, out: &mut Vec<Block>, before: &mut Before) {
        let about = p.child("pPr");
        let own = Look::read(about, None);
        let style =
            about.and_then(|n| n.value("pStyle")).map(|s| s.into_owned()).or(self.styles.usual.clone());
        let style = style.as_deref();
        let say =
            |styles: &Styles, what: fn(&Look) -> Option<i64>| what(&own).or_else(|| styles.say(style, what));
        let name = self.styles.name(style).to_string();
        let level = match name.as_str() {
            "title" => Some(0),
            _ => match name.strip_prefix("heading ").and_then(|n| n.parse::<i64>().ok()) {
                Some(n) => Some(n - 1),
                None => say(&self.styles, |look| look.level).filter(|n| (0..9).contains(n)),
            },
        };
        let code = self.styles.say(style, |look| look.code) == Some(true);
        // Headings are bold by themselves, and quotes are often slanted.
        let quote = name.contains("quote") || name == "block text";
        let plain_look = level.is_some() || quote;
        let bold = !plain_look && self.styles.say(style, |look| look.bold) == Some(true);
        let italic = !plain_look && self.styles.say(style, |look| look.italic) == Some(true);
        let look = Run { bold, italic, code, ..Run::default() };

        let mut words = Words::new();
        self.words(p, &look, &mut words);
        if level.is_some() {
            words.iter_mut().for_each(|run| run.bold = false);
        }
        let list = own.list.clone().or_else(|| self.styles.say(style, |look| look.list.clone()));
        let deep = say(&self.styles, |look| look.deep).unwrap_or(0).clamp(0, 8) as usize;
        let empty = letters(&words).trim().is_empty();
        let mut mark = match &list {
            Some(list) if list != "0" && !empty => self.numbers.next(list, deep),
            _ => None,
        };

        let above = say(&self.styles, |look| look.above).unwrap_or(0);
        let below = say(&self.styles, |look| look.below).unwrap_or(0);
        let joined = own.joined.or_else(|| self.styles.say(style, |look| look.joined)) == Some(true);
        let same = joined && before.style.as_deref() == style;
        // 4 points of room is about where it starts to look like an empty line.
        let close = before.near && (same || before.below.max(above) < 80);
        let left = say(&self.styles, |look| look.left).unwrap_or(0);

        let mut deep = deep;
        let no_mark = mark.is_none();
        if matches!(mark, None | Some(Mark::Dot))
            && let Some(done) = ticked(&letters(&words))
        {
            // The box is typed in front of the words.
            mark = Some(Mark::Tick(done));
            if no_mark {
                deep = if left > 720 { before.lists.last().map_or(0, |last| last + 1) } else { 0 };
            }
            trim(&mut words);
            words[0].text = words[0].text.chars().skip(1).collect();
        }

        if empty {
            before.near = false;
            let drawn = p.find("rect").is_some_and(|n| n.get("hr").as_deref() == Some("t"));
            if about.is_some_and(|n| n.child("pBdr").is_some()) || drawn {
                out.push(Block::Line);
            }
        } else if let Some(level) = level {
            trim(&mut words);
            words.iter_mut().for_each(|run| run.text = run.text.replace('\n', " "));
            if let Some(Mark::Number(_, label)) = mark {
                words.insert(0, plain(format!("{label} ")));
            }
            out.push(Block::Heading((level + 1).min(6) as u8, words));
            *before = Before::default();
        } else if let Some(mark) = mark {
            trim(&mut words);
            while before.lists.last().is_some_and(|last| *last >= deep) {
                before.lists.pop();
            }
            let inside = before.lists.len();
            before.lists.push(deep);
            let close =
                close && matches!(out.last(), Some(Block::Item { .. } | Block::Text { inside: 1.., .. }));
            out.push(Block::Item { mark, inside, words, close });
            before.near = true;
        } else if code || words.iter().all(|run| run.code || run.text.trim().is_empty()) {
            let text = letters(&words);
            match out.last_mut() {
                Some(Block::Code { text: last, .. }) if before.near => {
                    last.push('\n');
                    last.push_str(text.trim_end());
                }
                _ => out.push(Block::Code { text: text.trim_end().into(), inside: 0 }),
            }
            before.near = true;
        } else {
            trim(&mut words);
            // Below a row of a list, and as far from the side: it belongs to that row.
            let more = left >= 300 || list.is_some_and(|list| list != "0");
            let inside = if more && !quote { before.lists.len() } else { 0 };
            if inside == 0 {
                before.lists.clear();
            }
            let texts = matches!(out.last(), Some(Block::Text { .. } | Block::Item { .. }));
            out.push(Block::Text { words, inside, quote, close: close && texts });
            before.near = true;
        }
        before.below = below;
        before.style = style.map(str::to_string);
        if !self.boxes.is_empty() {
            out.append(&mut self.boxes);
            *before = Before::default();
        }
    }

    /// The letters in a paragraph, a link, a run and so on.
    fn words(&mut self, node: &Node, look: &Run, out: &mut Words) {
        for n in &node.inside {
            match n.name() {
                "r" => {
                    let about = n.child("rPr");
                    let own = Look::read(None, about);
                    let style = about.and_then(|a| a.value("rStyle"));
                    let say = |what: fn(&Look) -> Option<bool>, usual: bool| {
                        let style = style.as_deref().and_then(|s| self.styles.say(Some(s), what));
                        what(&own).or(style).unwrap_or(usual)
                    };
                    if say(|l| l.hidden, false) {
                        continue;
                    }
                    let look = Run {
                        bold: say(|l| l.bold, look.bold),
                        italic: say(|l| l.italic, look.italic),
                        struck: say(|l| l.struck, look.struck),
                        code: say(|l| l.code, look.code),
                        ..look.clone()
                    };
                    self.words(n, &look, out);
                }
                "t" => {
                    let kept = n.get("space").as_deref() == Some("preserve");
                    let text: String = n.inside.iter().map(|t| t.text.as_ref()).collect();
                    self.put(if kept { &text } else { text.trim() }, look, out);
                }
                "instrText" => {
                    if let Some(field) = self.fields.last_mut().filter(|f| f.code) {
                        field.text.extend(n.inside.iter().map(|t| t.text.as_ref()));
                    }
                }
                "fldChar" => match n.get("fldCharType").as_deref() {
                    Some("begin") => self.fields.push(Field { code: true, text: String::new(), link: None }),
                    Some("separate") => {
                        if let Some(field) = self.fields.last_mut() {
                            field.code = false;
                            field.link = address(&field.text);
                        }
                    }
                    Some("end") => {
                        self.fields.pop();
                    }
                    _ => {}
                },
                "fldSimple" => {
                    let link = n.get("instr").and_then(|text| address(&text)).or(look.link.clone());
                    self.words(n, &Run { link, ..look.clone() }, out);
                }
                "hyperlink" => {
                    let link = n.get("id").and_then(|id| self.links.get(id.as_ref())).filter(|l| l.web);
                    let link = link.map(|l| l.to.clone());
                    self.words(n, &Run { link, ..look.clone() }, out);
                }
                "tab" | "ptab" => self.put("\t", look, out),
                "br" if matches!(n.get("type").as_deref(), Some("page" | "column")) => {}
                "br" | "cr" => self.put("\n", look, out),
                "noBreakHyphen" => self.put("-", look, out),
                "sym" => {
                    let code = n.get("char").and_then(|c| u32::from_str_radix(&c, 16).ok()).unwrap_or(0);
                    self.put(symbol(&n.get("font").unwrap_or_default(), code), look, out);
                }
                kind @ ("footnoteReference" | "endnoteReference") => {
                    if let Some(id) = n.get("id") {
                        let kind = if kind == "footnoteReference" {
                            "footnoteReference"
                        } else {
                            "endnoteReference"
                        };
                        self.notes.push((kind, id.into_owned()));
                        self.put(
                            &format!("[{}]", self.notes.len()),
                            &Run { link: None, ..look.clone() },
                            out,
                        );
                    }
                }
                "txbxContent" => {
                    let blocks = self.blocks(n);
                    self.boxes.extend(blocks);
                }
                // Part of a formula: one above the other, or a small one on top.
                "f" if n.child("num").is_some() => {
                    for (i, part) in ["num", "den"].iter().filter_map(|name| n.child(name)).enumerate() {
                        if i > 0 {
                            self.put("/", look, out);
                        }
                        self.words(part, look, out);
                    }
                }
                "sup" if !n.inside.is_empty() => {
                    self.put("^", look, out);
                    self.words(n, look, out);
                }
                "" | "pPr" | "rPr" | "del" | "moveFrom" | "delText" | "Fallback" | "sdtPr"
                | "annotationRef" | "footnoteRef" | "endnoteRef" => {}
                _ => self.words(n, look, out),
            }
        }
    }

    fn put(&self, text: &str, look: &Run, out: &mut Words) {
        if self.fields.iter().any(|field| field.code) {
            return;
        }
        let link = look.link.clone().or_else(|| self.fields.iter().rev().find_map(|f| f.link.clone()));
        add(out, Run { text: text.into(), link, ..look.clone() });
    }

    fn table(&mut self, tbl: &Node, out: &mut Vec<Block>) {
        let mut rows: Vec<Vec<Vec<Block>>> = Vec::new();
        for row in through(tbl, "tr") {
            if row.child("trPr").is_some_and(|about| about.child("del").is_some()) {
                continue;
            }
            let mut cells = Vec::new();
            for cell in through(row, "tc") {
                let about = cell.child("tcPr");
                // Cells that became one, across or down. The rest of them stays empty.
                let wide =
                    about.and_then(|a| a.child("gridSpan")).and_then(|n| n.tag.number("val")).unwrap_or(1);
                let down = about
                    .and_then(|a| a.child("vMerge"))
                    .is_some_and(|n| n.get("val").as_deref() != Some("restart"));
                cells.push(if down { Vec::new() } else { self.blocks(cell) });
                cells.extend((1..wide.min(60)).map(|_| Vec::new()));
            }
            rows.push(cells);
        }
        // One cell is only a frame around the text.
        if rows.len() == 1 && rows[0].len() == 1 {
            out.append(&mut rows[0][0]);
            return;
        }
        let mut rows: Vec<Vec<Words>> =
            rows.iter().map(|row| row.iter().map(|cell| in_one(cell)).collect()).collect();
        // The names of the columns are bold by themselves, too.
        if rows
            .first()
            .is_some_and(|row| row.iter().flatten().all(|run| run.bold || run.text.trim().is_empty()))
        {
            rows[0].iter_mut().flatten().for_each(|run| run.bold = false);
        }
        if rows.iter().flatten().any(|cell| !cell.is_empty()) {
            out.push(Block::Table(rows));
        }
    }
}

/// True for "☒ Send it", false for "☐ Send it". None if it has no box in front, or more than one.
fn ticked(text: &str) -> Option<bool> {
    let text = text.trim_start();
    let mut all = text.chars();
    let done = match all.next()? {
        '☐' => false,
        '☑' | '☒' => true,
        _ => return None,
    };
    (all.next()?.is_whitespace() && !text[3..].contains(['☐', '☑', '☒'])).then_some(done)
}

/// What the paragraph before this one was like.
#[derive(Default)]
struct Before {
    style: Option<String>,
    below: i64,
    /// There was one, and no empty line after it.
    near: bool,
    /// The levels of the list that is going on.
    lists: Vec<usize>,
}

/// The rows of a table or the cells of a row, also when something is wrapped around them.
fn through<'n, 'a>(node: &'n Node<'a>, name: &'n str) -> Vec<&'n Node<'a>> {
    let mut out = Vec::new();
    for n in &node.inside {
        match n.name() {
            found if found == name => out.push(n),
            "sdt" | "sdtContent" | "ins" | "customXml" | "moveTo" => out.extend(through(n, name)),
            _ => {}
        }
    }
    out
}

/// Everything in a cell or a note, as one text with a line for every part.
fn in_one(blocks: &[Block]) -> Words {
    let mut out = Words::new();
    let line = |words: &[Run], out: &mut Words| {
        if !out.is_empty() {
            add(out, plain("\n"));
        }
        words.iter().for_each(|run| add(out, run.clone()));
    };
    for block in blocks {
        match block {
            Block::Heading(_, words) | Block::Text { words, .. } => line(words, &mut out),
            Block::Item { mark, words, .. } => {
                let mark = match mark {
                    Mark::Number(_, label) => format!("{label} "),
                    _ => "• ".into(),
                };
                let mut all = vec![plain(mark)];
                words.iter().for_each(|run| add(&mut all, run.clone()));
                line(&all, &mut out);
            }
            Block::Code { text, .. } => line(&[Run { code: true, ..plain(text.as_str()) }], &mut out),
            Block::Table(rows) => {
                for row in rows {
                    let cells: Vec<String> =
                        row.iter().map(|c| letters(c)).filter(|t| !t.is_empty()).collect();
                    line(&[plain(cells.join("  "))], &mut out);
                }
            }
            Block::Line => {}
        }
    }
    out
}

/// The address in `HYPERLINK "https://example.com" \o "Hint"`.
fn address(text: &str) -> Option<String> {
    let rest = text.trim_start().strip_prefix("HYPERLINK")?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let link = rest.split('"').next()?;
    (!link.is_empty()).then(|| link.to_string())
}

/// Signs that Word takes from a special font.
fn symbol(font: &str, code: u32) -> &'static str {
    match (font.to_lowercase().as_str(), code & 0xFF) {
        ("wingdings", 0xFC) | ("wingdings 2", 0x50) => "✓",
        ("wingdings", 0xFB) | ("wingdings 2", 0x4F) => "✗",
        ("wingdings", 0xA8 | 0x6F | 0x71) | ("wingdings 2", 0xA3) => "☐",
        ("wingdings", 0xFE) | ("wingdings 2", 0x52) => "☑",
        ("wingdings", 0xFD) | ("wingdings 2", 0x54) => "☒",
        ("wingdings", 0xE0) | ("symbol", 0xAE) => "→",
        ("wingdings", 0xDF) | ("symbol", 0xAC) => "←",
        ("symbol", 0xB3) => "≥",
        ("symbol", 0xA3) => "≤",
        ("symbol", 0xB9) => "≠",
        ("symbol", 0xB1) => "±",
        ("symbol", 0xB0) => "°",
        _ => "•",
    }
}
