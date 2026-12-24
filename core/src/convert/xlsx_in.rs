//! Reads Excel files (.xlsx): every sheet becomes a table, with numbers and dates written the way
//! Excel shows them.

use super::Trouble;
use super::doc::{Block, Words, plain};
use super::pack::Zip;
use super::xml::{Bit, Node, Xml, text_of};
use crate::clock::Day;

/// Bigger tables than this aren't made to be read as text.
const MOST_CELLS: usize = 3_000_000;

pub fn read(bytes: &[u8]) -> Result<Vec<Block>, Trouble> {
    let zip = Zip::open(bytes)?;
    let part = |name: &str| zip.read(name).map(|bytes| text_of(&bytes));
    let target = |rels: &str, find: &dyn Fn(&Node) -> bool| -> Option<String> {
        let all = part(rels)?;
        let all = Node::read(&all);
        let found = all.child("Relationships")?.inside.iter().find(|n| find(n))?;
        Some(found.get("Target")?.into_owned())
    };
    let kind = |n: &Node, name: &str| n.get("Type").is_some_and(|t| t.ends_with(&format!("/{name}")));
    let main = target("_rels/.rels", &|n| kind(n, "officeDocument")).unwrap_or("xl/workbook.xml".into());
    let main = main.trim_start_matches('/').to_string();
    let (folder, name) = main.rsplit_once('/').unwrap_or(("", &main));
    let rels = format!("{folder}/_rels/{name}.rels");
    let full = |to: String| if to.starts_with('/') { to } else { format!("{folder}/{to}") };

    let book = part(&main).ok_or(Trouble::Damaged)?;
    let book = Node::read(&book);
    let book = book.child("workbook").ok_or(Trouble::Damaged)?;
    let old_mac = book.child("workbookPr").and_then(|n| n.get("date1904"));
    let old_mac = matches!(old_mac.as_deref(), Some("1" | "true"));
    let beside = |name: &str| part(&full(target(&rels, &|n| kind(n, name))?));
    let words = beside("sharedStrings").map(|text| shared(&text)).unwrap_or_default();
    let looks = beside("styles").map(|text| looks(&text)).unwrap_or_default();

    let sheets: Vec<&Node> = book.child("sheets").map(|s| s.all("sheet").collect()).unwrap_or_default();
    let shown = |n: &&&Node| !matches!(n.get("state").as_deref(), Some("hidden" | "veryHidden"));
    let some_shown = sheets.iter().any(|n| shown(&n));
    let mut out = Vec::new();
    let mut left = MOST_CELLS;
    for sheet in sheets.iter().filter(|n| !some_shown || shown(n)) {
        let id = sheet.get("id").unwrap_or_default().into_owned();
        // Charts have a page of their own. They have no cells.
        let is_it = |n: &Node| n.get("Id").as_deref() == Some(&id) && kind(n, "worksheet");
        let Some(text) = target(&rels, &is_it).and_then(|to| part(&full(to))) else { continue };
        let rows = cells(&text, &words, &looks, old_mac, &mut left)?;
        if rows.is_empty() {
            continue;
        }
        let name = sheet.get("name").unwrap_or_default().into_owned();
        out.push(Block::Heading(2, vec![plain(name)]));
        blocks(&rows, &mut out);
    }
    Ok(out)
}

/// One row of a sheet that has something in it.
struct Row {
    /// Which row it is, so empty ones above it can be noticed.
    number: usize,
    cells: Vec<Cell>,
}

struct Cell {
    column: usize,
    text: String,
    /// It's a word, not a number or a date.
    word: bool,
}

impl Row {
    /// The names of the columns are words, and there's more than one.
    fn is_head(&self) -> bool {
        self.cells.len() > 1 && self.cells.iter().all(|cell| cell.word)
    }
}

/// Most of a sheet is a table. But there can be a title above it, a note below it, or another table with
/// its own title. Those stand alone in their row.
fn blocks(rows: &[Row], out: &mut Vec<Block>) {
    let mut table = 0;
    let mut i = 0;
    while i < rows.len() {
        let after_gap = i > 0 && rows[i].number > rows[i - 1].number + 1;
        let alone = rows[i..].iter().take_while(|row| row.cells.len() == 1).count();
        let next = rows.get(i + alone);
        let beside = next.map_or(after_gap, |next| (i == 0 || after_gap) && next.is_head());
        if alone == 0 || !beside {
            i += 1;
            continue;
        }
        out.extend(to_table(&rows[table..i]));
        for (n, row) in rows[i..i + alone].iter().enumerate() {
            let text = &row.cells[0].text;
            let title = n == 0 && next.is_some() && text.chars().count() < 100 && !text.contains('\n');
            let words = vec![plain(text.as_str())];
            out.push(match title {
                true => Block::Heading(3, words),
                false => Block::Text { words, inside: 0, quote: false, close: false },
            });
        }
        i += alone;
        table = i;
    }
    out.extend(to_table(&rows[table..]));
}

/// Only with the columns that have something in them.
fn to_table(rows: &[Row]) -> Option<Block> {
    let mut used: Vec<usize> = rows.iter().flat_map(|row| &row.cells).map(|cell| cell.column).collect();
    used.sort_unstable();
    used.dedup();
    let one = |row: &Row| {
        let mut line = vec![Words::new(); used.len()];
        for cell in &row.cells {
            if let Ok(at) = used.binary_search(&cell.column) {
                line[at] = vec![plain(cell.text.as_str())];
            }
        }
        line
    };
    (!rows.is_empty()).then(|| Block::Table(rows.iter().map(one).collect()))
}

/// Texts that are used in cells. Excel keeps each one once.
fn shared(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut xml = Xml::new(text);
    let mut inside = false;
    while let Some(bit) = xml.next() {
        match bit {
            Bit::Open(tag) => match tag.name {
                "si" => out.push(String::new()),
                "t" => inside = true,
                "rPh" => xml.leave_out(), // how to say it in Japanese
                _ => {}
            },
            Bit::Close("t") => inside = false,
            Bit::Text(text) if inside => {
                if let Some(last) = out.last_mut() {
                    last.push_str(&text);
                }
            }
            _ => {}
        }
    }
    out
}

/// How the numbers of every kind of cell are written.
fn looks(text: &str) -> Vec<Look> {
    let all = Node::read(text);
    let Some(all) = all.child("styleSheet") else { return Vec::new() };
    let own: Vec<(i64, String)> = all
        .child("numFmts")
        .iter()
        .flat_map(|list| list.all("numFmt"))
        .filter_map(|n| Some((n.tag.number("numFmtId")?, n.get("formatCode")?.into_owned())))
        .collect();
    let one = |n: &Node| {
        let id = n.tag.number("numFmtId").unwrap_or(0);
        let code = own.iter().find(|(own, _)| *own == id).map(|(_, code)| code.as_str());
        Look::new(code.unwrap_or(built_in(id)))
    };
    all.child("cellXfs").iter().flat_map(|list| list.all("xf")).map(one).collect()
}

/// The ones every Excel knows. They aren't saved in the file.
fn built_in(id: i64) -> &'static str {
    match id {
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        5 | 6 => "$#,##0",
        7 | 8 => "$#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 | 13 => "General",
        14 => "m/d/yyyy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yyyy h:mm",
        37 | 38 => "#,##0;(#,##0)",
        39 | 40 => "#,##0.00;(#,##0.00)",
        41 => "#,##0;(#,##0);-",
        42 => "$#,##0;($#,##0);-",
        43 => "#,##0.00;(#,##0.00);-",
        44 => "$#,##0.00;($#,##0.00);-",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mm:ss.0",
        49 => "@",
        _ => "General",
    }
}

/// "BC12" is column 54, row 11, counting from 0.
fn place(name: &str) -> Option<(usize, usize)> {
    let letters = name.bytes().take_while(u8::is_ascii_alphabetic).count();
    let column =
        name[..letters].bytes().fold(0, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1);
    Some((column.checked_sub(1)?, name[letters..].parse::<usize>().ok()?.checked_sub(1)?))
}

fn cells(
    text: &str,
    words: &[String],
    looks: &[Look],
    old_mac: bool,
    left: &mut usize,
) -> Result<Vec<Row>, Trouble> {
    let mut rows: Vec<Row> = Vec::new();
    let mut hidden: Vec<(usize, usize)> = Vec::new();
    let (mut row, mut column) = (0, 0);
    let (mut kind, mut look) = (String::new(), 0);
    let (mut value, mut inside) = (String::new(), false);
    let (mut formula, mut in_formula) = (String::new(), false);
    let mut xml = Xml::new(text);
    while let Some(bit) = xml.next() {
        match bit {
            Bit::Open(tag) => match tag.name {
                "col" if matches!(tag.get("hidden").as_deref(), Some("1" | "true")) => {
                    let from = tag.number("min").unwrap_or(1).max(1) as usize - 1;
                    hidden.push((from, tag.number("max").unwrap_or(0).max(0) as usize));
                }
                "row" => {
                    if let Some(n) = tag.number("r") {
                        row = (n.max(1) - 1) as usize;
                    }
                    column = 0;
                    if matches!(tag.get("hidden").as_deref(), Some("1" | "true")) {
                        xml.leave_out();
                        row += 1;
                    } else {
                        rows.push(Row { number: row, cells: Vec::new() });
                    }
                }
                "c" => {
                    if let Some((c, _)) = tag.get("r").and_then(|name| place(&name)) {
                        column = c;
                    }
                    kind = tag.get("t").unwrap_or_default().into_owned();
                    look = tag.number("s").unwrap_or(0).max(0) as usize;
                    value.clear();
                    formula.clear();
                }
                "v" | "t" => inside = true,
                "f" => in_formula = true,
                "rPh" => xml.leave_out(),
                // Everything after the cells: settings, links, pictures.
                "mergeCells" | "conditionalFormatting" | "dataValidations" | "hyperlinks" | "extLst" => {
                    xml.leave_out()
                }
                _ => {}
            },
            Bit::Text(text) if inside => value.push_str(&text),
            Bit::Text(text) if in_formula => formula.push_str(&text),
            Bit::Close("v" | "t") => inside = false,
            Bit::Close("f") => in_formula = false,
            Bit::Close("c") => {
                let text = match kind.as_str() {
                    // Nobody has worked it out yet. Excel does that when the file is opened there.
                    _ if value.is_empty() && !formula.is_empty() => format!("={formula}"),
                    "s" => value
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| words.get(n))
                        .cloned()
                        .unwrap_or_default(),
                    "b" => if value.trim() == "1" { "TRUE" } else { "FALSE" }.to_string(),
                    "str" | "inlineStr" | "e" | "d" => value.clone(),
                    _ => match value.trim().parse::<f64>() {
                        Ok(n) => looks.get(look).map_or_else(|| general(n), |look| look.write(n, old_mac)),
                        Err(_) => value.clone(),
                    },
                };
                let text = text.replace("_x000D_", "").replace("\r\n", "\n");
                if let Some(row) = rows.last_mut().filter(|_| !text.trim().is_empty()) {
                    *left = left.checked_sub(1).ok_or(Trouble::TooBig)?;
                    let word = matches!(kind.as_str(), "s" | "str" | "inlineStr");
                    row.cells.push(Cell { column, text: text.trim().into(), word });
                }
                column += 1;
            }
            Bit::Close("row") => row += 1,
            _ => {}
        }
    }
    let is_hidden = |column: usize| hidden.iter().any(|(from, to)| (*from..*to).contains(&column));
    rows.iter_mut().for_each(|row| row.cells.retain(|cell| !is_hidden(cell.column)));
    // Empty rows only make it longer.
    rows.retain(|row| !row.cells.is_empty());
    Ok(rows)
}

/// A number the way Excel writes it when nobody chose how.
fn general(n: f64) -> String {
    let big = n.abs();
    if n == n.trunc() && big < 1e11 {
        return format!("{n:.0}").replace("-0", if n == 0.0 { "0" } else { "-0" });
    }
    if (1e-5..1e11).contains(&big) {
        // Eleven letters is what fits in a normal cell. It also hides 0.1 + 0.2 = 0.30000000000000004.
        let whole = big.log10().floor().max(0.0) as usize + 1;
        let text = format!("{n:.*}", 10usize.saturating_sub(whole));
        return if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').into()
        } else {
            text
        };
    }
    let text = format!("{n:.5e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let digits =
        if digits.contains('.') { digits.trim_end_matches('0').trim_end_matches('.') } else { digits };
    let power: i32 = power.parse().unwrap_or(0);
    format!("{digits}E{}{:02}", if power < 0 { '-' } else { '+' }, power.abs())
}

/// How the numbers in a cell are written, like "#,##0.00" or "mmm d, yyyy".
#[derive(Clone, Default)]
struct Look {
    /// One for all numbers. Or one for above zero, one for below, and one for zero.
    parts: Vec<Vec<Piece>>,
}

#[derive(Clone, PartialEq, Debug)]
enum Piece {
    /// Letters that stay as they are.
    Word(String),
    /// A digit: "0" always shows, "#" and "?" only when there is one.
    Digit(bool),
    Dot,
    Comma,
    Percent,
    Power,
    /// A part of a date or a time, and how many letters it has: "yyyy" or "hh".
    Time(char, usize),
    /// "AM/PM", or true for "A/P".
    Half(bool),
    /// Hours that go on past 24.
    Total(char),
    General,
    /// The text of the cell.
    Text,
}

impl Look {
    fn new(code: &str) -> Look {
        let mut parts = vec![Vec::new()];
        let mut rest = code;
        while let Some(c) = rest.chars().next() {
            let now = parts.last_mut().unwrap();
            let mut long = c.len_utf8();
            let low = rest.to_ascii_lowercase();
            match c {
                ';' => parts.push(Vec::new()),
                '"' => {
                    let end = rest[1..].find('"').map_or(rest.len() - 1, |end| end);
                    now.push(Piece::Word(rest[1..1 + end].into()));
                    long = (end + 2).min(rest.len());
                }
                '\\' => {
                    if let Some(next) = rest[1..].chars().next() {
                        now.push(Piece::Word(next.into()));
                        long += next.len_utf8();
                    }
                }
                // As much room as that letter takes, or that letter over and over.
                '_' | '*' => {
                    let next = rest[1..].chars().next();
                    long += next.map_or(0, char::len_utf8);
                    if c == '_' && next != Some('(') && next != Some(')') {
                        now.push(Piece::Word(" ".into()));
                    }
                }
                '[' => {
                    let end = rest.find(']').unwrap_or(rest.len() - 1);
                    let inside = &rest[1..end];
                    let same =
                        |c: char| !inside.is_empty() && inside.chars().all(|x| x.eq_ignore_ascii_case(&c));
                    if let Some(c) = ['h', 'm', 's'].into_iter().find(|c| same(*c)) {
                        now.push(Piece::Total(c));
                    } else if let Some(money) = inside.strip_prefix('$') {
                        // [$₱-3409] is the peso sign, and which country it's for.
                        now.push(Piece::Word(money.split('-').next().unwrap_or_default().into()));
                    }
                    long = end + 1;
                }
                '0' => now.push(Piece::Digit(true)),
                '#' | '?' => now.push(Piece::Digit(false)),
                '.' => now.push(Piece::Dot),
                ',' => now.push(Piece::Comma),
                '%' => now.push(Piece::Percent),
                '@' => now.push(Piece::Text),
                _ if low.starts_with("general") => {
                    now.push(Piece::General);
                    long = 7;
                }
                _ if low.starts_with("e+") || low.starts_with("e-") => {
                    now.push(Piece::Power);
                    long = 2;
                }
                _ if low.starts_with("am/pm") => {
                    now.push(Piece::Half(false));
                    long = 5;
                }
                _ if low.starts_with("a/p") => {
                    now.push(Piece::Half(true));
                    long = 3;
                }
                'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => {
                    let same = rest.chars().take_while(|x| x.eq_ignore_ascii_case(&c)).count();
                    now.push(Piece::Time(c.to_ascii_lowercase(), same));
                    long = same;
                }
                _ => now.push(Piece::Word(c.into())),
            }
            rest = &rest[long..];
        }
        // "m" is a month, unless hours come before it or seconds come after it.
        for part in &mut parts {
            let times: Vec<usize> =
                (0..part.len()).filter(|i| matches!(part[*i], Piece::Time(..) | Piece::Total(_))).collect();
            for (i, at) in times.iter().enumerate() {
                let is = |i: Option<usize>, c: char| {
                    i.and_then(|i| times.get(i))
                        .is_some_and(|at| matches!(part[*at], Piece::Time(x, _) | Piece::Total(x) if x == c))
                };
                let minutes = is(i.checked_sub(1), 'h') || is(Some(i + 1), 's');
                if let Piece::Time(c @ 'm', _) = &mut part[*at]
                    && minutes
                {
                    *c = 'n';
                }
            }
        }
        Look { parts }
    }

    fn write(&self, n: f64, old_mac: bool) -> String {
        let numbers = self.parts.len().min(3);
        let (at, n) = match numbers {
            2.. if n < 0.0 && !self.parts[1].is_empty() => (1, -n),
            3 if n == 0.0 => (2, n),
            _ => (0, n),
        };
        let Some(part) = self.parts.get(at) else { return general(n) };
        if part.is_empty() && self.parts.len() > 1 {
            return String::new();
        }
        let has = |what: fn(&Piece) -> bool| part.iter().any(what);
        if has(|p| matches!(p, Piece::Time(..) | Piece::Total(_) | Piece::Half(_))) {
            return date(part, n, old_mac).unwrap_or_else(|| general(n));
        }
        if has(|p| matches!(p, Piece::Digit(_))) {
            return number(part, n);
        }
        let one = |p: &Piece| match p {
            Piece::Word(word) => word.clone(),
            Piece::General | Piece::Text => general(n),
            Piece::Percent => "%".into(),
            Piece::Dot => ".".into(),
            Piece::Comma => ",".into(),
            _ => String::new(),
        };
        if part.is_empty() { general(n) } else { part.iter().map(one).collect::<String>().trim().into() }
    }
}

fn number(part: &[Piece], n: f64) -> String {
    let first = part.iter().position(|p| matches!(p, Piece::Digit(_))).unwrap_or(0);
    let last = part.iter().rposition(|p| matches!(p, Piece::Digit(_))).unwrap_or(0);
    let dot = part.iter().position(|p| *p == Piece::Dot);
    let power = part.iter().position(|p| *p == Piece::Power);
    let end = dot.or(power).unwrap_or(part.len());
    // A comma between digits groups them. After the last digit, it divides by a thousand.
    let grouped = part[first..end.min(last)].contains(&Piece::Comma);
    let thousands = part[last..].iter().skip(1).take_while(|p| **p == Piece::Comma).count();
    let least = part[..end].iter().filter(|p| **p == Piece::Digit(true)).count();
    let after = dot.map_or(&part[0..0], |dot| &part[dot..power.unwrap_or(part.len())]);
    let (all, always) = (
        after.iter().filter(|p| matches!(p, Piece::Digit(_))).count(),
        after.iter().filter(|p| **p == Piece::Digit(true)).count(),
    );
    let mut n = n / 1000f64.powi(thousands as i32);
    n *= 100f64.powi(part.iter().filter(|p| **p == Piece::Percent).count() as i32);
    let mut text = if power.is_some() {
        let text = format!("{:.all$e}", n.abs());
        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let power: i32 = power.parse().unwrap_or(0);
        format!("{digits}E{}{:02}", if power < 0 { '-' } else { '+' }, power.abs())
    } else {
        // Halves go up, like in Excel. 2.675 is a tiny bit less than that inside a computer.
        let near = n.abs() * (1.0 + 1e-14);
        let scale = 10f64.powi(all as i32);
        let round = if near * scale < 1e15 { (near * scale + 0.5).floor() / scale } else { near };
        format!("{round:.all$}")
    };
    if power.is_none() {
        let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
        let mut rest = rest.to_string();
        while rest.len() > always && rest.ends_with('0') {
            rest.pop();
        }
        let whole = if whole == "0" && least == 0 { "" } else { whole };
        let whole = format!("{whole:0>least$}");
        let mut out = String::new();
        for (i, digit) in whole.chars().enumerate() {
            if grouped && i > 0 && (whole.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(digit);
        }
        if dot.is_some() && all > 0 && (!rest.is_empty() || always > 0) {
            out.push('.');
            out.push_str(&rest);
        }
        text = out;
    }
    let words = |part: &[Piece]| -> String {
        let one = |p: &Piece| match p {
            Piece::Word(word) => word.clone(),
            Piece::Percent => "%".into(),
            _ => String::new(),
        };
        part.iter().map(one).collect()
    };
    let minus = if n < 0.0 && text.contains(|c: char| ('1'..='9').contains(&c)) { "-" } else { "" };
    format!("{minus}{}{text}{}", words(&part[..first]), words(&part[last + 1..])).trim().to_string()
}

/// Excel counts days from 1900. The part after the dot is the time.
fn date(part: &[Piece], n: f64, old_mac: bool) -> Option<String> {
    if !(0.0..2_958_466.0).contains(&n) {
        return None;
    }
    let parts_of_second = part.windows(2).find(|w| matches!(w, [Piece::Dot, Piece::Digit(_)])).is_some();
    // Excel doesn't round a time up, except for the tiny errors of the number itself.
    let seconds =
        if parts_of_second { (n * 864_000.0 + 0.5).floor() / 10.0 } else { (n * 86400.0 + 0.5).floor() };
    let (days, second) = ((seconds / 86400.0).floor() as i64, seconds.rem_euclid(86400.0));
    // It thinks that February 1900 had 29 days.
    let days = if old_mac {
        days + 1462
    } else if days < 60 {
        days + 1
    } else {
        days
    };
    let day = Day::new(1899, 12, 30)?.plus(days as i32);
    let (year, month, date) = day.parts();
    let (hour, minute, whole) = ((second / 3600.0) as u32, (second / 60.0) as u32 % 60, second as u32 % 60);
    let half_day = part.iter().any(|p| matches!(p, Piece::Half(_)));
    let shown_hour = if half_day { (hour + 11) % 12 + 1 } else { hour };
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let (month_name, day_name) = (MONTHS[month as usize - 1], DAYS[day.weekday() as usize]);
    let pad = |n: u32, long: usize| if long > 1 { format!("{n:02}") } else { n.to_string() };
    let mut out = String::new();
    for (i, piece) in part.iter().enumerate() {
        match piece {
            Piece::Word(word) => out.push_str(word),
            Piece::Time('y', long) => {
                out.push_str(&if *long > 2 { year.to_string() } else { format!("{:02}", year % 100) })
            }
            Piece::Time('m', long) => out.push_str(&match long {
                1 | 2 => pad(month, *long),
                3 => month_name[..3].to_string(),
                5 => month_name[..1].to_string(),
                _ => month_name.to_string(),
            }),
            Piece::Time('d', long) => out.push_str(&match long {
                1 | 2 => pad(date, *long),
                3 => day_name[..3].to_string(),
                _ => day_name.to_string(),
            }),
            Piece::Time('h', long) => out.push_str(&pad(shown_hour, *long)),
            Piece::Time('n', long) => out.push_str(&pad(minute, *long)),
            Piece::Time('s', long) => out.push_str(&pad(whole, *long)),
            Piece::Total(c) => {
                let size = match c {
                    'h' => 3600.0,
                    'm' => 60.0,
                    _ => 1.0,
                };
                out.push_str(&format!("{}", (n * 86400.0 / size + 1e-7) as i64));
            }
            Piece::Half(short) => {
                let text = if hour < 12 { "AM" } else { "PM" };
                out.push_str(if *short { &text[..1] } else { text });
            }
            Piece::Dot => out.push('.'),
            Piece::Comma => out.push(','),
            Piece::Digit(_) if i > 0 && matches!(part[i - 1], Piece::Dot) => {
                out.push_str(&format!("{:.0}", second.fract() * 10.0));
            }
            Piece::Percent => out.push('%'),
            _ => {}
        }
    }
    Some(out.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        let write = |code: &str, n: f64| Look::new(code).write(n, false);
        for (code, n, wanted) in [
            ("General", 5.0, "5"),
            ("General", 0.1 + 0.2, "0.3"),
            ("General", -0.0, "0"),
            ("General", 1234567.891, "1234567.891"),
            ("General", 1e15, "1E+15"),
            ("0.00", 2.675, "2.68"),
            ("0.00", -0.001, "0.00"),
            ("#,##0", 1234567.0, "1,234,567"),
            ("#,##0.00;(#,##0.00)", -1234.5, "(1,234.50)"),
            ("0%", 0.125, "13%"),
            ("0.0#%", 0.125, "12.5%"),
            ("[$₱-3409]#,##0.00", 1500.0, "₱1,500.00"),
            ("\"₱\"#,##0.00", -20.0, "-₱20.00"),
            ("_(\"$\"* #,##0.00_);_(\"$\"* \\(#,##0.00\\);_(\"$\"* \"-\"??_);_(@_)", 99.5, "$99.50"),
            ("_(\"$\"* #,##0.00_);_(\"$\"* \\(#,##0.00\\);_(\"$\"* \"-\"??_);_(@_)", -99.5, "$(99.50)"),
            ("_(\"$\"* #,##0.00_);_(\"$\"* \\(#,##0.00\\);_(\"$\"* \"-\"??_);_(@_)", 0.0, "$-"),
            ("000000", 1234.0, "001234"),
            ("0.0,,\"M\"", 2_500_000.0, "2.5M"),
            ("0.00E+00", 12345.0, "1.23E+04"),
            ("0 \"pcs\"", 12.0, "12 pcs"),
            (";;;", 12.0, ""),
        ] {
            assert_eq!(write(code, n), wanted, "{code} {n}");
        }
    }

    /// Rows written like "Item, Price". A number is a number, and an empty line is an empty row.
    fn sheet(text: &str) -> Vec<Block> {
        let cell = |(column, text): (usize, &str)| {
            let text = text.trim().to_string();
            Cell { column, word: text.parse::<f64>().is_err(), text }
        };
        let row = |(number, line): (usize, &str)| {
            let cells = line.split(',').enumerate().filter(|(_, text)| !text.trim().is_empty());
            Row { number, cells: cells.map(cell).collect() }
        };
        let rows: Vec<Row> = text.lines().enumerate().map(row).filter(|row| !row.cells.is_empty()).collect();
        let mut out = Vec::new();
        blocks(&rows, &mut out);
        out
    }

    #[test]
    fn titles() {
        let look = |text: &str| {
            let blocks = sheet(text);
            let one = |block: &Block| match block {
                Block::Heading(_, words) => format!("title {}", super::super::doc::letters(words)),
                Block::Text { words, .. } => format!("text {}", super::super::doc::letters(words)),
                Block::Table(rows) => format!("table {} x {}", rows.len(), rows[0].len()),
                _ => "?".into(),
            };
            blocks.iter().map(one).collect::<Vec<_>>().join(", ")
        };
        assert_eq!(look("Item,Price\nPaper,120\nInk,300"), "table 3 x 2");
        // The title, a line under it, and a note at the end.
        let sheet = "Budget 2027\nMade by Ana\n\nItem,Price\nPaper,120\nTotal,120\n\nPrices can change.";
        assert_eq!(look(sheet), "title Budget 2027, text Made by Ana, table 3 x 2, text Prices can change.");
        // Two tables, each with its own title. The second one starts in another column.
        let two = "Rooms\nName,Size\nA,20\n\n,,People\n,,Name,Age\n,,Leo,30";
        assert_eq!(look(two), "title Rooms, table 2 x 2, title People, table 2 x 2");
        // These are part of the table: names of groups, a gap, and a total.
        assert_eq!(look("Food\nRice,50\nFish,90\n\nTotal,140"), "table 4 x 2");
        assert_eq!(look("Item,Price\nFood\nRice,50\nFish,90"), "table 4 x 2");
        // A list has only one column.
        assert_eq!(look("Name\nAna\nLeo"), "table 3 x 1");
    }

    #[test]
    fn dates() {
        let write = |code: &str, n: f64| Look::new(code).write(n, false);
        for (code, n, wanted) in [
            ("m/d/yyyy", 46380.0, "12/24/2026"),
            ("mmm d, yyyy", 46380.0, "Dec 24, 2026"),
            ("dddd, mmmm dd", 46380.0, "Thursday, December 24"),
            ("d-mmm-yy", 1.0, "1-Jan-00"),
            ("yyyy-mm-dd hh:mm", 46_380.999_999_999, "2026-12-25 00:00"),
            ("h:mm AM/PM", 0.625, "3:00 PM"),
            ("h:mm:ss", 0.000_011_574_074, "0:00:01"),
            ("[h]:mm", 1.5, "36:00"),
            ("mm:ss.0", 0.000_712_962_96, "01:01.6"),
            ("[$-409]mmm\\-yy;@", 46380.0, "Dec-26"),
        ] {
            assert_eq!(write(code, n), wanted, "{code} {n}");
        }
        assert_eq!(Look::new("yyyy").write(0.0, true), "1904");
        assert_eq!(place("BC12"), Some((54, 11)));
        assert_eq!(place("12"), None);
    }
}
