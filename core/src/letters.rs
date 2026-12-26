//! How wide the letters of Geist are, the font of TaDock. With that, a long name can lose its middle and still
//! fill its place, and a text can be broken into lines, without drawing it first.

/// The letters that the tables below know: a space to "~", then the rest of Western Europe, then a few signs.
const SIGNS: &str = "–—‘’“”…";
const KNOWN: usize = 95 + 96 + 7;

/// In thousandths of the size of the font. `cargo test` compares them with the fonts in `app/fonts/`.
#[rustfmt::skip]
const WIDTHS: [[u16; KNOWN]; 3] = [[
    // Regular
    250, 213, 346, 478, 629, 802, 620, 178, 274, 274, 430, 558, 201, 419, 201, 480, 663, 384, 619, 613, 615,
    626, 593, 524, 604, 593, 297, 297, 544, 540, 544, 559, 906, 668, 680, 703, 694, 603, 590, 700, 713, 270,
    597, 640, 580, 877, 743, 739, 650, 733, 672, 640, 552, 689, 667, 945, 606, 576, 544, 347, 455, 347, 426,
    557, 248, 551, 595, 546, 595, 561, 395, 594, 581, 244, 260, 590, 267, 877, 581, 573, 595, 595, 379, 520,
    392, 575, 536, 819, 585, 537, 537, 389, 264, 389, 523, 250, 213, 546, 611, 624, 576, 264, 549, 350, 828,
    401, 533, 500, 0, 635, 356, 404, 538, 348, 332, 248, 575, 596, 201, 317, 242, 419, 537, 732, 800, 782,
    559, 668, 668, 668, 668, 668, 669, 972, 703, 603, 603, 603, 603, 270, 270, 270, 270, 694, 743, 739, 739,
    739, 739, 739, 502, 739, 689, 689, 689, 689, 576, 620, 587, 551, 551, 551, 551, 551, 551, 919, 546, 561,
    561, 561, 561, 244, 244, 244, 244, 573, 581, 573, 573, 573, 573, 573, 540, 573, 575, 575, 575, 575, 537,
    595, 537, 591, 907, 203, 203, 368, 368, 571,
], [
    // Medium
    243, 228, 361, 515, 643, 810, 649, 186, 290, 290, 427, 562, 213, 418, 213, 494, 673, 406, 630, 625, 629,
    641, 604, 531, 624, 606, 302, 302, 546, 544, 546, 570, 925, 689, 688, 713, 701, 609, 595, 713, 716, 280,
    607, 656, 583, 890, 745, 751, 657, 745, 680, 654, 568, 694, 688, 968, 633, 594, 561, 361, 470, 361, 438,
    558, 258, 565, 608, 563, 608, 576, 412, 607, 591, 256, 284, 609, 282, 885, 591, 588, 608, 608, 394, 537,
    410, 586, 560, 829, 607, 553, 552, 395, 274, 395, 523, 243, 228, 563, 623, 627, 594, 274, 568, 377, 826,
    411, 570, 504, 0, 640, 362, 412, 542, 356, 344, 258, 586, 618, 213, 321, 255, 428, 576, 751, 815, 804,
    570, 689, 689, 689, 689, 689, 691, 995, 713, 609, 609, 609, 609, 280, 280, 280, 280, 701, 745, 751, 751,
    751, 751, 751, 515, 751, 694, 694, 694, 694, 594, 627, 610, 565, 565, 565, 565, 565, 565, 932, 563, 576,
    576, 576, 576, 256, 256, 256, 256, 588, 591, 588, 588, 588, 588, 588, 548, 588, 586, 586, 586, 586, 553,
    605, 553, 592, 908, 218, 218, 399, 399, 612,
], [
    // SemiBold
    236, 243, 376, 552, 656, 818, 677, 195, 306, 306, 424, 566, 225, 418, 225, 508, 683, 427, 642, 637, 643,
    656, 615, 538, 644, 618, 306, 306, 548, 548, 548, 581, 944, 709, 695, 724, 708, 615, 600, 726, 719, 290,
    617, 672, 586, 902, 748, 763, 664, 757, 689, 668, 584, 699, 709, 991, 660, 613, 577, 375, 485, 375, 450,
    560, 268, 580, 621, 580, 621, 591, 429, 620, 601, 269, 308, 628, 297, 892, 601, 603, 621, 621, 409, 553,
    427, 597, 584, 839, 628, 570, 567, 401, 284, 401, 523, 236, 243, 580, 635, 630, 613, 284, 587, 404, 824,
    422, 607, 508, 0, 644, 367, 420, 546, 364, 357, 268, 597, 640, 225, 325, 268, 437, 616, 770, 830, 827,
    581, 709, 709, 709, 709, 709, 713, 1019, 724, 615, 615, 615, 615, 290, 290, 290, 290, 708, 748, 763,
    763, 763, 763, 763, 528, 763, 699, 699, 699, 699, 613, 634, 633, 580, 580, 580, 580, 580, 580, 945, 580,
    591, 591, 591, 591, 269, 269, 269, 269, 603, 601, 603, 603, 603, 603, 603, 556, 603, 597, 597, 597, 597,
    570, 614, 570, 594, 910, 232, 232, 431, 431, 654,
]];

fn table(weight: i32) -> &'static [u16; KNOWN] {
    &WIDTHS[match weight {
        ..=449 => 0,
        450..=549 => 1,
        _ => 2,
    }]
}

/// How wide one letter is, for a font of size 1. None if Geist doesn't have it.
pub fn known(c: char, weight: i32) -> Option<f32> {
    let at = match c {
        ' '..='~' => Some(c as usize - 32),
        '\u{a0}'..='ÿ' => Some(c as usize - 0xa0 + 95),
        _ => SIGNS.chars().position(|sign| sign == c).map(|i| i + 95 + 96),
    };
    at.map(|at| table(weight)[at] as f32 / 1000.0)
}

/// Other alphabets come from other fonts. Those are at most about as wide as they're tall.
fn letter(c: char, weight: i32) -> f32 {
    known(c, weight).unwrap_or(1.0)
}

pub fn wide(text: &str, weight: i32) -> f32 {
    text.chars().map(|c| letter(c, weight)).sum()
}

/// Leaves out the middle, so what is at `end` and after it always shows: "trying the save fu…ndo.txt". `room` is
/// for a font of size 1, like in `wide`.
pub fn fit(name: &str, end: usize, room: f32, weight: i32) -> String {
    let (start, end) = name.split_at(end);
    let end = end.trim_start();
    let mut left = room - letter('…', weight) - wide(end, weight);
    let kept = start.char_indices().take_while(|(_, c)| {
        left -= letter(*c, weight);
        left >= 0.0
    });
    let to = kept.last().map_or(0, |(at, c)| at + c.len_utf8());
    format!("{}…{end}", start[..to].trim_end())
}

/// Breaks a text into lines that aren't wider than `room`: between two words, or inside of a word that is longer
/// than a whole line. `letter` says how wide one is.
pub fn lines(text: &str, room: f32, mut letter: impl FnMut(char) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.trim_end().lines() {
        // Spaces at the start stay, so lists still look like lists.
        let paragraph = paragraph.trim_end().replace('\t', "    ");
        let mut rest = paragraph.as_str();
        loop {
            // The last place to break, and where the text is too wide.
            let (mut gap, mut wide, mut started) = (None, 0.0, false);
            let over = rest.char_indices().find(|(at, c)| {
                if *c == ' ' {
                    gap = started.then_some(*at).or(gap);
                    return false; // a space can hang over the end
                }
                let from = &rest[..*at];
                let spaces = from.len() - from.trim_end_matches(' ').len();
                wide += spaces as f32 * letter(' ') + letter(*c);
                started = true;
                wide > room && !from.trim_end_matches(' ').is_empty()
            });
            let Some((over, _)) = over else {
                lines.push(rest.trim_end().into());
                break;
            };
            let end = gap.unwrap_or(over);
            lines.push(rest[..end].trim_end().into());
            rest = rest[end..].trim_start_matches(' ');
        }
    }
    let start = lines.iter().take_while(|line| line.is_empty()).count();
    lines.split_off(start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::font::Font;

    #[test]
    fn as_wide_as_in_the_fonts() {
        for (name, weight) in [("Regular", 400), ("Medium", 500), ("SemiBold", 600)] {
            let path = format!("{}/../app/fonts/Geist-{name}.ttf", env!("CARGO_MANIFEST_DIR"));
            let font = Font::open(std::fs::read(path).unwrap()).unwrap();
            let glyphs = font.glyphs();
            let known = (' '..='~').chain('\u{a0}'..='ÿ').chain(SIGNS.chars());
            for (c, glyph) in known.filter_map(|c| Some((c, *glyphs.get(&c)?))) {
                let (real, here) = (font.width(glyph), letter(c, weight) * 1000.0);
                assert!((real - here).abs() < 1.0, "{name} {c:?}: {real} and not {here}");
            }
        }
    }

    #[test]
    fn a_text_in_lines() {
        let broken = |text: &str, room: f32| lines(text, room, |_| 1.0).join("|");
        assert_eq!(broken("Meet at the front gate at 8.", 12.0), "Meet at the|front gate|at 8.");
        // Exactly as wide as the room, and a space that hangs over.
        assert_eq!(broken("Meet at the front", 11.0), "Meet at the|front");
        assert_eq!(broken("Meet at the ", 11.0), "Meet at the");
        // Empty lines and the start of a list stay. Empty ones around the text don't.
        assert_eq!(
            broken("\n\none\r\n\n\n  - two or three\n\tfour\n \n", 9.0),
            "one|||  - two|or three|    four"
        );
        // A word that is longer than a line, also of letters with more than one byte.
        assert_eq!(broken("see https://example.com/a", 9.0), "see|https://e|xample.co|m/a");
        assert_eq!(broken("ñññññ 会議は明日です", 4.0), "ññññ|ñ|会議は明|日です");
        assert_eq!(broken("a very", 0.5), "a|v|e|r|y");
        assert!(lines("", 9.0, |_| 1.0).is_empty() && lines(" \n\t\n", 9.0, |_| 1.0).is_empty());
        // Nothing gets lost, and no line is too wide.
        let text =
            "Bring an ID and the list of rooms.  The guard keeps the keys until we're back. ".repeat(40);
        for room in [3.0, 7.7, 17.6, 40.0] {
            let all = lines(&text, room, |c| known(c, 400).unwrap());
            assert!(all.iter().all(|line| wide(line, 400) <= room), "{room}");
            let words = |text: &str| text.split_whitespace().collect::<String>();
            assert_eq!(words(&all.concat()), words(&text));
        }
    }

    #[test]
    fn long_names_lose_their_middle() {
        let name = "trying the save function then undo.txt";
        let end = name.find("ndo").unwrap();
        let short = fit(name, end, 13.0, 600);
        assert_eq!(short, "trying the save fu…ndo.txt");
        let room = wide(&short, 600);
        assert!(room <= 13.0 && room > 12.0, "{room}");
        // Never a gap beside the dots, and the end always shows.
        assert_eq!(fit("Notes from 2026 05.txt", 15, 9.4, 500), "Notes from…05.txt");
        assert_eq!(fit(name, end, 1.0, 500), "…ndo.txt");
        assert_eq!(fit("Señorita Peña ng Maynila.txt", 23, 9.0, 500), "Señorita Pe…ila.txt");
    }
}
