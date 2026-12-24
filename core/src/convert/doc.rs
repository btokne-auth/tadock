//! What a document is made of, whatever kind of file it came from, and how it's written as plain text
//! and as Markdown.

/// Letters that look the same.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub struck: bool,
    /// Where a click on it goes.
    pub link: Option<String>,
}

pub type Words = Vec<Run>;

/// What is in front of a row in a list.
#[derive(Clone, PartialEq, Debug)]
pub enum Mark {
    Dot,
    /// Its place in the list, and how the document writes it: 3 can be "3.", "c)" or "1.3".
    Number(u32, String),
    /// A box that is ticked or not.
    Tick(bool),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Block {
    /// 1 is the largest, 6 the smallest.
    Heading(u8, Words),
    /// `inside` is how deep it is in a list. `close` means right below the one before it, with no
    /// empty line between them.
    Text {
        words: Words,
        inside: usize,
        quote: bool,
        close: bool,
    },
    Item {
        mark: Mark,
        inside: usize,
        words: Words,
        close: bool,
    },
    /// Every space counts.
    Code {
        text: String,
        inside: usize,
    },
    /// Rows of cells. The first row has the names of the columns.
    Table(Vec<Vec<Words>>),
    /// A line from side to side.
    Line,
}

pub fn plain(text: impl Into<String>) -> Run {
    Run { text: text.into(), ..Run::default() }
}

/// Puts a run at the end, or joins it with the last one if they look the same.
pub fn add(words: &mut Words, run: Run) {
    if run.text.is_empty() {
        return;
    }
    match words.last_mut() {
        Some(last)
            if Run { text: String::new(), ..last.clone() } == Run { text: String::new(), ..run.clone() } =>
        {
            last.text.push_str(&run.text)
        }
        _ => words.push(run),
    }
}

/// Only the letters.
pub fn letters(words: &[Run]) -> String {
    words.iter().map(|run| run.text.as_str()).collect()
}

/// Leaves out spaces at both ends.
pub fn trim(words: &mut Words) {
    while let Some(first) = words.first_mut() {
        first.text = first.text.trim_start().into();
        if !first.text.is_empty() {
            break;
        }
        words.remove(0);
    }
    while let Some(last) = words.last_mut() {
        last.text.truncate(last.text.trim_end().len());
        if !last.text.is_empty() {
            break;
        }
        words.pop();
    }
}

/// Finds web and email addresses in plain letters, so a click on them works.
pub fn with_links(words: Words) -> Words {
    let mut out = Vec::new();
    for run in words {
        if run.link.is_some() || run.code || !(run.text.contains("://") || run.text.contains('@')) {
            add(&mut out, run);
            continue;
        }
        for part in run.text.split_inclusive(char::is_whitespace) {
            let start = part.find(|c: char| c.is_alphanumeric()).unwrap_or(0);
            let word = part[start..].trim_end();
            // "(see https://example.com/a)." doesn't end with a bracket or a dot.
            let mut end = word.len();
            while let Some(last) = word[..end].chars().next_back() {
                let left_open = last == ')' && word[..end].contains('(');
                if left_open
                    || !matches!(
                        last,
                        '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '"' | '\'' | '”' | '’' | '>'
                    )
                {
                    break;
                }
                end -= last.len_utf8();
            }
            let word = &word[..end];
            let low = word.to_lowercase();
            let link = if ["http://", "https://"].iter().any(|s| low.starts_with(s) && low.len() > s.len()) {
                Some(word.to_string())
            } else {
                word.split_once('@').and_then(|(name, home)| {
                    let fine = |s: &str| {
                        !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._%+-".contains(c))
                    };
                    let (site, end) = home.rsplit_once('.')?;
                    (fine(name)
                        && fine(site)
                        && end.len() > 1
                        && end.chars().all(|c| c.is_ascii_alphabetic()))
                    .then(|| format!("mailto:{word}"))
                })
            };
            let same = |text: &str, link| Run { text: text.into(), link, ..run.clone() };
            match link {
                Some(link) => {
                    add(&mut out, same(&part[..start], None));
                    add(&mut out, same(word, Some(link)));
                    add(&mut out, same(&part[start + end..], None));
                }
                None => add(&mut out, same(part, None)),
            }
        }
    }
    out
}

/// No empty line between these two.
fn close(this: &Block) -> bool {
    matches!(this, Block::Text { close: true, .. } | Block::Item { close: true, .. })
}

/// The document as plain text. Only what can be typed is left.
pub fn to_text(blocks: &[Block]) -> String {
    let mut out = String::new();
    // How wide the marks are that each row in a list is under.
    let mut under: Vec<usize> = Vec::new();
    for block in blocks {
        if !out.is_empty() {
            out.push_str(if close(block) { "\n" } else { "\n\n" });
        }
        let mut put = |first: String, text: &str| {
            let gap = " ".repeat(first.chars().count());
            for (i, line) in text.split('\n').enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                if !line.trim().is_empty() || i == 0 {
                    out.push_str(if i == 0 { &first } else { &gap });
                    out.push_str(line.trim_end());
                }
            }
        };
        match block {
            Block::Heading(_, words) => put(String::new(), &with_addresses(words)),
            Block::Text { words, inside, .. } => {
                put(" ".repeat(under.iter().take(*inside).sum()), &with_addresses(words))
            }
            Block::Code { text, inside } => put(" ".repeat(under.iter().take(*inside).sum()), text),
            Block::Item { mark, inside, words, .. } => {
                under.truncate(*inside);
                let mark = match mark {
                    Mark::Dot => "- ".to_string(),
                    Mark::Number(_, label) => format!("{label} "),
                    Mark::Tick(done) => (if *done { "[x] " } else { "[ ] " }).to_string(),
                };
                let first = " ".repeat(under.iter().sum()) + &mark;
                under.push(mark.chars().count());
                put(first, &with_addresses(words));
            }
            Block::Table(rows) => put(String::new(), &columns(rows)),
            Block::Line => put(String::new(), &"-".repeat(40)),
        }
        if !matches!(
            block,
            Block::Item { .. } | Block::Text { inside: 1.., .. } | Block::Code { inside: 1.., .. }
        ) {
            under.clear();
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// The letters, and the address of a link behind it when the letters don't show it.
fn with_addresses(words: &[Run]) -> String {
    let mut out = String::new();
    for run in words {
        out.push_str(&run.text);
        if let Some(link) = &run.link {
            let address = link.strip_prefix("mailto:").unwrap_or(link);
            if !run.text.trim().is_empty() && !same_place(&run.text, address) {
                out.push_str(&format!(" ({address})"));
            }
        }
    }
    out.replace('\u{A0}', " ")
}

/// "example.com" and "https://example.com/" are the same place.
fn same_place(text: &str, address: &str) -> bool {
    let bare = |s: &str| {
        let s = s.trim().to_lowercase();
        let s = s.strip_prefix("https://").or(s.strip_prefix("http://")).unwrap_or(&s).to_string();
        s.trim_start_matches("www.").trim_end_matches('/').to_string()
    };
    bare(text) == bare(address)
}

/// A column in plain text never gets wider than this. Longer text goes on below.
const WIDEST: usize = 60;

/// A table in plain text, with every column starting at the same place.
fn columns(rows: &[Vec<Words>]) -> String {
    let cells: Vec<Vec<Vec<String>>> = rows
        .iter()
        .map(|row| row.iter().map(|cell| wrap(&with_addresses(cell).replace('\t', " "), WIDEST)).collect())
        .collect();
    let count = cells.iter().map(Vec::len).max().unwrap_or(0);
    let wide = |c: usize| {
        let lines = cells.iter().filter_map(|row| row.get(c)).flatten();
        lines.map(|line| line.chars().count()).max().unwrap_or(0)
    };
    let widths: Vec<usize> = (0..count).map(wide).collect();
    let mut out = Vec::new();
    for (r, row) in cells.iter().enumerate() {
        for i in 0..row.iter().map(Vec::len).max().unwrap_or(1).max(1) {
            let mut line = String::new();
            for (cell, width) in row.iter().zip(&widths).filter(|(_, width)| **width > 0) {
                let text = cell.get(i).map_or("", String::as_str);
                line.push_str(text);
                line.extend(std::iter::repeat_n(' ', width - text.chars().count() + 2));
            }
            out.push(line.trim_end().to_string());
        }
        if r == 0 && cells.len() > 1 && count > 1 {
            let lines: Vec<String> = widths.iter().filter(|w| **w > 0).map(|w| "-".repeat(*w)).collect();
            out.push(lines.join("  "));
        }
    }
    out.join("\n")
}

/// Makes columns fit in the room there is. Narrow ones keep their size, and wide ones share what's left.
pub fn fit(widths: &[f32], room: f32) -> Vec<f32> {
    let mut order: Vec<usize> = (0..widths.len()).collect();
    order.sort_by(|a, b| widths[*a].total_cmp(&widths[*b]));
    let (mut out, mut left) = (widths.to_vec(), room);
    for (i, column) in order.iter().enumerate() {
        out[*column] = widths[*column].min(left / (order.len() - i) as f32);
        left -= out[*column];
    }
    out
}

/// Cuts text into lines, between words when that's possible.
fn wrap(text: &str, most: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for line in text.trim().split('\n') {
        let mut now = String::new();
        let mut long = 0;
        for word in line.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            if long > 0 && long + 1 + word.len() > most {
                lines.push(std::mem::take(&mut now));
                long = 0;
            }
            while word.len() > most {
                lines.push(word.drain(..most).collect());
            }
            if long > 0 {
                now.push(' ');
                long += 1;
            }
            long += word.len();
            now.extend(word);
        }
        lines.push(now);
    }
    lines
}

/// The document as Markdown.
pub fn to_markdown(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut under: Vec<usize> = Vec::new();
    let mut before: Option<&Block> = None;
    for block in blocks {
        let gap = |under: &[usize], inside: usize| " ".repeat(under.iter().take(inside).sum());
        let (first, rest, text) = match block {
            Block::Heading(level, words) => {
                let text = inline(words, false).replace('\n', " ");
                (format!("{} ", "#".repeat((*level).clamp(1, 6) as usize)), String::new(), text)
            }
            Block::Text { words, inside, quote, .. } => {
                let gap = gap(&under, *inside) + if *quote { "> " } else { "" };
                (gap.clone(), gap, lines(&inline(words, false)))
            }
            Block::Item { mark, inside, words, .. } => {
                under.truncate(*inside);
                let mark = match mark {
                    Mark::Dot => "- ".to_string(),
                    Mark::Number(n, _) => format!("{n}. "),
                    Mark::Tick(done) => (if *done { "- [x] " } else { "- [ ] " }).to_string(),
                };
                let gap: usize = under.iter().sum();
                let wide = if mark.starts_with('-') { 2 } else { mark.len() };
                under.push(wide);
                (" ".repeat(gap) + &mark, " ".repeat(gap + wide), lines(&inline(words, false)))
            }
            Block::Code { text, inside } => {
                let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
                let fence = "`".repeat(longest.max(2) + 1);
                let gap = gap(&under, *inside);
                (gap.clone(), gap, format!("{fence}\n{}\n{fence}", text.trim_end_matches('\n')))
            }
            Block::Table(rows) => (String::new(), String::new(), table(rows)),
            Block::Line => (String::new(), String::new(), "---".to_string()),
        };
        if text.trim().is_empty() && !matches!(block, Block::Item { .. }) {
            continue;
        }
        if let Some(before) = before {
            let texts = matches!((before, block), (Block::Text { inside: a, quote: q, .. }, Block::Text { inside: b, quote: r, .. }) if a == b && q == r);
            let items = matches!(
                (before, block),
                (Block::Item { .. } | Block::Text { inside: 1.., .. }, Block::Item { .. })
            );
            // Two lines right below each other need two spaces, or they become one line.
            out.push_str(match close(block) {
                true if texts => "  \n",
                true if items => "\n",
                _ if matches!(
                    (before, block),
                    (Block::Text { quote: true, .. }, Block::Text { quote: true, .. })
                ) =>
                {
                    "\n>\n"
                }
                _ => "\n\n",
            });
        }
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                out.push('\n');
            }
            if i == 0 || !line.is_empty() {
                out.push_str(if i == 0 { &first } else { &rest });
            }
            out.push_str(line);
        }
        if !matches!(
            block,
            Block::Item { .. } | Block::Text { inside: 1.., .. } | Block::Code { inside: 1.., .. }
        ) {
            under.clear();
        }
        before = Some(block);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Keeps a line from looking like something else, like a list, and keeps breaks between lines.
fn lines(text: &str) -> String {
    let safe = |line: &str| {
        let line = line.trim_start();
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        let after = |n: usize| line[n..].starts_with([' ', '\t']) || line.len() == n;
        let marks = line.bytes().take_while(|b| *b == b'#').count();
        let ruler = line.len() > 2
            && ["-", "=", "_"].iter().any(|c| line.replace([' ', '\t'], "").replace(c, "").is_empty());
        let mark = (1..=6).contains(&marks) && after(marks) || line.starts_with(['-', '+']) && after(1);
        if mark || line.starts_with('>') || ruler {
            format!("\\{line}")
        } else if (1..=9).contains(&digits) && line[digits..].starts_with(['.', ')']) && after(digits + 1) {
            format!("{}\\{}", &line[..digits], &line[digits..])
        } else {
            line.to_string()
        }
    };
    let all: Vec<&str> = text.split('\n').collect();
    let last = all.len() - 1;
    // An empty line in the middle would end the paragraph.
    let one = |(i, line): (usize, &&str)| match (i < last, line.trim().is_empty()) {
        (true, true) => "<br>".to_string(),
        (true, false) => safe(line).trim_end().to_string() + "  ",
        (false, _) => safe(line),
    };
    all.iter().enumerate().map(one).collect::<Vec<_>>().join("\n")
}

/// Words with their marks: **bold**, *italic*, ~~gone~~, `code` and [links](https://example.com).
fn inline(words: &[Run], in_table: bool) -> String {
    let mut out = String::new();
    for (i, run) in words.iter().enumerate() {
        let text = run.text.replace(['\t', '\u{A0}'], " ").replace('\u{AD}', "");
        let mut inside = text.trim_matches([' ', '\n']);
        if inside.is_empty() {
            out.push_str(&text);
            continue;
        }
        let from = inside.as_ptr() as usize - text.as_ptr() as usize;
        let (mut front, mut back) = (text[..from].to_string(), text[from + inside.len()..].to_string());
        let mark = [(run.struck, "~~"), (run.bold, "**"), (run.italic, "*")];
        let marks: String = mark.iter().filter(|(on, _)| *on).map(|(_, m)| *m).collect();
        if !marks.is_empty() {
            // "**Name:**Pau" doesn't work, but "**Name**:Pau" does.
            let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            let next = words.get(i + 1).and_then(|r| r.text.chars().next());
            while back.is_empty() && word(next) && inside.chars().count() > 1 {
                let Some(last) = inside.chars().next_back().filter(|c| !c.is_alphanumeric()) else { break };
                inside = &inside[..inside.len() - last.len_utf8()];
                back.insert(0, last);
                if inside.trim_end().len() < inside.len() {
                    break;
                }
            }
            while front.is_empty() && word(out.chars().next_back()) && inside.chars().count() > 1 {
                let Some(first) = inside.chars().next().filter(|c| !c.is_alphanumeric()) else { break };
                inside = &inside[first.len_utf8()..];
                front.push(first);
            }
        }
        let body = match run.code {
            true => {
                let ticks = if inside.contains('`') { "``" } else { "`" };
                let room = if inside.starts_with('`') || inside.ends_with('`') { " " } else { "" };
                format!("{ticks}{room}{}{room}{ticks}", inside.replace('\n', " "))
            }
            false => escape(inside),
        };
        let body = if in_table { body.replace('|', "\\|") } else { body };
        let body = match &run.link {
            Some(link) if same_place(inside, link) && link.starts_with("http") => inside.to_string(),
            Some(link) if link.strip_prefix("mailto:") == Some(inside) => inside.to_string(),
            Some(link) if link.contains([' ', '(', ')', '<']) => {
                format!("[{body}](<{}>)", link.replace(['<', '>'], ""))
            }
            Some(link) => format!("[{body}]({link})"),
            None => body,
        };
        out.push_str(&front);
        // Marks don't go over the end of a line.
        let end: String = mark.iter().rev().filter(|(on, _)| *on).map(|(_, m)| *m).collect();
        if marks.is_empty() || !body.contains('\n') {
            out.push_str(&format!("{marks}{body}{end}"));
        } else {
            let one = |line: &str| {
                if line.trim().is_empty() { String::new() } else { format!("{marks}{}{end}", line.trim()) }
            };
            out.push_str(&body.split('\n').map(one).collect::<Vec<_>>().join("\n"));
        }
        out.push_str(&back);
    }
    out
}

/// Letters that mean something in Markdown get a "\" in front, but only where they would.
fn escape(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    let link = text.contains("](") || text.contains("]:");
    let mut out = String::with_capacity(text.len() + 8);
    for (i, c) in all.iter().enumerate() {
        let near = |at: Option<usize>| at.and_then(|at| all.get(at)).copied();
        let (left, right) = (near(i.checked_sub(1)), near(Some(i + 1)));
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let odd = match c {
            '\\' => right.is_some_and(|c| c.is_ascii_punctuation()),
            '`' => true,
            '*' => !(space(left) && space(right)),
            '_' => {
                !(word(left) && word(right))
                    && !(space(left) && space(right))
                    && (right != Some('_') || left != Some('_'))
            }
            '[' | ']' => link,
            '<' => right.is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')),
            '~' => right == Some('~') || left == Some('~'),
            '&' => {
                let rest: String = all[i + 1..].iter().take(10).collect();
                rest.split_once(';').is_some_and(|(name, _)| {
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '#')
                })
            }
            _ => false,
        };
        if odd {
            out.push('\\');
        }
        out.push(*c);
    }
    out
}

fn table(rows: &[Vec<Words>]) -> String {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            (0..count)
                .map(|c| {
                    row.get(c).map_or(String::new(), |cell| inline(cell, true).trim().replace('\n', "<br>"))
                })
                .collect()
        })
        .collect();
    let width = |c: usize| cells.iter().map(|row| row[c].chars().count()).max().unwrap_or(0).max(3);
    let widths: Vec<usize> = (0..count).map(width).collect();
    // A narrow table is also easy to read as it is. A wide one would only get more spaces.
    let neat = widths.iter().sum::<usize>() + 3 * count <= 120;
    let one = |row: &Vec<String>| {
        let cell = |(text, width): (&String, &usize)| {
            let more = if neat { width - text.chars().count() } else { 0 };
            format!(" {text}{} |", " ".repeat(more))
        };
        format!("|{}", row.iter().zip(&widths).map(cell).collect::<String>())
    };
    let line: String =
        widths.iter().map(|w| format!(" {} |", "-".repeat(if neat { *w } else { 3 }))).collect();
    let mut out: Vec<String> = cells.iter().map(one).collect();
    if !out.is_empty() {
        out.insert(1, format!("|{line}"));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(words: Words) -> Block {
        Block::Text { words, inside: 0, quote: false, close: false }
    }

    #[test]
    fn marks() {
        let bold = |t: &str| Run { bold: true, ..plain(t) };
        let md = |words: Words| to_markdown(&[text(words)]).trim_end().to_string();
        assert_eq!(md(vec![bold("Name: "), plain("Pau")]), "**Name:** Pau");
        assert_eq!(md(vec![bold("Name:"), plain("Pau")]), "**Name**:Pau");
        assert_eq!(md(vec![plain("a"), bold("(b)")]), "a(**b)**");
        assert_eq!(
            md(vec![plain("2 * 3 snake_case *hi* _x_ 1) a")]),
            "2 * 3 snake_case \\*hi\\* \\_x\\_ 1) a"
        );
        assert_eq!(md(vec![plain("1. a\n- b\n# c")]), "1\\. a  \n\\- b  \n\\# c");
        assert_eq!(md(vec![Run { code: true, ..plain("a*b`c") }]), "``a*b`c``");
        assert_eq!(md(vec![Run { bold: true, italic: true, ..plain("one\ntwo") }]), "***one***  \n***two***");
        let link = |t: &str, l: &str| Run { link: Some(l.into()), ..plain(t) };
        assert_eq!(md(vec![link("here", "https://a.ph/x (1)")]), "[here](<https://a.ph/x (1)>)");
        assert_eq!(md(vec![link("a.ph", "https://a.ph/")]), "a.ph");
        assert_eq!(
            to_text(&[text(vec![link("here", "https://a.ph"), plain("!")])]),
            "here (https://a.ph)!\n"
        );
    }

    #[test]
    fn lists_and_tables() {
        let item = |mark, inside, t: &str| Block::Item { mark, inside, words: vec![plain(t)], close: true };
        let blocks = [
            Block::Heading(2, vec![plain("Plan")]),
            item(Mark::Number(1, "a)".into()), 0, "first"),
            item(Mark::Dot, 1, "deep"),
            Block::Text { words: vec![plain("more")], inside: 2, quote: false, close: true },
            item(Mark::Number(2, "b)".into()), 0, "second"),
            item(Mark::Tick(true), 0, "done"),
            Block::Table(vec![
                vec![vec![plain("Name")], vec![plain("Total")]],
                vec![vec![plain("Ana | Leo")], vec![plain("₱1,200")]],
            ]),
            text(vec![plain("one")]),
            Block::Text { words: vec![plain("two")], inside: 0, quote: false, close: true },
        ];
        assert_eq!(
            to_markdown(&blocks),
            "## Plan\n\n1. first\n   - deep\n\n     more\n2. second\n- [x] done\n\n\
             | Name       | Total  |\n| ---------- | ------ |\n| Ana \\| Leo | ₱1,200 |\n\none  \ntwo\n"
        );
        assert_eq!(
            to_text(&blocks),
            "Plan\na) first\n   - deep\n     more\nb) second\n[x] done\n\n\
             Name       Total\n---------  ------\nAna | Leo  ₱1,200\n\none\ntwo\n"
        );
    }

    #[test]
    fn finds_links() {
        let words = with_links(vec![plain("See (https://a.ph/b), or ana@a.com. Not a@b or http://")]);
        let links: Vec<&str> = words.iter().filter_map(|r| r.link.as_deref()).collect();
        assert_eq!(links, ["https://a.ph/b", "mailto:ana@a.com"]);
        assert_eq!(letters(&words), "See (https://a.ph/b), or ana@a.com. Not a@b or http://");
    }
}
